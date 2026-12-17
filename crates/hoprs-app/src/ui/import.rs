//! "Import sites" in the center: the file, its options (FileZilla's folders question, or
//! a hoprs file's password and mode), the report.

use hoprs_import::ImportReport;
use hoprs_vault::{BackupImportReport, BackupScope, ImportMode};
use iced::widget::{button, column, container, row, rule, scrollable, space, text, text_input};
use iced::{Alignment, Element, Length, Padding};

use crate::app::export::ExportFlow;
use crate::app::import::{
    BackupImport, ImportFlow, ImportMsg, ImportStep, KeepSource, SourceDelete,
};
use crate::app::{App, Message};
use crate::ui::settings::{names, outcome_error};
use crate::ui::site_form::Password;
use crate::ui::strings;
use crate::ui::theme::{self, palette};
use crate::ui::widgets::{busy, confirm, confirm_with, failure, field};

/// One part of the report: its title, how many, and its lines.
#[derive(Debug, PartialEq)]
pub struct Section<'a> {
    pub title: &'static str,
    pub count: usize,
    pub lines: Vec<Line<'a>>,
}

/// A site (or workspace) with its notes or the reason it was skipped.
#[derive(Debug, PartialEq)]
pub struct Line<'a> {
    pub name: &'a str,
    pub notes: Vec<&'a str>,
}

impl<'a> Line<'a> {
    fn plain(name: &'a str) -> Self {
        Self {
            name,
            notes: Vec::new(),
        }
    }
}

/// The report, in its five sections, each with its count (empty ones included).
pub fn report_sections(report: &ImportReport) -> Vec<Section<'_>> {
    fn section<'a>(title: &'static str, lines: Vec<Line<'a>>) -> Section<'a> {
        Section {
            title,
            count: lines.len(),
            lines,
        }
    }
    fn plain(names: &[String]) -> Vec<Line<'_>> {
        names.iter().map(|n| Line::plain(n)).collect()
    }
    vec![
        section(
            strings::import_imported(),
            report
                .imported
                .iter()
                .map(|site| Line {
                    name: &site.name,
                    notes: site.notes.iter().map(String::as_str).collect(),
                })
                .collect(),
        ),
        section(
            strings::import_skipped(),
            report
                .skipped
                .iter()
                .map(|site| Line {
                    name: &site.name,
                    notes: vec![site.reason.as_str()],
                })
                .collect(),
        ),
        section(
            strings::import_workspaces_created(),
            plain(&report.workspaces_created),
        ),
        section(
            strings::import_workspaces_not_created(),
            plain(&report.skipped_workspaces),
        ),
        section(strings::import_failures(), plain(&report.failures)),
    ]
}

fn msg(m: ImportMsg) -> Message {
    Message::Import(m)
}

fn primary(label: &str, on_press: Option<Message>) -> Element<'_, Message> {
    button(text(label).font(theme::INTER_SEMIBOLD))
        .padding(Padding::from([theme::SPACE_2XS, theme::SPACE_MD]))
        .style(theme::button_primary)
        .on_press_maybe(on_press)
        .into()
}

fn secondary(label: &str, on_press: Option<Message>) -> Element<'_, Message> {
    button(text(label))
        .padding(Padding::from([theme::SPACE_2XS, theme::SPACE_XS]))
        .style(theme::button_text)
        .on_press_maybe(on_press)
        .into()
}

fn muted(label: &str) -> Element<'_, Message> {
    text(label)
        .size(theme::TEXT_SM)
        .color(palette().muted)
        .into()
}

/// The reason Import is greyed at step Backup: an export runs (both lock the vault).
pub fn waits_export_note(exporting: bool) -> Option<&'static str> {
    exporting.then(strings::import_waits_export)
}

/// "1 File  2 Options  3 Report", the current one in ink.
fn steps(step: ImportStep) -> Element<'static, Message> {
    let current = match step {
        ImportStep::File | ImportStep::Checking => 0,
        ImportStep::Folders | ImportStep::Backup => 1,
        ImportStep::Running | ImportStep::Report => 2,
    };
    row([
        strings::import_step_file(),
        strings::import_step_options(),
        strings::import_step_report(),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, label)| {
        let color = if i == current {
            palette().ink
        } else {
            palette().muted
        };
        text(label).size(theme::TEXT_XS).color(color).into()
    }))
    .spacing(theme::SPACE_LG)
    .into()
}

fn mono_path(path: &str) -> Element<'_, Message> {
    text(path)
        .font(theme::MONO)
        .size(theme::TEXT_MONO)
        .color(palette().muted)
        .into()
}

/// Step 1: the path, "Choose…", the hint, the offer of FileZilla's file when it was
/// found, and Next. While the file is read (`Checking`) the path stays editable and Next
/// waits.
fn file_view(flow: &ImportFlow) -> Element<'_, Message> {
    let checking = flow.step == ImportStep::Checking;
    let path = row![
        text_input("", &flow.path)
            .on_input(|v| msg(ImportMsg::Path(v)))
            .on_submit_maybe((!checking).then(|| msg(ImportMsg::Next)))
            .font(theme::MONO)
            .size(theme::TEXT_MONO)
            .padding(Padding::from([theme::SPACE_2XS, theme::SPACE_XS]))
            .style(theme::search),
        button(text(strings::choose_file()))
            .padding(Padding::from([theme::SPACE_2XS, theme::SPACE_SM]))
            .style(theme::button_outline)
            .on_press_maybe((!checking).then(|| msg(ImportMsg::Choose))),
    ]
    .spacing(theme::SPACE_XS)
    .align_y(Alignment::Center);
    let mut col = column![
        field(strings::import_file_label(), path.into(), flow.path_error),
        muted(strings::import_file_hint()),
    ]
    .spacing(theme::SPACE_SM);
    if let Some(found) = &flow.filezilla {
        col = col.push(
            row![
                muted(strings::import_filezilla_found()),
                text(found.to_string_lossy())
                    .font(theme::MONO)
                    .size(theme::TEXT_MONO),
                button(text(strings::import_filezilla_use()))
                    .padding(Padding::from([theme::SPACE_2XS, theme::SPACE_SM]))
                    .style(theme::button_outline)
                    .on_press_maybe((!checking).then(|| msg(ImportMsg::UseFilezilla))),
            ]
            .spacing(theme::SPACE_XS)
            .align_y(Alignment::Center),
        );
    }
    if checking {
        col = col.push(muted(strings::import_checking()));
    } else {
        col = col.push(failure(flow.error.as_ref()));
    }
    col.push(
        row![
            primary(strings::next(), (!checking).then(|| msg(ImportMsg::Next))),
            secondary(strings::cancel(), Some(msg(ImportMsg::Close))),
        ]
        .spacing(theme::SPACE_XS)
        .align_y(Alignment::Center),
    )
    .into()
}

/// Step 2 for a hoprs file: the password, Merge or Replace (a full backup) or the note
/// (a partial file), the last attempt's error, Import and Back. Import waits while an
/// export runs (both lock the vault).
fn backup_view<'a>(
    path: &'a str,
    backup: &'a BackupImport,
    exporting: bool,
) -> Element<'a, Message> {
    let password = text_input("", &backup.password.0)
        .on_input(|v| msg(ImportMsg::Password(Password(v))))
        .on_submit(msg(ImportMsg::Submit))
        .secure(true)
        .size(theme::TEXT_SM)
        .padding(Padding::from([theme::SPACE_2XS, theme::SPACE_XS]))
        .style(theme::search);
    let mut col = column![
        mono_path(path),
        field(
            strings::backup_password(),
            password.into(),
            backup.field_error
        ),
        muted(strings::import_password_hint()),
    ]
    .spacing(theme::SPACE_SM);
    col = match backup.scope {
        BackupScope::Full => {
            let mode = |label, mode: ImportMode| {
                button(text(label))
                    .padding(Padding::from([theme::SPACE_2XS, theme::SPACE_MD]))
                    .style(theme::segment(backup.mode == mode))
                    .on_press(msg(ImportMsg::Mode(mode)))
            };
            let hint = match backup.mode {
                ImportMode::Merge => strings::restore_merge_hint(),
                ImportMode::Replace => strings::restore_replace_hint(),
            };
            col.push(field(
                strings::restore_mode(),
                row![
                    mode(strings::restore_merge(), ImportMode::Merge),
                    mode(strings::restore_replace(), ImportMode::Replace),
                ]
                .spacing(theme::SPACE_XS)
                .into(),
                None,
            ))
            .push(muted(hint))
        }
        BackupScope::Partial => col.push(muted(strings::import_partial_note())),
    };
    if let Some(error) = &backup.error {
        col = col.push(outcome_error(strings::restore_failed(), error));
    }
    if let Some(note) = waits_export_note(exporting) {
        col = col.push(muted(note));
    }
    let actions: Element<'a, Message> = if backup.confirm_replace {
        confirm_with(
            strings::restore_replace_confirm(),
            strings::replace(),
            msg(ImportMsg::ConfirmReplace),
            msg(ImportMsg::CancelReplace),
        )
    } else {
        row![
            primary(
                strings::import_action(),
                (!exporting).then(|| msg(ImportMsg::Submit))
            ),
            space::horizontal(),
            secondary(strings::back(), Some(msg(ImportMsg::Back))),
        ]
        .spacing(theme::SPACE_XS)
        .align_y(Alignment::Center)
        .into()
    };
    col.push(actions).into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let flow = &app.import;
    let body: Element<'_, Message> = match flow.step {
        ImportStep::File | ImportStep::Checking => file_view(flow),
        ImportStep::Folders => column![
            mono_path(&flow.path),
            text(strings::import_folders_question()).font(theme::INTER_SEMIBOLD),
            muted(strings::import_folders_hint()),
            row![
                primary(
                    strings::import_folders_yes(),
                    Some(msg(ImportMsg::Start {
                        folders_as_workspaces: true
                    }))
                ),
                button(text(strings::import_folders_no()))
                    .padding(Padding::from([theme::SPACE_2XS, theme::SPACE_MD]))
                    .style(theme::button_outline)
                    .on_press(msg(ImportMsg::Start {
                        folders_as_workspaces: false
                    })),
                space::horizontal(),
                secondary(strings::back(), Some(msg(ImportMsg::Back))),
            ]
            .spacing(theme::SPACE_XS)
            .align_y(Alignment::Center),
        ]
        .spacing(theme::SPACE_SM)
        .into(),
        ImportStep::Backup => match &flow.backup {
            Some(backup) => backup_view(
                &flow.path,
                backup,
                app.export.as_ref().is_some_and(ExportFlow::running),
            ),
            None => space().into(),
        },
        ImportStep::Running => {
            let label = if flow.backup.is_some() {
                strings::restoring()
            } else {
                strings::import_running()
            };
            busy(label, app.busy_phase)
        }
        ImportStep::Report => match (&flow.backup, &flow.report) {
            (Some(backup), _) => match &backup.report {
                Some(report) => column![
                    restore_report(report),
                    primary(strings::done(), Some(msg(ImportMsg::Close))),
                ]
                .spacing(theme::SPACE_MD)
                .into(),
                None => space().into(),
            },
            (None, Some(report)) => report_view(report, &flow.delete, flow.source.as_ref()),
            (None, None) => space().into(),
        },
    };

    let content = column![
        text(strings::import_title())
            .size(theme::TEXT_MD)
            .font(theme::INTER_SEMIBOLD),
        steps(flow.step),
        rule::horizontal(theme::HAIRLINE).style(theme::rule_1px),
        body,
    ]
    .spacing(theme::SPACE_SM)
    .max_width(640);

    scrollable(
        container(content)
            .width(Length::Fill)
            .padding(theme::SPACE_LG),
    )
    .height(Length::Fill)
    .into()
}

/// What the import of a hoprs file did.
fn restore_report(report: &BackupImportReport) -> Element<'_, Message> {
    let mut col = column![text(strings::restore_done(
        report.added_sites,
        report.added_workspaces,
        report.secrets_restored
    ))]
    .spacing(theme::SPACE_SM);
    col = names(
        col,
        strings::backup_secret_errors(),
        report.secret_errors.iter().cloned(),
        true,
    );
    col = names(
        col,
        strings::backup_skipped_sites(),
        report.skipped_sites.iter().cloned(),
        false,
    );
    col = names(
        col,
        strings::backup_skipped_workspaces(),
        report.skipped_workspaces.iter().cloned(),
        false,
    );
    col.into()
}

fn report_view<'a>(
    report: &'a ImportReport,
    delete: &'a SourceDelete,
    source: Option<&'a std::path::PathBuf>,
) -> Element<'a, Message> {
    let sections =
        column(report_sections(report).into_iter().map(section_view)).spacing(theme::SPACE_MD);

    let delete_row: Element<'a, Message> = match delete {
        SourceDelete::Unavailable(KeepSource::NoReport) => space().into(),
        SourceDelete::Unavailable(KeepSource::Failures) => {
            muted(strings::import_failed_keep_source())
        }
        SourceDelete::Unavailable(KeepSource::PasswordsNotSaved(sites)) => column![
            muted(strings::import_passwords_keep_source()),
            column(sites.iter().map(|name| {
                text(name)
                    .font(theme::MONO)
                    .size(theme::TEXT_MONO)
                    .color(palette().ink_2)
                    .into()
            }))
            .spacing(theme::SPACE_3XS),
        ]
        .spacing(theme::SPACE_2XS)
        .into(),
        SourceDelete::Offered => row![
            primary(strings::done(), Some(msg(ImportMsg::Close))),
            space::horizontal(),
            secondary(strings::delete_sitemanager(), Some(msg(ImportMsg::Delete))),
        ]
        .align_y(Alignment::Center)
        .into(),
        SourceDelete::Confirming => column![
            source.map_or_else(
                || space().into(),
                |path| -> Element<'a, Message> {
                    text(path.to_string_lossy())
                        .font(theme::MONO)
                        .size(theme::TEXT_MONO)
                        .color(palette().muted)
                        .into()
                }
            ),
            confirm(
                strings::delete_sitemanager_confirm(),
                msg(ImportMsg::ConfirmDelete),
                msg(ImportMsg::CancelDelete),
            ),
        ]
        .spacing(theme::SPACE_2XS)
        .into(),
        SourceDelete::Deleting => muted(strings::deleting_sitemanager()),
        SourceDelete::Deleted => muted(strings::sitemanager_deleted()),
        SourceDelete::Failed(error) => failure(Some(error)),
    };
    let mut col = column![
        sections,
        rule::horizontal(theme::HAIRLINE).style(theme::rule_1px),
        delete_row
    ]
    .spacing(theme::SPACE_MD);
    if !matches!(delete, SourceDelete::Offered) {
        col = col.push(primary(strings::done(), Some(msg(ImportMsg::Close))));
    }
    col.into()
}

fn section_view(section: Section<'_>) -> Element<'_, Message> {
    let head = text(strings::section_count(section.title, section.count))
        .size(theme::TEXT_XS)
        .font(theme::INTER_SEMIBOLD);
    let error = section.title == strings::import_failures() && section.count > 0;
    let lines: Element<'_, Message> = if section.lines.is_empty() {
        text(strings::import_none())
            .size(theme::TEXT_SM)
            .color(palette().muted)
            .into()
    } else {
        column(section.lines.into_iter().map(|line| {
            let name = text(line.name)
                .font(theme::MONO)
                .size(theme::TEXT_MONO)
                .color(if error {
                    palette().error
                } else {
                    palette().ink
                });
            let mut entry = column![name].spacing(theme::SPACE_3XS);
            for note in line.notes {
                entry = entry.push(text(note).size(theme::TEXT_XS).color(palette().muted));
            }
            entry.into()
        }))
        .spacing(theme::SPACE_XS)
        .into()
    };
    column![head, lines].spacing(theme::SPACE_XS).into()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use hoprs_core::{Error, ErrorKind};

    use super::*;
    use crate::i18n::{Language, set_language};

    #[test]
    fn the_wait_notes_show_only_while_the_other_job_runs() {
        set_language(Language::En);
        assert_eq!(waits_export_note(false), None);
        assert!(waits_export_note(true).is_some_and(|t| t.contains("export is running")));
        let mut app = App::new();
        assert_eq!(crate::ui::export::waits_import_note(&app), None);
        app.import.step = ImportStep::Running;
        app.import.backup = Some(BackupImport::new(BackupScope::Full));
        assert!(crate::ui::export::waits_import_note(&app).is_some());
        // A FileZilla import does not lock the vault.
        app.import.backup = None;
        assert_eq!(crate::ui::export::waits_import_note(&app), None);
    }

    /// Every step builds, for both kinds of file, both scopes of a hoprs file, with and
    /// without FileZilla's file on offer, an error, a pending question and a report, in
    /// every language.
    #[test]
    fn view_builds_for_every_step() {
        let error = Error::new(ErrorKind::NotFound, "No such file");
        for language in Language::ALL {
            set_language(language);
            for offer in [None, Some(PathBuf::from("/home/me/sitemanager.xml"))] {
                for step in [ImportStep::File, ImportStep::Checking] {
                    let mut app = App::new();
                    app.import.filezilla = offer.clone();
                    app.import.step = step;
                    app.import.path = "/a.hoprs".into();
                    let _ = view(&app);
                    app.import.error = Some(error.clone());
                    app.import.path_error = Some(strings::backup_path_required());
                    let _ = view(&app);
                }
            }
            for scope in [BackupScope::Full, BackupScope::Partial] {
                let mut app = App::new();
                app.import.path = "/a.hoprs".into();
                app.import.step = ImportStep::Backup;
                let mut backup = BackupImport::new(scope);
                let _ = view(&app); // a Backup step without its state draws nothing
                backup.password = Password("pw".into());
                backup.mode = ImportMode::Replace;
                backup.field_error = Some(strings::backup_password_required());
                backup.error = Some(error.clone());
                app.import.backup = Some(backup);
                let _ = view(&app);
                if let Some(backup) = app.import.backup.as_mut() {
                    backup.confirm_replace = true;
                }
                let _ = view(&app);
                app.import.step = ImportStep::Running;
                let _ = view(&app);
                app.import.step = ImportStep::Report;
                let _ = view(&app);
                if let Some(backup) = app.import.backup.as_mut() {
                    backup.report = Some(BackupImportReport {
                        added_sites: 2,
                        secret_errors: vec!["Prod: keyring locked".into()],
                        skipped_sites: vec!["Old".into()],
                        skipped_workspaces: vec!["Team".into()],
                        ..BackupImportReport::default()
                    });
                }
                let _ = view(&app);
            }
            let mut app = App::new();
            app.import.path = "/s.xml".into();
            for step in [ImportStep::Folders, ImportStep::Running, ImportStep::Report] {
                app.import.step = step;
                let _ = view(&app);
            }
        }
        set_language(Language::En);
    }
}
