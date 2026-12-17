//! "Import sites", in three steps in the center (no modal): the file, its options, then
//! the report. The file decides the second step, by its content: FileZilla's
//! `sitemanager.xml` asks the folders question, a `.hoprs` file asks its password (and,
//! for a full backup, Merge or Replace). FileZilla's report offers "Delete
//! sitemanager.xml" behind an inline confirmation.
//!
//! The typed password lives in the flow only while the screen is shown: it leaves inside
//! the effect (a [`SecretString`]) when the import starts, and is dropped when the screen
//! is left ([`App::forget_import_password`]). An import goes on when the screen is left;
//! a result that lands meanwhile is shown when the screen is opened again (`unseen`).

use std::path::{Path, PathBuf};

use hoprs_core::Error;
use hoprs_import::ImportReport;
use hoprs_vault::{BackupImportReport, BackupScope, ImportMode};
use secrecy::SecretString;

use super::{App, Effect, Form};
use crate::backend::ImportSource;
use crate::ui::site_form::Password;
use crate::ui::strings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportStep {
    /// Which file.
    File,
    /// The start of the file is read (off the UI thread) to tell what it is.
    Checking,
    /// FileZilla: "Turn FileZilla folders into workspaces?"
    Folders,
    /// A hoprs file: its password, and for a full backup Merge or Replace.
    Backup,
    /// The import runs (off the UI thread).
    Running,
    Report,
}

/// Why "Delete sitemanager.xml" is not offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeepSource {
    /// No report yet.
    NoReport,
    /// Some sites or workspaces could not be written: the file is their only copy.
    Failures,
    /// These sites' passwords could not be saved (keyring): the file is their only copy.
    PasswordsNotSaved(Vec<String>),
}

/// "Delete sitemanager.xml" after the report.
#[derive(Debug, Clone, PartialEq)]
pub enum SourceDelete {
    /// Not offered, and why.
    Unavailable(KeepSource),
    Offered,
    /// Asked in place; nothing is deleted before the confirmation.
    Confirming,
    Deleting,
    Deleted,
    Failed(Error),
}

#[derive(Debug, Clone)]
pub enum ImportMsg {
    Path(String),
    /// "Choose…": the system file dialog.
    Choose,
    /// "Use" on the line that offers FileZilla's `sitemanager.xml`: fills the path and
    /// goes on.
    UseFilezilla,
    Next,
    Back,
    /// The answer to the folders question starts the import.
    Start {
        folders_as_workspaces: bool,
    },
    /// The typed password of a hoprs file: its `Debug` never shows it.
    Password(Password),
    /// Merge or Replace (a full backup only).
    Mode(ImportMode),
    /// "Import" on a hoprs file.
    Submit,
    ConfirmReplace,
    CancelReplace,
    Delete,
    ConfirmDelete,
    CancelDelete,
    Close,
}

/// The options and outcome of a hoprs file, from the moment it is identified.
#[derive(Debug)]
pub struct BackupImport {
    pub scope: BackupScope,
    pub password: Password,
    /// Merge unless Replace is chosen (a partial file is always merged).
    pub mode: ImportMode,
    /// "Replace" asked once and waits for its confirmation.
    pub confirm_replace: bool,
    /// What is wrong with the fields.
    pub field_error: Option<&'static str>,
    /// Why the last attempt imported nothing.
    pub error: Option<Error>,
    pub report: Option<BackupImportReport>,
}

impl BackupImport {
    pub fn new(scope: BackupScope) -> Self {
        Self {
            scope,
            password: Password::default(),
            mode: ImportMode::Merge,
            confirm_replace: false,
            field_error: None,
            error: None,
            report: None,
        }
    }

    /// The mode the import runs with: a partial file only merges.
    fn effective_mode(&self) -> ImportMode {
        match self.scope {
            BackupScope::Full => self.mode,
            BackupScope::Partial => ImportMode::Merge,
        }
    }

    /// Empties the password field, and drops the question that would send it.
    fn forget_password(&mut self) {
        self.password = Password::default();
        self.confirm_replace = false;
    }
}

#[derive(Debug)]
pub struct ImportFlow {
    pub step: ImportStep,
    /// The file, as typed or chosen (shown in mono).
    pub path: String,
    pub path_error: Option<&'static str>,
    /// Reading, identifying or parsing the file failed: shown at step 1.
    pub error: Option<Error>,
    /// FileZilla's report.
    pub report: Option<ImportReport>,
    /// The file the import read: the one "Delete" removes.
    pub source: Option<PathBuf>,
    pub delete: SourceDelete,
    /// `Some` once the file is known to be a hoprs file.
    pub backup: Option<BackupImport>,
    /// FileZilla's `sitemanager.xml`, found in its usual place: offered at step 1.
    pub filezilla: Option<PathBuf>,
    /// A result landed while the screen was not shown: opening it shows that result.
    pub unseen: bool,
}

impl Default for ImportFlow {
    fn default() -> Self {
        Self::new()
    }
}

impl ImportFlow {
    /// Step 1, with an empty path.
    pub fn new() -> Self {
        Self {
            step: ImportStep::File,
            path: String::new(),
            path_error: None,
            error: None,
            report: None,
            source: None,
            delete: SourceDelete::Unavailable(KeepSource::NoReport),
            backup: None,
            filezilla: None,
            unseen: false,
        }
    }

    pub fn running(&self) -> bool {
        self.step == ImportStep::Running
    }

    /// Reads the typed path (step 1): `Checking` and the effect that identifies it, or
    /// the reason it can't be used.
    fn check(&mut self) -> Vec<Effect> {
        let trimmed = self.path.trim();
        if trimmed.is_empty() {
            self.path_error = Some(strings::backup_path_required());
            return Vec::new();
        }
        let path = PathBuf::from(trimmed);
        self.path_error = None;
        self.error = None;
        self.step = ImportStep::Checking;
        vec![Effect::IdentifyImport(path)]
    }
}

/// Whether the report allows deleting the source file. It never does while the file is
/// the only copy of something: a site or workspace that failed, or a password the
/// keyring refused.
fn source_delete(report: &ImportReport) -> SourceDelete {
    if !report.failures.is_empty() {
        return SourceDelete::Unavailable(KeepSource::Failures);
    }
    let lost: Vec<String> = report
        .imported
        .iter()
        .filter(|site| site.secret_not_saved)
        .map(|site| site.name.clone())
        .collect();
    if lost.is_empty() {
        SourceDelete::Offered
    } else {
        SourceDelete::Unavailable(KeepSource::PasswordsNotSaved(lost))
    }
}

impl App {
    /// Whether the center shows the import screen.
    pub fn import_shown(&self) -> bool {
        matches!(self.form, Some(Form::Import))
    }

    /// A hoprs file is being imported: it locks the vault, so no export starts.
    pub fn restore_running(&self) -> bool {
        self.import.running() && self.import.backup.is_some()
    }

    /// "Import sites…": shows the flow, from the start unless an import runs, the screen
    /// is shown already, or a result landed unseen (then that result is shown). A new
    /// flow looks for FileZilla's `sitemanager.xml` in its usual place.
    pub(super) fn open_import(&mut self) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.import.unseen {
            self.import.unseen = false;
        } else if !self.import.running() && !self.import_shown() {
            self.import = ImportFlow::new();
            if let Some(path) = &self.filezilla_default {
                effects.push(Effect::FindFilezilla(path.clone()));
            }
        }
        self.form = Some(Form::Import);
        effects
    }

    /// The look for FileZilla's file answered: the path if it is a file there.
    pub(super) fn filezilla_found(&mut self, path: Option<PathBuf>) {
        self.import.filezilla = path;
    }

    /// The typed password and the Replace question go when the screen is not shown.
    pub(super) fn forget_import_password(&mut self) {
        if !self.import_shown()
            && let Some(backup) = self.import.backup.as_mut()
        {
            backup.forget_password();
        }
    }

    pub(super) fn import_msg(&mut self, msg: ImportMsg) -> Vec<Effect> {
        // One at a time: an export and a hoprs import both lock the vault.
        let exporting = self.export_running();
        let flow = &mut self.import;
        match msg {
            ImportMsg::Path(path) => {
                if matches!(flow.step, ImportStep::File | ImportStep::Checking) {
                    flow.path = path;
                    flow.path_error = None;
                    flow.error = None;
                    // The answer on its way is about another file: it won't count.
                    flow.step = ImportStep::File;
                }
            }
            ImportMsg::Choose => {
                if flow.step == ImportStep::File {
                    return vec![Effect::PickImportFile];
                }
            }
            ImportMsg::UseFilezilla => {
                if flow.step == ImportStep::File
                    && let Some(path) = &flow.filezilla
                {
                    flow.path = path.to_string_lossy().into_owned();
                    return flow.check();
                }
            }
            ImportMsg::Next => {
                if flow.step == ImportStep::File {
                    return flow.check();
                }
            }
            ImportMsg::Back => {
                if matches!(flow.step, ImportStep::Folders | ImportStep::Backup) {
                    // The next file is identified afresh: nothing typed here stays.
                    flow.backup = None;
                    flow.step = ImportStep::File;
                }
            }
            ImportMsg::Start {
                folders_as_workspaces,
            } => {
                if flow.step == ImportStep::Folders {
                    let path = PathBuf::from(flow.path.trim());
                    flow.step = ImportStep::Running;
                    flow.source = Some(path.clone());
                    return vec![Effect::ImportFilezilla {
                        path,
                        folders_as_workspaces,
                    }];
                }
            }
            ImportMsg::Password(password) => {
                if flow.step == ImportStep::Backup
                    && let Some(backup) = flow.backup.as_mut()
                {
                    backup.password = password;
                    backup.field_error = None;
                }
            }
            ImportMsg::Mode(mode) => {
                if flow.step == ImportStep::Backup
                    && let Some(backup) = flow.backup.as_mut()
                    && backup.scope == BackupScope::Full
                {
                    backup.mode = mode;
                    backup.confirm_replace = false;
                }
            }
            ImportMsg::Submit => {
                if exporting || flow.step != ImportStep::Backup {
                    return Vec::new();
                }
                let Some(backup) = flow.backup.as_mut() else {
                    return Vec::new();
                };
                if backup.password.0.is_empty() {
                    backup.field_error = Some(strings::backup_password_required());
                    return Vec::new();
                }
                backup.field_error = None;
                if backup.effective_mode() == ImportMode::Replace {
                    // Replace drops everything not in the backup: asked once more.
                    backup.confirm_replace = true;
                    return Vec::new();
                }
                return self.start_backup_import();
            }
            ImportMsg::ConfirmReplace => {
                if let Some(backup) = flow.backup.as_mut()
                    && backup.confirm_replace
                    && backup.effective_mode() == ImportMode::Replace
                {
                    backup.confirm_replace = false;
                    return self.start_backup_import();
                }
            }
            ImportMsg::CancelReplace => {
                if let Some(backup) = flow.backup.as_mut() {
                    backup.confirm_replace = false;
                }
            }
            ImportMsg::Delete => {
                if flow.delete == SourceDelete::Offered {
                    flow.delete = SourceDelete::Confirming;
                }
            }
            ImportMsg::CancelDelete => {
                if flow.delete == SourceDelete::Confirming {
                    flow.delete = SourceDelete::Offered;
                }
            }
            ImportMsg::ConfirmDelete => {
                if flow.delete == SourceDelete::Confirming
                    && let Some(source) = flow.source.clone()
                {
                    flow.delete = SourceDelete::Deleting;
                    return vec![Effect::DeleteSitemanager(source)];
                }
            }
            ImportMsg::Close => {
                if self.import_shown() {
                    self.form = None;
                }
            }
        }
        Vec::new()
    }

    /// Sends the import of a hoprs file with the typed password, which leaves the flow.
    fn start_backup_import(&mut self) -> Vec<Effect> {
        if self.export_running() {
            return Vec::new();
        }
        let flow = &mut self.import;
        if flow.step != ImportStep::Backup {
            return Vec::new();
        }
        let Some(backup) = flow.backup.as_mut() else {
            return Vec::new();
        };
        if backup.password.0.is_empty() {
            return Vec::new();
        }
        // From here on only the effect holds the password.
        let password = SecretString::from(std::mem::take(&mut backup.password.0));
        let mode = backup.effective_mode();
        backup.confirm_replace = false;
        backup.error = None;
        backup.report = None;
        let path = PathBuf::from(flow.path.trim());
        flow.source = Some(path.clone());
        flow.step = ImportStep::Running;
        vec![Effect::RestoreBackup {
            path,
            password,
            mode,
        }]
    }

    /// The start of the file was read. Only the answer about the file being checked now
    /// counts (the path may have been edited meanwhile).
    pub(super) fn import_identified(
        &mut self,
        path: &Path,
        result: Result<ImportSource, Error>,
    ) -> Vec<Effect> {
        let flow = &mut self.import;
        if flow.step != ImportStep::Checking || Path::new(flow.path.trim()) != path {
            return Vec::new();
        }
        match result {
            Ok(ImportSource::Filezilla) => {
                flow.backup = None;
                flow.step = ImportStep::Folders;
            }
            Ok(ImportSource::Backup(scope)) => {
                flow.backup = Some(BackupImport::new(scope));
                flow.step = ImportStep::Backup;
            }
            Err(error) => {
                flow.backup = None;
                flow.error = Some(error);
                flow.step = ImportStep::File;
            }
        }
        Vec::new()
    }

    /// The file dialog answered (`None`: cancelled). It counts at step 1 only.
    pub(super) fn import_file_picked(&mut self, path: Option<PathBuf>) {
        let flow = &mut self.import;
        if flow.step != ImportStep::File {
            return;
        }
        if let Some(path) = path {
            flow.path = path.to_string_lossy().into_owned();
            flow.path_error = None;
            flow.error = None;
        }
    }

    /// A result reached the flow: if the screen is not shown, it is shown on return.
    fn mark_unseen(&mut self) {
        if !self.import_shown() {
            self.import.unseen = true;
        }
    }

    /// The FileZilla import finished. Its sites reach the sidebar whatever is shown now.
    pub(super) fn imported(&mut self, result: Result<ImportReport, Error>) -> Vec<Effect> {
        if !self.import.running() || self.import.backup.is_some() {
            return Vec::new();
        }
        self.mark_unseen();
        let flow = &mut self.import;
        match result {
            Ok(report) => {
                flow.delete = source_delete(&report);
                flow.report = Some(report);
                flow.step = ImportStep::Report;
                vec![self.load_profiles()]
            }
            Err(error) => {
                // Nothing was applied: back to the file, with the reason.
                flow.error = Some(error);
                flow.source = None;
                flow.step = ImportStep::File;
                Vec::new()
            }
        }
    }

    /// The import of a hoprs file finished; what it changed reaches the sidebar.
    pub(super) fn backup_restored(
        &mut self,
        result: Result<BackupImportReport, Error>,
    ) -> Vec<Effect> {
        if !self.restore_running() {
            return Vec::new();
        }
        self.mark_unseen();
        let flow = &mut self.import;
        let Some(backup) = flow.backup.as_mut() else {
            return Vec::new();
        };
        match result {
            Ok(report) => {
                backup.report = Some(report);
                flow.step = ImportStep::Report;
                vec![self.load_profiles()]
            }
            Err(error) => {
                // Nothing was applied: back to the password, with the reason.
                backup.error = Some(error);
                flow.step = ImportStep::Backup;
                Vec::new()
            }
        }
    }

    pub(super) fn sitemanager_deleted(&mut self, result: Result<(), Error>) {
        let flow = &mut self.import;
        if flow.delete == SourceDelete::Deleting {
            flow.delete = match result {
                Ok(()) => SourceDelete::Deleted,
                Err(error) => SourceDelete::Failed(error),
            };
        }
    }
}
