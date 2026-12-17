//! Task 11, then Plan 18: "Import sites" (three steps in the center, no modal) for
//! FileZilla's `sitemanager.xml` and hoprs files, and the settings page (the export
//! screen: `tests/export.rs`).

use hoprs_import::{ImportReport, ImportedSite, SkippedSite};
use hoprs_transfer::ConflictPolicy;
use hoprs_vault::{BackupImportReport, BackupScope, ExportScope, ImportMode};

use std::path::{Path, PathBuf};

use secrecy::SecretString;

use super::*;
use crate::app::import::{ImportMsg, ImportStep, KeepSource, SourceDelete};
use crate::app::settings::SettingsMsg;
use crate::backend::ImportSource;
use crate::backend::fake::BackupCall;
use crate::settings::{Settings, SettingsLoad};
use crate::ui::import as import_view;

fn import(app: &mut App, msg: ImportMsg) -> Vec<Effect> {
    app.update(Message::Import(msg))
}

fn settings(app: &mut App, msg: SettingsMsg) -> Vec<Effect> {
    app.update(Message::Settings(msg))
}

/// The answer about `path`: what the file is.
fn identified(path: &str, result: Result<ImportSource, Error>) -> Message {
    Message::ImportIdentified {
        path: PathBuf::from(path),
        result,
    }
}

/// Step 1 to step 2: `path` typed, Next, and the file found to be `source`.
fn identify(app: &mut App, path: &str, source: ImportSource) {
    import(app, ImportMsg::Path(path.into()));
    let effects = import(app, ImportMsg::Next);
    assert!(
        matches!(&effects[..], [Effect::IdentifyImport(p)] if p == &PathBuf::from(path.trim())),
        "{effects:?}"
    );
    assert_eq!(app.import.step, ImportStep::Checking);
    app.update(identified(path.trim(), Ok(source)));
}

/// A hoprs file of `scope` at step 2, on a shown import screen.
fn at_backup(app: &mut App, path: &str, scope: BackupScope) {
    identify(app, path, ImportSource::Backup(scope));
    assert_eq!(app.import.step, ImportStep::Backup);
}

/// The typed password of the hoprs file at step 2 (empty if there is none).
fn typed_password(app: &App) -> &str {
    app.import
        .backup
        .as_ref()
        .map_or("", |backup| backup.password.0.as_str())
}

fn confirm_replace(app: &App) -> bool {
    app.import
        .backup
        .as_ref()
        .is_some_and(|backup| backup.confirm_replace)
}

fn report() -> ImportReport {
    ImportReport {
        imported: vec![
            ImportedSite {
                name: "Prod".into(),
                id: SiteId::new(),
                notes: Vec::new(),
                secret_not_saved: false,
            },
            ImportedSite {
                name: "Legacy FTP".into(),
                id: SiteId::new(),
                notes: vec!["password not saved: keyring unavailable".into()],
                secret_not_saved: true,
            },
        ],
        skipped: vec![SkippedSite {
            name: "Old S3".into(),
            reason: "unsupported protocol".into(),
        }],
        workspaces_created: vec!["Clients".into()],
        skipped_workspaces: vec!["Work: a workspace with this name already exists".into()],
        failures: Vec::new(),
    }
}

/// [`report`] with every password saved: nothing keeps the source file.
fn saved_report() -> ImportReport {
    let mut report = report();
    report.imported[1].notes = vec!["FileZilla used TLS only if available".into()];
    report.imported[1].secret_not_saved = false;
    report
}

/// An app with the import flow at its report, from `path`.
fn at_report(path: &str, report: ImportReport) -> App {
    let mut app = App::new();
    app.update(Message::OpenImport);
    identify(&mut app, path, ImportSource::Filezilla);
    import(
        &mut app,
        ImportMsg::Start {
            folders_as_workspaces: false,
        },
    );
    app.update(Message::Imported(Ok(report)));
    assert_eq!(app.import.step, ImportStep::Report);
    app
}

#[test]
fn import_flow_steps() {
    let mut app = App::new();
    app.filezilla_default = None;
    assert!(app.update(Message::OpenImport).is_empty());
    assert!(
        matches!(app.form, Some(Form::Import)),
        "in the center, no modal"
    );
    assert!(!app.dialogs.is_open());

    // Step 1: the file, empty to start with (FileZilla's file is offered, not filled in).
    assert_eq!(app.import.step, ImportStep::File);
    assert_eq!(app.import.path, "");
    // An empty path is refused inline.
    import(&mut app, ImportMsg::Path("  ".into()));
    assert!(import(&mut app, ImportMsg::Next).is_empty());
    assert_eq!(app.import.step, ImportStep::File);
    assert_eq!(app.import.path_error, Some(strings::backup_path_required()));
    // "Choose…" opens the system file dialog; its answer fills the path.
    let effects = import(&mut app, ImportMsg::Choose);
    assert!(matches!(effects[..], [Effect::PickImportFile]));
    app.update(Message::ImportFilePicked(Some(PathBuf::from(
        "/tmp/x/sitemanager.xml",
    ))));
    assert_eq!(app.import.path, "/tmp/x/sitemanager.xml");
    assert_eq!(app.import.path_error, None);
    // A cancelled dialog changes nothing.
    app.update(Message::ImportFilePicked(None));
    assert_eq!(app.import.path, "/tmp/x/sitemanager.xml");

    // Next reads the start of the file, off the UI thread.
    let effects = import(&mut app, ImportMsg::Next);
    match &effects[..] {
        [Effect::IdentifyImport(path)] => {
            assert_eq!(path, &PathBuf::from("/tmp/x/sitemanager.xml"));
        }
        other => panic!("expected one IdentifyImport, got {other:?}"),
    }
    assert_eq!(app.import.step, ImportStep::Checking);
    // A dialog answer now does not count, nor a second Next or Choose.
    app.update(Message::ImportFilePicked(Some(PathBuf::from("/other.xml"))));
    assert_eq!(app.import.path, "/tmp/x/sitemanager.xml");
    assert!(import(&mut app, ImportMsg::Next).is_empty());
    assert!(import(&mut app, ImportMsg::Choose).is_empty());

    // Step 2: the folders question; Back returns to the file.
    app.update(identified(
        "/tmp/x/sitemanager.xml",
        Ok(ImportSource::Filezilla),
    ));
    assert_eq!(app.import.step, ImportStep::Folders);
    assert!(app.import.backup.is_none());
    import(&mut app, ImportMsg::Back);
    assert_eq!(app.import.step, ImportStep::File);
    identify(&mut app, "/tmp/x/sitemanager.xml", ImportSource::Filezilla);
    assert_eq!(app.import.step, ImportStep::Folders);

    // The answer starts the import, off the UI thread.
    let effects = import(
        &mut app,
        ImportMsg::Start {
            folders_as_workspaces: true,
        },
    );
    match &effects[..] {
        [
            Effect::ImportFilezilla {
                path,
                folders_as_workspaces: true,
            },
        ] => assert_eq!(path, &PathBuf::from("/tmp/x/sitemanager.xml")),
        other => panic!("expected one ImportFilezilla, got {other:?}"),
    }
    assert_eq!(app.import.step, ImportStep::Running);
    assert!(app.busy(), "the progress indicator runs");
    assert!(
        !app.restore_running(),
        "FileZilla's import leaves the vault alone"
    );
    // A second start while it runs does nothing.
    assert!(
        import(
            &mut app,
            ImportMsg::Start {
                folders_as_workspaces: false
            }
        )
        .is_empty()
    );

    // Step 3: the report, and the sidebar reloads.
    let done = report();
    let effects = app.update(Message::Imported(Ok(done.clone())));
    assert!(matches!(effects[..], [Effect::LoadProfiles(_)]));
    assert_eq!(app.import.step, ImportStep::Report);
    assert_eq!(app.import.report, Some(done));
    assert!(!app.busy());

    // A file that can't be read or parsed: back to step 1 with the error inline.
    let mut app = App::new();
    app.update(Message::OpenImport);
    identify(&mut app, "/nope.xml", ImportSource::Filezilla);
    import(
        &mut app,
        ImportMsg::Start {
            folders_as_workspaces: false,
        },
    );
    let error = Error::new(ErrorKind::NotFound, "No such file");
    assert!(app.update(Message::Imported(Err(error.clone()))).is_empty());
    assert_eq!(app.import.step, ImportStep::File);
    assert_eq!(app.import.error, Some(error));
    assert_eq!(app.import.path, "/nope.xml");
    // The next Next clears it.
    import(&mut app, ImportMsg::Next);
    assert_eq!(app.import.error, None);

    // Done closes the flow; opening it again starts over.
    let mut app = at_report("/a.xml", report());
    import(&mut app, ImportMsg::Close);
    assert!(app.form.is_none());
    app.update(Message::OpenImport);
    assert_eq!(app.import.step, ImportStep::File);
    assert_eq!(app.import.report, None);
    assert_eq!(app.import.path, "");
}

/// The file decides step 2, by what `IdentifyImport` found: FileZilla's file asks about
/// folders, a hoprs file its password (with its scope); a file that is neither, or can't
/// be read, stays at step 1 with the reason.
#[test]
fn the_file_decides_the_next_step() {
    let mut app = App::new();
    app.update(Message::OpenImport);
    identify(&mut app, "/a/sitemanager.xml", ImportSource::Filezilla);
    assert_eq!(app.import.step, ImportStep::Folders);
    assert!(app.import.backup.is_none());

    for scope in [BackupScope::Full, BackupScope::Partial] {
        let mut app = App::new();
        app.update(Message::OpenImport);
        at_backup(&mut app, " /a/sites.xml ", scope);
        let backup = app.import.backup.as_ref().expect("a hoprs file");
        assert_eq!(backup.scope, scope);
        assert_eq!(backup.mode, ImportMode::Merge);
        assert!(backup.password.0.is_empty());
        assert!(!backup.confirm_replace);
        assert_eq!(backup.error, None);
        let _ = import_view::view(&app);
    }

    let mut app = App::new();
    app.update(Message::OpenImport);
    import(&mut app, ImportMsg::Path("/a/notes.txt".into()));
    import(&mut app, ImportMsg::Next);
    let error = Error::coded(
        ErrorKind::Protocol,
        "import-unknown-file",
        "This is not a .hoprs file or FileZilla's sitemanager.xml",
    );
    assert!(
        app.update(identified("/a/notes.txt", Err(error.clone())))
            .is_empty()
    );
    assert_eq!(app.import.step, ImportStep::File);
    assert_eq!(app.import.error, Some(error.clone()));
    assert!(app.import.backup.is_none());
    assert_eq!(app.import.path, "/a/notes.txt");
    let _ = import_view::view(&app);
    // A new path, typed or chosen, drops the old reason.
    import(&mut app, ImportMsg::Path("/a/other.txt".into()));
    assert_eq!(app.import.error, None);
    app.import.error = Some(error);
    app.update(Message::ImportFilePicked(Some(PathBuf::from("/a/b.hoprs"))));
    assert_eq!(app.import.error, None);
    assert_eq!(app.import.path, "/a/b.hoprs");
}

/// FileZilla's file is offered only when it is a file in its usual place; "Use" fills
/// the path and goes on.
#[test]
fn filezilla_is_offered_only_when_found() {
    let usual = PathBuf::from("/home/me/.config/filezilla/sitemanager.xml");
    let mut app = App::new();
    app.filezilla_default = Some(usual.clone());
    let effects = app.update(Message::OpenImport);
    assert!(
        matches!(&effects[..], [Effect::FindFilezilla(p)] if p == &usual),
        "{effects:?}"
    );
    assert_eq!(app.import.filezilla, None, "not offered before the answer");
    assert!(import(&mut app, ImportMsg::UseFilezilla).is_empty());
    // Opened again while shown: no second look.
    assert!(app.update(Message::OpenImport).is_empty());

    // Not there: nothing is offered.
    app.update(Message::FilezillaFound(None));
    assert_eq!(app.import.filezilla, None);
    assert!(import(&mut app, ImportMsg::UseFilezilla).is_empty());
    assert_eq!(app.import.step, ImportStep::File);
    assert_eq!(app.import.path, "");

    // There: "Use" fills the path and reads the file.
    app.update(Message::FilezillaFound(Some(usual.clone())));
    assert_eq!(app.import.filezilla, Some(usual.clone()));
    let _ = import_view::view(&app);
    let effects = import(&mut app, ImportMsg::UseFilezilla);
    assert!(
        matches!(&effects[..], [Effect::IdentifyImport(p)] if p == &usual),
        "{effects:?}"
    );
    assert_eq!(app.import.path, usual.to_string_lossy());
    assert_eq!(app.import.step, ImportStep::Checking);
    // Only at step 1.
    assert!(import(&mut app, ImportMsg::UseFilezilla).is_empty());

    // No usual place on this system: no look at all.
    let mut app = App::new();
    app.filezilla_default = None;
    assert!(app.update(Message::OpenImport).is_empty());
    assert_eq!(app.import.filezilla, None);
}

/// The look itself: a file at the path is offered, a missing path or a folder is not.
#[tokio::test]
async fn find_filezilla_answers_only_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sitemanager.xml");
    std::fs::write(&file, "<FileZilla3/>").unwrap();
    assert!(matches!(
        effects::find_filezilla(file.clone()).await,
        Message::FilezillaFound(Some(p)) if p == file
    ));
    assert!(matches!(
        effects::find_filezilla(dir.path().join("missing.xml")).await,
        Message::FilezillaFound(None)
    ));
    assert!(matches!(
        effects::find_filezilla(dir.path().to_path_buf()).await,
        Message::FilezillaFound(None)
    ));
}

/// A partial file is only merged: Replace is never chosen nor asked about.
#[test]
fn a_partial_file_has_no_replace() {
    let mut app = App::new();
    app.update(Message::OpenImport);
    at_backup(&mut app, "/one-site.hoprs", BackupScope::Partial);
    import(&mut app, ImportMsg::Mode(ImportMode::Replace));
    assert_eq!(
        app.import.backup.as_ref().map(|b| b.mode),
        Some(ImportMode::Merge)
    );
    import(&mut app, ImportMsg::Password(Password("pw".into())));
    let effects = import(&mut app, ImportMsg::Submit);
    match &effects[..] {
        [
            Effect::RestoreBackup {
                path,
                password,
                mode: ImportMode::Merge,
            },
        ] => {
            assert_eq!(path, &PathBuf::from("/one-site.hoprs"));
            assert_eq!(password.expose_secret(), "pw");
        }
        other => panic!("expected one RestoreBackup (Merge), got {other:?}"),
    }
    assert!(!confirm_replace(&app), "no question asked");
    assert!(app.restore_running());
    // A ConfirmReplace sent anyway does nothing.
    assert!(import(&mut app, ImportMsg::ConfirmReplace).is_empty());
}

/// Review focus: Replace chosen for a full backup, then Back and another file: the new
/// file starts from Merge, with no question and no password.
#[test]
fn a_new_file_starts_from_merge() {
    let mut app = App::new();
    app.update(Message::OpenImport);
    at_backup(&mut app, "/all.hoprs", BackupScope::Full);
    import(&mut app, ImportMsg::Mode(ImportMode::Replace));
    import(&mut app, ImportMsg::Password(Password("pw".into())));
    assert!(import(&mut app, ImportMsg::Submit).is_empty());
    assert!(confirm_replace(&app));

    import(&mut app, ImportMsg::Back);
    assert_eq!(app.import.step, ImportStep::File);
    assert!(app.import.backup.is_none(), "nothing typed stays");
    assert!(import(&mut app, ImportMsg::ConfirmReplace).is_empty());

    at_backup(&mut app, "/one.hoprs", BackupScope::Partial);
    let backup = app.import.backup.as_ref().unwrap();
    assert_eq!(backup.mode, ImportMode::Merge);
    assert!(!backup.confirm_replace);
    assert!(backup.password.0.is_empty());

    // The same for a full backup again.
    import(&mut app, ImportMsg::Back);
    at_backup(&mut app, "/all.hoprs", BackupScope::Full);
    assert_eq!(
        app.import.backup.as_ref().map(|b| b.mode),
        Some(ImportMode::Merge)
    );
}

/// Review focus: the path edited while the file is read. The answer about the old path
/// does not move the screen; only the answer about the path shown now counts.
#[test]
fn a_late_answer_for_another_path_is_dropped() {
    let mut app = App::new();
    app.update(Message::OpenImport);
    import(&mut app, ImportMsg::Path("/a.hoprs".into()));
    import(&mut app, ImportMsg::Next);
    assert_eq!(app.import.step, ImportStep::Checking);
    // Edited while checking: back to step 1.
    import(&mut app, ImportMsg::Path("/b.xml".into()));
    assert_eq!(app.import.step, ImportStep::File);
    let late = identified("/a.hoprs", Ok(ImportSource::Backup(BackupScope::Full)));
    assert!(app.update(late.clone()).is_empty());
    assert_eq!(app.import.step, ImportStep::File);
    assert!(app.import.backup.is_none());

    // Checking the new path: the old answer still does not count.
    import(&mut app, ImportMsg::Next);
    app.update(late);
    assert_eq!(app.import.step, ImportStep::Checking);
    let stale_error = identified("/a.hoprs", Err(Error::new(ErrorKind::NotFound, "gone")));
    app.update(stale_error);
    assert_eq!(app.import.step, ImportStep::Checking);
    assert_eq!(app.import.error, None);
    app.update(identified("/b.xml", Ok(ImportSource::Filezilla)));
    assert_eq!(app.import.step, ImportStep::Folders);

    // An answer that arrives past step 1 does not move it either.
    app.update(identified(
        "/b.xml",
        Ok(ImportSource::Backup(BackupScope::Full)),
    ));
    assert_eq!(app.import.step, ImportStep::Folders);
    assert!(app.import.backup.is_none());

    // A flow started again (screen left during the check) drops the old answer.
    let mut app = App::new();
    app.update(Message::OpenImport);
    import(&mut app, ImportMsg::Path("/a.hoprs".into()));
    import(&mut app, ImportMsg::Next);
    app.update(Message::NewSite);
    app.update(Message::OpenImport);
    assert_eq!(app.import.step, ImportStep::File);
    app.update(identified(
        "/a.hoprs",
        Ok(ImportSource::Backup(BackupScope::Full)),
    ));
    assert_eq!(app.import.step, ImportStep::File);
}

/// Review focus: the screen left while a hoprs import runs; it fails. The failure is
/// there on return (not a fresh flow), as Settings kept a restore's outcome before. The
/// same for a success and for FileZilla's import; once seen, the next opening starts
/// over.
#[test]
fn a_result_that_landed_unseen_is_shown_on_return() {
    let error = Error::new(ErrorKind::Protocol, "Wrong password or damaged backup");
    let mut app = App::new();
    app.update(Message::OpenImport);
    at_backup(&mut app, "/b.hoprs", BackupScope::Full);
    import(&mut app, ImportMsg::Password(Password("pw".into())));
    import(&mut app, ImportMsg::Submit);
    assert!(app.restore_running());
    app.update(Message::OpenSettings);
    assert!(app.form.is_none());
    assert!(app.restore_running(), "the import goes on");
    app.update(Message::BackupRestored(Err(error.clone())));
    assert!(app.import.unseen);
    assert!(!app.busy());

    app.update(Message::OpenImport);
    assert!(matches!(app.form, Some(Form::Import)));
    assert!(!app.import.unseen);
    assert_eq!(app.import.step, ImportStep::Backup);
    let backup = app.import.backup.as_ref().unwrap();
    assert_eq!(backup.error, Some(error));
    assert!(backup.password.0.is_empty());
    let _ = import_view::view(&app);

    // Seen, then left: the next opening starts over.
    import(&mut app, ImportMsg::Close);
    app.update(Message::OpenImport);
    assert_eq!(app.import.step, ImportStep::File);
    assert!(app.import.backup.is_none());

    // A success while away: its report on return.
    let mut app = App::new();
    app.update(Message::OpenImport);
    at_backup(&mut app, "/b.hoprs", BackupScope::Partial);
    import(&mut app, ImportMsg::Password(Password("pw".into())));
    import(&mut app, ImportMsg::Submit);
    import(&mut app, ImportMsg::Close);
    let done = BackupImportReport {
        added_sites: 1,
        ..BackupImportReport::default()
    };
    let effects = app.update(Message::BackupRestored(Ok(done.clone())));
    assert!(matches!(effects[..], [Effect::LoadProfiles(_)]));
    assert!(app.import.unseen);
    app.update(Message::OpenImport);
    assert_eq!(app.import.step, ImportStep::Report);
    assert_eq!(
        app.import.backup.as_ref().and_then(|b| b.report.clone()),
        Some(done)
    );

    // FileZilla's import too.
    let mut app = App::new();
    app.update(Message::OpenImport);
    identify(&mut app, "/s.xml", ImportSource::Filezilla);
    import(
        &mut app,
        ImportMsg::Start {
            folders_as_workspaces: false,
        },
    );
    app.update(Message::NewSite);
    let done = report();
    app.update(Message::Imported(Ok(done.clone())));
    assert!(app.import.unseen);
    app.update(Message::OpenImport);
    assert_eq!(app.import.step, ImportStep::Report);
    assert_eq!(app.import.report, Some(done));

    // A result seen where it lands sets nothing.
    let app = at_report("/s.xml", report());
    assert!(!app.import.unseen);
}

/// Review focus: the file deleted (or the password wrong) between step 1 and Import: the
/// error shows at step 2, the password is to be typed again, and Back still works.
#[test]
fn a_failed_backup_import_returns_to_the_password() {
    let mut app = App::new();
    app.update(Message::OpenImport);
    at_backup(&mut app, "/gone.hoprs", BackupScope::Full);
    import(&mut app, ImportMsg::Password(Password("pw".into())));
    assert!(matches!(
        import(&mut app, ImportMsg::Submit)[..],
        [Effect::RestoreBackup { .. }]
    ));
    let error = Error::new(ErrorKind::NotFound, "No such file");
    assert!(
        app.update(Message::BackupRestored(Err(error.clone())))
            .is_empty()
    );
    assert!(!app.import.unseen);
    assert_eq!(app.import.step, ImportStep::Backup);
    assert_eq!(
        app.import.backup.as_ref().and_then(|b| b.error.clone()),
        Some(error)
    );
    assert_eq!(typed_password(&app), "");
    let _ = import_view::view(&app);
    // Typed again, it can be submitted again (the error stays until then).
    import(&mut app, ImportMsg::Password(Password("pw".into())));
    assert!(matches!(
        import(&mut app, ImportMsg::Submit)[..],
        [Effect::RestoreBackup { .. }]
    ));
    assert_eq!(
        app.import.backup.as_ref().and_then(|b| b.error.clone()),
        None
    );
    app.update(Message::BackupRestored(Err(Error::new(
        ErrorKind::NotFound,
        "No such file",
    ))));
    import(&mut app, ImportMsg::Back);
    assert_eq!(app.import.step, ImportStep::File);
    assert_eq!(app.import.path, "/gone.hoprs");
    assert!(app.import.backup.is_none());
}

#[test]
fn import_report_sections() {
    let full = report();
    let sections = import_view::report_sections(&full);
    let heads: Vec<(&str, usize)> = sections.iter().map(|s| (s.title, s.count)).collect();
    assert_eq!(
        heads,
        [
            (strings::import_imported(), 2),
            (strings::import_skipped(), 1),
            (strings::import_workspaces_created(), 1),
            (strings::import_workspaces_not_created(), 1),
            (strings::import_failures(), 0),
        ]
    );
    // Imported sites with their notes; skipped ones with the reason.
    assert_eq!(sections[0].lines[0].name, "Prod");
    assert!(sections[0].lines[0].notes.is_empty());
    assert_eq!(sections[0].lines[1].name, "Legacy FTP");
    assert_eq!(
        sections[0].lines[1].notes,
        ["password not saved: keyring unavailable"]
    );
    assert_eq!(sections[1].lines[0].name, "Old S3");
    assert_eq!(sections[1].lines[0].notes, ["unsupported protocol"]);
    assert_eq!(
        sections[3].lines[0].name,
        "Work: a workspace with this name already exists"
    );

    // Failures are listed with their count.
    let mut failed = report();
    failed.failures = vec!["A: disk full".into(), "B: disk full".into()];
    let sections = import_view::report_sections(&failed);
    assert_eq!(sections[4].count, 2);
    assert_eq!(sections[4].lines[1].name, "B: disk full");

    // The view renders every step without panicking.
    let mut app = at_report("/a.xml", failed);
    let _ = import_view::view(&app);
    app.import.step = ImportStep::Running;
    let _ = import_view::view(&app);
}

#[test]
fn delete_source_needs_confirmation() {
    let mut app = at_report("/home/me/sitemanager.xml", saved_report());
    assert_eq!(app.import.delete, SourceDelete::Offered);

    // The first click only asks; Keep backs out.
    assert!(import(&mut app, ImportMsg::Delete).is_empty());
    assert_eq!(app.import.delete, SourceDelete::Confirming);
    assert!(import(&mut app, ImportMsg::CancelDelete).is_empty());
    assert_eq!(app.import.delete, SourceDelete::Offered);
    // Confirming without being asked does nothing.
    assert!(import(&mut app, ImportMsg::ConfirmDelete).is_empty());

    import(&mut app, ImportMsg::Delete);
    // The file the report came from, even if the path field were edited since.
    let effects = import(&mut app, ImportMsg::ConfirmDelete);
    match &effects[..] {
        [Effect::DeleteSitemanager(path)] => {
            assert_eq!(path, &PathBuf::from("/home/me/sitemanager.xml"));
        }
        other => panic!("expected one DeleteSitemanager, got {other:?}"),
    }
    assert_eq!(app.import.delete, SourceDelete::Deleting);
    assert!(import(&mut app, ImportMsg::ConfirmDelete).is_empty());

    app.update(Message::SitemanagerDeleted(Ok(())));
    assert_eq!(app.import.delete, SourceDelete::Deleted);

    // A refusal (not a FileZilla file, a symlink…) shows inline.
    let mut app = at_report("/x.xml", saved_report());
    import(&mut app, ImportMsg::Delete);
    import(&mut app, ImportMsg::ConfirmDelete);
    let error = Error::new(ErrorKind::Protocol, "not deleting: the path is a symlink");
    app.update(Message::SitemanagerDeleted(Err(error.clone())));
    assert_eq!(app.import.delete, SourceDelete::Failed(error));

    // A report with failures doesn't offer to delete the source.
    let mut failed = saved_report();
    failed.failures = vec!["A: disk full".into()];
    let mut app = at_report("/x.xml", failed);
    assert_eq!(
        app.import.delete,
        SourceDelete::Unavailable(KeepSource::Failures)
    );
    import(&mut app, ImportMsg::Delete);
    assert!(import(&mut app, ImportMsg::ConfirmDelete).is_empty());

    // A password the keyring refused: the file is its only copy, so no delete. The
    // reason names the sites (from the structured flag, not the note's text).
    let mut app = at_report("/x.xml", report());
    assert_eq!(
        app.import.delete,
        SourceDelete::Unavailable(KeepSource::PasswordsNotSaved(vec!["Legacy FTP".into()]))
    );
    assert!(import(&mut app, ImportMsg::Delete).is_empty());
    assert!(import(&mut app, ImportMsg::ConfirmDelete).is_empty());
    let mut flagged_without_note = saved_report();
    flagged_without_note.imported[0].secret_not_saved = true;
    let app = at_report("/x.xml", flagged_without_note);
    assert_eq!(
        app.import.delete,
        SourceDelete::Unavailable(KeepSource::PasswordsNotSaved(vec!["Prod".into()]))
    );
    let _ = import_view::view(&app);
}

/// Review fixes: the typed password travels redacted in messages, is forgotten whenever
/// the import screen is left (any route), and a pending "Replace" question goes with it.
/// The path can't change under a pending question: it is fixed past step 1.
/// (The export screen's own: `tests/export.rs`.)
#[test]
fn backup_passwords_redacted_and_forgotten() {
    let message = Message::Import(ImportMsg::Password(Password("hunter3".into())));
    let debug = format!("{message:?}");
    assert!(!debug.contains("hunter"), "{debug}");

    let typed = |app: &mut App| {
        import(app, ImportMsg::Password(Password("r".into())));
    };
    // Left through the sidebar (another page), Settings, a site click, a tab, or Cancel.
    let mut app = App::new();
    let saved = site("Prod", "prod.example.com", "root", Protocol::Ssh);
    let saved_id = saved.id.clone();
    app.sites.push(saved);
    for leave in [
        Message::NewSite,
        Message::OpenSettings,
        Message::NewWorkspace,
        Message::ConnectSite(saved_id),
        Message::SelectTab(0),
        Message::Import(ImportMsg::Close),
    ] {
        app.update(Message::OpenImport);
        at_backup(&mut app, "/a.hoprs", BackupScope::Full);
        typed(&mut app);
        import(&mut app, ImportMsg::Mode(ImportMode::Replace));
        import(&mut app, ImportMsg::Submit);
        assert!(confirm_replace(&app));
        assert_eq!(typed_password(&app), "r");
        app.update(leave.clone());
        assert!(!app.import_shown(), "{leave:?}");
        assert_eq!(typed_password(&app), "", "{leave:?}");
        assert!(!confirm_replace(&app), "{leave:?}");
    }
    // Re-opening the shown screen keeps what is typed.
    app.update(Message::OpenImport);
    at_backup(&mut app, "/a.hoprs", BackupScope::Full);
    typed(&mut app);
    app.update(Message::OpenImport);
    assert_eq!(typed_password(&app), "r");

    // Past step 1 the path is fixed: neither typing nor the file dialog changes the file
    // a pending Replace question is about.
    import(&mut app, ImportMsg::Mode(ImportMode::Replace));
    import(&mut app, ImportMsg::Submit);
    assert!(confirm_replace(&app));
    import(&mut app, ImportMsg::Path("/b.hoprs".into()));
    app.update(Message::ImportFilePicked(Some(PathBuf::from("/c.hoprs"))));
    assert_eq!(app.import.path, "/a.hoprs");
    assert_eq!(app.import.step, ImportStep::Backup);
    let effects = import(&mut app, ImportMsg::ConfirmReplace);
    assert!(
        matches!(&effects[..], [Effect::RestoreBackup { path, .. }] if path == &PathBuf::from("/a.hoprs")),
        "{effects:?}"
    );
}

/// Review fix: one settings save at a time; changes made meanwhile are saved (the latest
/// values) once it ends, so two writes never race.
#[test]
fn settings_saves_are_coalesced() {
    let mut app = App::new();
    app.update(Message::OpenSettings);
    let effects = settings(&mut app, SettingsMsg::Workers(5));
    assert!(matches!(
        effects[..],
        [Effect::SetWorkers(5), Effect::SaveSettings(_)]
    ));
    // While it runs: applied at once, saved later.
    let effects = settings(&mut app, SettingsMsg::Workers(6));
    assert!(
        matches!(effects[..], [Effect::SetWorkers(6)]),
        "{effects:?}"
    );
    let effects = settings(&mut app, SettingsMsg::Policy(ConflictPolicy::Skip));
    assert!(matches!(
        effects[..],
        [Effect::SetPolicy(ConflictPolicy::Skip)]
    ));
    // The first save ends (even failed): one more save, with the latest values.
    let effects = app.update(Message::SettingsSaved(Err(Error::new(ErrorKind::Io, "x"))));
    match &effects[..] {
        [Effect::SaveSettings(saved)] => assert_eq!(
            *saved,
            Settings {
                workers_per_site: 6,
                default_policy: ConflictPolicy::Skip,
                ..Settings::default()
            }
        ),
        other => panic!("{other:?}"),
    }
    // That one ends with nothing new: done.
    assert!(app.update(Message::SettingsSaved(Ok(()))).is_empty());
    assert_eq!(app.settings_save_error, None);
    let effects = settings(&mut app, SettingsMsg::Workers(7));
    assert!(matches!(
        effects[..],
        [Effect::SetWorkers(7), Effect::SaveSettings(_)]
    ));
}

/// The keepalive (Plan 6, Task 5): clamped to 10..=300 s, applied to the next
/// connections, saved.
#[test]
fn keepalive_setting_applies_to_next_connections() {
    let mut app = App::new();
    app.update(Message::OpenSettings);
    assert_eq!(app.settings.keepalive_secs, 30);
    let effects = settings(&mut app, SettingsMsg::Keepalive(5));
    match &effects[..] {
        [Effect::SetKeepalive(10), Effect::SaveSettings(saved)] => {
            assert_eq!(saved.keepalive_secs, 10);
        }
        other => panic!("{other:?}"),
    }
    app.update(Message::SettingsSaved(Ok(())));
    assert!(settings(&mut app, SettingsMsg::Keepalive(10)).is_empty());
    let effects = settings(&mut app, SettingsMsg::Keepalive(900));
    assert!(matches!(
        effects[..],
        [Effect::SetKeepalive(300), Effect::SaveSettings(_)]
    ));
}

#[test]
fn restore_replace_needs_extra_confirmation() {
    let mut app = App::new();
    app.update(Message::OpenImport);
    at_backup(&mut app, "/b.backup", BackupScope::Full);
    assert!(import(&mut app, ImportMsg::Submit).is_empty());
    assert_eq!(
        app.import.backup.as_ref().and_then(|b| b.field_error),
        Some(strings::backup_password_required())
    );
    import(&mut app, ImportMsg::Password(Password("pw".into())));

    // Merge (the default) imports at once.
    assert_eq!(
        app.import.backup.as_ref().map(|b| b.mode),
        Some(ImportMode::Merge)
    );
    let effects = import(&mut app, ImportMsg::Submit);
    assert!(matches!(
        effects[..],
        [Effect::RestoreBackup {
            mode: ImportMode::Merge,
            ..
        }]
    ));
    assert_eq!(typed_password(&app), "");
    assert_eq!(app.import.backup.as_ref().and_then(|b| b.field_error), None);
    assert!(app.busy(), "the progress indicator runs");
    let done = BackupImportReport {
        added_sites: 2,
        secret_errors: vec!["Prod: keyring locked".into()],
        ..BackupImportReport::default()
    };
    // The imported profiles reach the sidebar.
    let effects = app.update(Message::BackupRestored(Ok(done.clone())));
    assert!(matches!(effects[..], [Effect::LoadProfiles(_)]));
    assert_eq!(app.import.step, ImportStep::Report);
    assert_eq!(
        app.import.backup.as_ref().and_then(|b| b.report.clone()),
        Some(done)
    );
    assert!(!app.busy());
    let _ = import_view::view(&app);
    // A late second answer changes nothing.
    assert!(
        app.update(Message::BackupRestored(Ok(BackupImportReport::default())))
            .is_empty()
    );

    // Replace: the first click only asks.
    import(&mut app, ImportMsg::Close);
    app.update(Message::OpenImport);
    at_backup(&mut app, "/b.backup", BackupScope::Full);
    import(&mut app, ImportMsg::Mode(ImportMode::Replace));
    import(&mut app, ImportMsg::Password(Password("pw2".into())));
    assert!(import(&mut app, ImportMsg::Submit).is_empty());
    assert!(confirm_replace(&app));
    assert_eq!(typed_password(&app), "pw2", "kept until confirmed");
    let _ = import_view::view(&app);
    // Backing out keeps the vault as it is.
    assert!(import(&mut app, ImportMsg::CancelReplace).is_empty());
    assert!(!confirm_replace(&app));
    // Confirming without being asked does nothing.
    assert!(import(&mut app, ImportMsg::ConfirmReplace).is_empty());

    import(&mut app, ImportMsg::Submit);
    let effects = import(&mut app, ImportMsg::ConfirmReplace);
    match &effects[..] {
        [
            Effect::RestoreBackup {
                path,
                password,
                mode: ImportMode::Replace,
            },
        ] => {
            assert_eq!(path, &PathBuf::from("/b.backup"));
            assert_eq!(password.expose_secret(), "pw2");
        }
        other => panic!("expected one RestoreBackup, got {other:?}"),
    }
    assert!(!format!("{effects:?}").contains("pw2"));
    assert_eq!(typed_password(&app), "");
    assert!(!confirm_replace(&app));
    assert_eq!(app.import.step, ImportStep::Running);
    assert!(app.restore_running());

    // A wrong password comes back inline; nothing reloads.
    let error = Error::new(ErrorKind::Protocol, "Wrong password or damaged backup");
    assert!(
        app.update(Message::BackupRestored(Err(error.clone())))
            .is_empty()
    );
    assert_eq!(app.import.step, ImportStep::Backup);
    assert_eq!(
        app.import.backup.as_ref().and_then(|b| b.error.clone()),
        Some(error)
    );

    // Switching back to Merge drops a pending Replace question.
    import(&mut app, ImportMsg::Password(Password("pw3".into())));
    import(&mut app, ImportMsg::Submit);
    assert!(confirm_replace(&app));
    import(&mut app, ImportMsg::Mode(ImportMode::Merge));
    assert!(!confirm_replace(&app));
}

/// The settings page: changes apply to the engine and the sessions, and are saved;
/// an unreadable file is never overwritten.
#[test]
fn settings_changes_apply_and_save() {
    let mut app = App::new();
    let (_, boot) = App::boot();
    assert!(matches!(
        boot[..],
        [
            Effect::LoadProfiles(_),
            Effect::LoadSettings,
            Effect::LoadQueueStatus
        ]
    ));
    app.update(Message::SettingsLoaded(SettingsLoad {
        settings: Settings {
            workers_per_site: 6,
            default_policy: ConflictPolicy::Skip,
            ..Settings::default()
        },
        error: None,
    }));
    assert_eq!(app.settings.workers_per_site, 6);
    app.update(Message::OpenSettings);

    // Workers: clamped, applied to the next connections, saved.
    let effects = settings(&mut app, SettingsMsg::Workers(40));
    assert_eq!(app.settings.workers_per_site, 16);
    match &effects[..] {
        [Effect::SetWorkers(16), Effect::SaveSettings(saved)] => {
            assert_eq!(saved.workers_per_site, 16);
            assert_eq!(saved.default_policy, ConflictPolicy::Skip);
        }
        other => panic!("{other:?}"),
    }
    app.update(Message::SettingsSaved(Ok(())));
    let effects = settings(&mut app, SettingsMsg::Workers(0));
    assert_eq!(app.settings.workers_per_site, 1);
    assert!(matches!(
        effects[..],
        [Effect::SetWorkers(1), Effect::SaveSettings(_)]
    ));
    app.update(Message::SettingsSaved(Ok(())));
    // The same value again: nothing to do.
    assert!(settings(&mut app, SettingsMsg::Workers(1)).is_empty());

    // The policy goes to the engine, and the queue's "this session" note goes away
    // (the engine now runs under the chosen policy).
    app.queue
        .set_session_policy(Some(ConflictPolicy::Overwrite));
    let effects = settings(&mut app, SettingsMsg::Policy(ConflictPolicy::Resume));
    match &effects[..] {
        [
            Effect::SetPolicy(ConflictPolicy::Resume),
            Effect::SaveSettings(saved),
        ] => {
            assert_eq!(saved.default_policy, ConflictPolicy::Resume);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(app.queue.session_policy(), None);

    // A failed save shows inline; the next success clears it.
    let error = Error::new(ErrorKind::Io, "Permission denied");
    app.update(Message::SettingsSaved(Err(error.clone())));
    assert_eq!(app.settings_save_error, Some(error));
    settings(&mut app, SettingsMsg::Workers(2));
    app.update(Message::SettingsSaved(Ok(())));
    assert_eq!(app.settings_save_error, None);

    // An unreadable file: the defaults, the error inline, and changes are applied but
    // never saved over the file.
    let mut app = App::new();
    let error = Error::new(ErrorKind::Protocol, "Can't read settings.toml");
    app.update(Message::SettingsLoaded(SettingsLoad {
        settings: Settings::default(),
        error: Some(error.clone()),
    }));
    assert_eq!(app.settings, Settings::default());
    assert_eq!(app.settings_load_error, Some(error));
    let effects = settings(&mut app, SettingsMsg::Workers(8));
    assert!(
        matches!(effects[..], [Effect::SetWorkers(8)]),
        "{effects:?}"
    );
    let effects = settings(&mut app, SettingsMsg::Policy(ConflictPolicy::Skip));
    assert!(matches!(
        effects[..],
        [Effect::SetPolicy(ConflictPolicy::Skip)]
    ));

    // Its × closes the tab.
    app.update(Message::CloseSettings);
    assert!(app.settings_tab.is_none());
}

/// The real effects against the fake backend: the import, the delete, the backup and
/// the settings reach it, and come back as messages.
#[tokio::test]
async fn effects_reach_the_backend() {
    let a = site("a", "a.example", "u", Protocol::Ssh);
    let fake = Arc::new(FakeBackend::new().with_site(a.clone()));
    let backend: Arc<dyn BackendApi> = fake.clone();

    let message = effects::identify_import(backend.clone(), PathBuf::from("/s.xml")).await;
    assert!(matches!(
        message,
        Message::ImportIdentified { path, result: Ok(ImportSource::Filezilla) }
            if path == Path::new("/s.xml")
    ));
    let message = effects::import_filezilla(backend.clone(), PathBuf::from("/s.xml"), true).await;
    assert!(matches!(message, Message::Imported(Ok(_))));
    let message = effects::delete_sitemanager(backend.clone(), PathBuf::from("/s.xml")).await;
    assert!(matches!(message, Message::SitemanagerDeleted(Ok(()))));
    let message = effects::export_backup(
        backend.clone(),
        ExportScope::Site(a.id.clone()),
        PathBuf::from("/b"),
        SecretString::from("pw"),
    )
    .await;
    assert!(matches!(
        message,
        Message::Export(crate::app::ExportMsg::Done(Ok(_)))
    ));
    let message = effects::restore_backup(
        backend.clone(),
        PathBuf::from("/b"),
        SecretString::from("pw"),
        ImportMode::Replace,
    )
    .await;
    assert!(matches!(message, Message::BackupRestored(Ok(_))));
    let saved = Settings {
        workers_per_site: 9,
        default_policy: ConflictPolicy::Overwrite,
        ..Settings::default()
    };
    let message = effects::save_settings(backend.clone(), saved.clone()).await;
    assert!(matches!(message, Message::SettingsSaved(Ok(()))));
    backend.set_policy(ConflictPolicy::Skip).await;
    backend.set_workers(3);

    assert_eq!(
        fake.backup_calls(),
        [
            BackupCall::Import {
                path: PathBuf::from("/s.xml"),
                folders_as_workspaces: true,
            },
            BackupCall::DeleteSitemanager(PathBuf::from("/s.xml")),
            BackupCall::Export {
                scope: ExportScope::Site(a.id.clone()),
                path: PathBuf::from("/b"),
                password: "pw".into(),
            },
            BackupCall::Restore {
                path: PathBuf::from("/b"),
                password: "pw".into(),
                mode: ImportMode::Replace,
            },
            BackupCall::SaveSettings(saved),
            BackupCall::SetPolicy(ConflictPolicy::Skip),
            BackupCall::SetWorkers(3),
        ]
    );
}

/// Review fix: new profiles (after a "Replace" restore, or any reload) reconcile the
/// tabs: a site that is gone loses its tab and session, a site whose host or port changed
/// loses its session, and a workspace that is gone is no longer the open one.
#[tokio::test]
async fn reloaded_profiles_reconcile_tabs() {
    let a = site("a", "ha", "u", Protocol::Ssh);
    let b = site("b", "hb", "u", Protocol::Ftp);
    let c = site("c", "hc", "u", Protocol::Ftp);
    let ws = workspace("w", &[&a.id, &b.id]);
    let fake = Arc::new(
        FakeBackend::new()
            .with_site(a.clone())
            .with_site(b.clone())
            .with_site(c.clone())
            .with_workspace(ws.clone()),
    );
    let mut app = loaded(&fake).await;
    let sites = connect_effect(app.update(Message::OpenWorkspace(ws.id.clone())));
    drive(&mut app, &fake, sites).await;
    let sites = connect_effect(app.update(Message::ConnectSite(c.id.clone())));
    drive(&mut app, &fake, sites).await;
    let session = |app: &App, id: &SiteId| app.tab_conn(app.tab_of(id).unwrap()).session().unwrap();
    let (sa, sb, sc) = (
        session(&app, &a.id),
        session(&app, &b.id),
        session(&app, &c.id),
    );
    assert_eq!(app.open_workspace, Some(ws.id.clone()));

    // The restored profiles: `a` and the workspace are gone, `b` moved to another host,
    // `c` is as it was (a user change only: its session stays).
    let mut moved = b.clone();
    moved.host = "new-hb".into();
    let mut renamed = c.clone();
    renamed.name = "c renamed".into();
    let effects = app.update(profiles_loaded(
        &app,
        Ok(ProfileSnapshot {
            sites: vec![moved.clone(), renamed],
            workspaces: Vec::new(),
            unreadable: Vec::new(),
        }),
    ));
    // The active tab may have moved (its strip scrolls to it); otherwise only closes.
    let mut closed: Vec<SessionId> = effects
        .iter()
        .filter(|e| !matches!(e, Effect::ScrollTabs { .. }))
        .map(|e| match e {
            Effect::CloseSession(s) => *s,
            other => panic!("only closes expected, got {other:?}"),
        })
        .collect();
    closed.sort_by_key(|s| s.0);
    let mut expected = vec![sa, sb];
    expected.sort_by_key(|s| s.0);
    assert_eq!(closed, expected);
    assert!(app.tab_of(&a.id).is_none(), "the gone site's tab is closed");
    assert_eq!(app.open_workspace, None);
    match tab_state(&app, &b.id) {
        TabState::Failed(failure) => {
            assert_eq!(failure.session, None, "a new session on reconnect");
            assert_eq!(
                strings::error(&failure.error),
                "The site's host or port changed: this session was closed. Reconnect to use the new settings."
            );
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(app.tab_conn(app.tab_of(&b.id).unwrap()).session(), None);
    assert_eq!(session(&app, &c.id), sc, "unchanged endpoint: kept");
    assert!(app.active_tab.is_some_and(|i| i < app.tabs.len()));

    // Reconnect builds a new session on the saved endpoint.
    let sites = connect_effect(app.update(Message::ConnectSite(b.id.clone())));
    assert_eq!(sites, std::slice::from_ref(&b.id));

    // The same reload again changes nothing.
    let effects = app.update(profiles_loaded(
        &app,
        Ok(ProfileSnapshot {
            sites: vec![moved],
            workspaces: Vec::new(),
            unreadable: Vec::new(),
        }),
    ));
    assert!(
        effects
            .iter()
            .all(|e| matches!(e, Effect::CloseSession(s) if *s == sc)),
        "only `c`, now gone, is closed: {effects:?}"
    );
}

/// Puts the thread's language back to English when a test ends, however it ends.
struct RestoreEnglish;

impl Drop for RestoreEnglish {
    fn drop(&mut self) {
        crate::i18n::set_language(crate::i18n::Language::En);
    }
}

/// Picking a language on the settings page switches the labels the views build at once,
/// and saves the choice.
#[tokio::test]
async fn language_choice_switches_labels_and_saves() {
    use crate::i18n::Language;
    use crate::settings::LanguageChoice;

    let _restore = RestoreEnglish;
    let mut app = loaded(&FakeBackend::new()).await;
    assert_eq!(strings::language_system(), "System");
    assert_eq!(strings::app_title(), "hoprs");

    let effects = settings(
        &mut app,
        SettingsMsg::Language(LanguageChoice::Fixed(Language::PtBr)),
    );
    assert_eq!(crate::i18n::language(), Language::PtBr);
    assert_eq!(strings::language_system(), "Sistema");
    assert_eq!(strings::settings_language(), "Idioma");
    assert_eq!(app.settings.language, LanguageChoice::Fixed(Language::PtBr));
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::SaveSettings(s) if s.language == LanguageChoice::Fixed(Language::PtBr)))
    );

    settings(
        &mut app,
        SettingsMsg::Language(LanguageChoice::Fixed(Language::En)),
    );
    assert_eq!(strings::language_system(), "System");
    assert_eq!(strings::settings_language(), "Language");
}

#[test]
fn sidebar_toggle_saves() {
    use crate::app::{SidebarMsg, SidebarSection};
    let mut app = App::new();
    let effects = app.update(Message::Sidebar(SidebarMsg::ToggleCollapsed(
        SidebarSection::Sites,
    )));
    assert!(app.settings.sites.collapsed);
    assert!(!app.settings.workspaces.collapsed);
    let [Effect::SaveSettings(saved)] = &effects[..] else {
        panic!("expected one SaveSettings, got {effects:?}");
    };
    assert!(saved.sites.collapsed);
}

#[test]
fn sidebar_menu_hides_and_shows() {
    use crate::app::menu::{MenuMsg, MenuTarget};
    let mut app = App::new();
    let open = || Message::Menu(MenuMsg::Open(MenuTarget::SidebarOptions));
    app.update(open());
    let items = app.menu_items(&MenuTarget::SidebarOptions);
    assert_eq!(
        items.len(),
        4,
        "two sections, Import sites… and Export everything…"
    );
    assert!(items.iter().all(|item| item.enabled));
    assert_eq!(items[1].checked, Some(true));
    // Show all sites (checked): hides it, and the menu closes.
    let effects = app.update(Message::Menu(MenuMsg::Choose(1)));
    assert!(app.settings.sites.hidden);
    assert!(!app.settings.workspaces.hidden);
    assert!(matches!(&effects[..], [Effect::SaveSettings(_)]));
    assert!(app.menu.is_none());
    let items = app.menu_items(&MenuTarget::SidebarOptions);
    assert_eq!(items[1].checked, Some(false));
    assert_eq!(items[0].checked, Some(true));
    // Choosing it again shows the section.
    app.update(open());
    app.update(Message::Menu(MenuMsg::Choose(1)));
    assert!(!app.settings.sites.hidden);
}

/// Plan 13 Task 8: the settings page is a tab; a change made there applies and is saved
/// as before.
#[test]
fn settings_change_in_tab_is_saved() {
    let mut app = App::new();
    app.update(Message::OpenSettings);
    assert!(app.settings_shown());
    let effects = settings(&mut app, SettingsMsg::Workers(5));
    match &effects[..] {
        [Effect::SetWorkers(5), Effect::SaveSettings(saved)] => {
            assert_eq!(saved.workers_per_site, 5);
        }
        other => panic!("{other:?}"),
    }
    app.update(Message::SettingsSaved(Ok(())));
    let effects = settings(&mut app, SettingsMsg::Policy(ConflictPolicy::Skip));
    assert!(matches!(
        effects[..],
        [
            Effect::SetPolicy(ConflictPolicy::Skip),
            Effect::SaveSettings(_)
        ]
    ));
}

/// Typed settings fields go as soon as the settings tab is not shown (another tab
/// selected, or the tab closed), as they did when the page was a form. (The import
/// password's own: `backup_passwords_redacted_and_forgotten`.)
#[tokio::test]
async fn typed_passwords_forgotten_when_settings_not_shown() {
    let site = site("prod", "h", "u", Protocol::Ftp);
    let fake = Arc::new(FakeBackend::new().with_site(site.clone()));
    let mut app = loaded(&fake).await;
    app.update(Message::ConnectSite(site.id.clone()));
    for leave in [Message::SelectTab(0), Message::CloseSettings] {
        app.update(Message::OpenSettings);
        app.compare_ignore_input = Some("a, ".into());
        app.editor_input = Some(" ".into());
        app.update(Message::Modifiers(Mods::default()));
        assert_eq!(
            app.compare_ignore_input.as_deref(),
            Some("a, "),
            "kept while shown"
        );
        app.update(leave.clone());
        assert_eq!(app.compare_ignore_input, None, "{leave:?}");
        assert_eq!(app.editor_input, None, "{leave:?}");
    }
}

#[test]
fn section_msg_switches_section() {
    use crate::app::settings::SettingsSection;
    let mut app = App::new();
    app.update(Message::OpenSettings);
    assert_eq!(
        app.settings_tab.as_ref().map(|tab| tab.section),
        Some(SettingsSection::General)
    );
    for section in SettingsSection::ALL {
        settings(&mut app, SettingsMsg::Section(section));
        assert_eq!(
            app.settings_tab.as_ref().map(|tab| tab.section),
            Some(section)
        );
    }
    // Without the tab it does nothing.
    app.update(Message::CloseSettings);
    settings(&mut app, SettingsMsg::Section(SettingsSection::Backup));
    assert!(app.settings_tab.is_none());
}

/// The export screen's title: what the scope names, from the profiles the app holds.
#[tokio::test]
async fn export_title_per_scope() {
    use crate::app::export::ExportTitle;

    let a = site("a", "a.example", "u", Protocol::Ssh);
    let b = site("b", "b.example", "u", Protocol::Ftp);
    let c = site("c", "c.example", "u", Protocol::Ftp);
    let missing = SiteId::new();
    let team = workspace("team", &[&a.id, &b.id, &missing]);
    let fake = FakeBackend::new()
        .with_site(a.clone())
        .with_site(b)
        .with_site(c)
        .with_workspace(team.clone());
    let app = loaded(&fake).await;

    let title = app.export_title(&ExportScope::Site(a.id.clone()));
    assert_eq!(title, Some(ExportTitle::Site { name: "a".into() }));
    assert_eq!(title.unwrap().name(), Some("a"));
    let title = app.export_title(&ExportScope::Workspace(team.id.clone()));
    assert_eq!(
        title,
        Some(ExportTitle::Workspace {
            name: "team".into(),
            sites: 2
        })
    );
    assert_eq!(title.unwrap().name(), Some("team"));
    let title = app.export_title(&ExportScope::All);
    assert_eq!(
        title,
        Some(ExportTitle::All {
            sites: 3,
            workspaces: 1
        })
    );
    assert_eq!(title.unwrap().name(), None);
    assert_eq!(app.export_title(&ExportScope::Site(SiteId::new())), None);
    assert_eq!(
        app.export_title(&ExportScope::Workspace(WorkspaceId::new())),
        None
    );
}

/// The master switch: it is stored and saved, and the backend is told once per change.
#[tokio::test]
async fn agents_switch_saves_and_reaches_the_backend() {
    let fake = Arc::new(FakeBackend::new());
    let backend: Arc<dyn BackendApi> = fake.clone();
    let mut app = App::new();
    assert!(!app.settings.agents_enabled);

    let effects = settings(&mut app, SettingsMsg::Agents(true));
    assert!(app.settings.agents_enabled);
    assert!(
        matches!(
            &effects[..],
            [Effect::SetAgents(true), Effect::SaveSettings(saved)] if saved.agents_enabled
        ),
        "{effects:?}"
    );
    // The same value again: nothing.
    assert!(settings(&mut app, SettingsMsg::Agents(true)).is_empty());

    // The effect's work reaches the fake's switch.
    effects::set_agents(backend.clone(), true).await;
    assert_eq!(fake.agent_switches(), [true]);
    let runs = effects::CompareRuns::default();
    let _ = effects::run(backend.clone(), &runs, Effect::SetAgents(true));

    let effects = settings(&mut app, SettingsMsg::Agents(false));
    assert!(!app.settings.agents_enabled);
    assert!(matches!(effects.first(), Some(Effect::SetAgents(false))));
}

/// The two Copy buttons put the registration command and the JSON on the clipboard.
#[test]
fn copy_buttons_write_the_clipboard() {
    use crate::ui::settings::{agent_command, agent_json};
    let mut app = App::new();
    app.agent_exe = Some(PathBuf::from("/opt/my apps/hoprs"));
    let effects = settings(&mut app, SettingsMsg::CopyAgentCommand);
    let [Effect::WriteClipboard(text)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(text.0, agent_command(app.agent_exe.as_deref()));
    let effects = settings(&mut app, SettingsMsg::CopyAgentJson);
    let [Effect::WriteClipboard(text)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(text.0, agent_json(app.agent_exe.as_deref()));
}

#[test]
fn typing_in_the_password_clears_its_error() {
    let mut app = App::new();
    at_backup(&mut app, "/b.hoprs", BackupScope::Full);
    // Submitting with no password shows the field's error.
    import(&mut app, ImportMsg::Submit);
    let backup = app.import.backup.as_ref().expect("backup");
    assert!(backup.field_error.is_some());
    import(&mut app, ImportMsg::Password(Password("p".into())));
    let backup = app.import.backup.as_ref().expect("backup");
    assert_eq!(backup.field_error, None);
}
