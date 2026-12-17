# Plan 18: One "Import sites" screen

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One "Import sites" screen opens both `.hoprs` files and FileZilla's `sitemanager.xml`, and every place that exports has a visible way back.

**Architecture:** `hoprs-vault` learns to classify a file from its header; the app backend turns that into an `ImportSource`. The FileZilla import flow (`app/import.rs`, `ui/import.rs`) grows a backup branch and absorbs the restore panel of Settings. Entry points then all send `Message::OpenImport`.

**Tech Stack:** Rust 1.99.1, iced 0.14, Fluent catalogs, rfd 0.18.

**Spec:** `docs/superpowers/specs/2026-12-17-import-sites-design.md`

## Global Constraints

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --all-features -- -D warnings` clean on every commit. Only `hoprs-app` may depend on iced.
- Tests pass on Linux, macOS and Windows: `tempfile`, never a literal `/tmp` that is read or written. No `#[ignore]`d test that needs the network. Never build under `/tmp`.
- File kind is decided by content, never by extension. The export file format does not change.
- Typed passwords use `Password` (redacted `Debug`) and leave the state when the screen is left or the import starts.
- `en.ftl` is the reference; `pt-BR.ftl` and `tr.ftl` carry the same keys. Exact copy is in the table below. Remove keys and `strings.rs` functions nobody uses any more.
- Never touch git config. Commit with `git -c user.name="Vinícius Sarmento" -c user.email="97029142+engviniciusbs@users.noreply.github.com" commit`, message ending in `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`.

## Copy

| key | en | pt-BR | tr |
|---|---|---|---|
| `import-sites` (new) | Import sites… | Importar sites… | Siteleri içe aktar… |
| `palette-import` (new) | Import sites (.hoprs or FileZilla)… | Importar sites (.hoprs ou FileZilla)… | Siteleri içe aktar (.hoprs veya FileZilla)… |
| `import-backup` (new) | Import backup… | Importar backup… | Yedeği içe aktar… |
| `import-title` | Import sites | Importar sites | Siteleri içe aktar |
| `import-step-options` (replaces `import-step-folders`) | 2  Options | 2  Opções | 2  Seçenekler |
| `import-file-label` | File | Arquivo | Dosya |
| `import-file-hint` | A .hoprs file exported from hoprs, or FileZilla's sitemanager.xml. Passwords go to the system keyring. | Um arquivo .hoprs exportado pelo hoprs ou o sitemanager.xml do FileZilla. As senhas vão para o keyring do sistema. | hoprs'tan dışa aktarılmış bir .hoprs dosyası veya FileZilla'nın sitemanager.xml dosyası. Parolalar sistem anahtarlığına gider. |
| `import-filezilla-found` (new) | FileZilla found on this computer | FileZilla encontrado neste computador | Bu bilgisayarda FileZilla bulundu |
| `import-filezilla-use` (new) | Use | Usar | Kullan |
| `import-checking` (new) | Reading the file… | Lendo o arquivo… | Dosya okunuyor… |
| `import-password-hint` (new) | The password typed when the file was exported. | A senha digitada quando o arquivo foi exportado. | Dosya dışa aktarılırken girilen parola. |
| `import-partial-note` (new) | This file holds one site or one workspace. What is new is added; the sites and workspaces you have stay. | Este arquivo tem um site ou um workspace. O que é novo é adicionado; os sites e workspaces que você tem continuam. | Bu dosyada bir site veya bir çalışma alanı var. Yeni olanlar eklenir; sahip olduğunuz siteler ve çalışma alanları kalır. |
| `import-action` (new) | Import | Importar | İçe aktar |
| `restoring` | Decrypting the file… this takes a few seconds | Descriptografando o arquivo… isso leva alguns segundos | Dosyanın şifresi çözülüyor… bu birkaç saniye sürer |
| `restore-failed` | Nothing was imported | Nada foi importado | Hiçbir şey içe aktarılmadı |
| `restore-done` | Imported { $sites }, { $workspaces } and { $secrets }. | Importados { $sites }, { $workspaces } e { $secrets }. | { $sites }, { $workspaces } ve { $secrets } içe aktarıldı. |
| `backup-secret-errors` | Passwords not saved in the keyring | Senhas não salvas no keyring | Anahtarlığa kaydedilemeyen parolalar |
| `pick-import` (new) | Choose a .hoprs file or FileZilla's sitemanager.xml | Escolher um arquivo .hoprs ou o sitemanager.xml do FileZilla | Bir .hoprs dosyası veya FileZilla'nın sitemanager.xml dosyasını seçin |
| `pick-filter-import` (new) | hoprs and FileZilla files | Arquivos do hoprs e do FileZilla | hoprs ve FileZilla dosyaları |
| `pick-filter-all` (new) | All files | Todos os arquivos | Tüm dosyalar |
| `settings-backup-description` | Save your sites, workspaces and passwords to a file, or import them from one. | Salve seus sites, workspaces e senhas em um arquivo, ou importe-os de um. | Sitelerinizi, çalışma alanlarınızı ve parolalarınızı bir dosyaya kaydedin veya bir dosyadan içe aktarın. |
| `error-import-unknown-file` (new) | This is not a .hoprs file or FileZilla's sitemanager.xml | Este não é um arquivo .hoprs nem o sitemanager.xml do FileZilla | Bu bir .hoprs dosyası veya FileZilla'nın sitemanager.xml dosyası değil |
| `export-import-hint` (new) | To open it on another computer: "Import sites…", at the bottom of the hoprs sidebar. | Para abrir em outro computador: "Importar sites…", no rodapé da barra lateral do hoprs. | Başka bir bilgisayarda açmak için: hoprs kenar çubuğunun altındaki "Siteleri içe aktar…". |
| `export-import-hint-drive` (new) | To open it on another computer: download it from Drive, then "Import sites…", at the bottom of the hoprs sidebar. | Para abrir em outro computador: baixe do Drive e use "Importar sites…", no rodapé da barra lateral do hoprs. | Başka bir bilgisayarda açmak için: Drive'dan indirin, ardından hoprs kenar çubuğunun altındaki "Siteleri içe aktar…". |

Removed: `import-filezilla`, `import-path-required` (use `backup-path-required`), `restore-backup`, `restore`, `pick-sitemanager`, `pick-filter-xml`, `pick-restore`.

## Review Focus

- A full backup with Replace chosen, then Back and a partial file: the mode must be Merge again (Task 2, `a_new_file_starts_from_merge`).
- The path edited while the file is being read: the late answer must not move the screen (Task 2, `a_late_answer_for_another_path_is_dropped`).
- A `.hoprs` renamed to `.xml`, `.bak` or no extension still opens as a hoprs file (Task 1, `the_name_does_not_decide`).
- Screen left during a hoprs import that then fails: the failure is there on return (Task 2, `a_result_that_landed_unseen_is_shown_on_return`).
- The file deleted between step 1 and Import: the error shows at step 2 and the user can go Back (Task 2, `a_failed_backup_import_returns_to_the_password`).

---

### Task 1: Tell the two kinds of file apart

**Files:**
- Modify: `crates/hoprs-vault/src/export.rs`, `crates/hoprs-vault/src/lib.rs` (re-export), `crates/hoprs-app/src/backend/mod.rs`, `crates/hoprs-app/src/backend/fake.rs`, the three catalogs and `ui/strings.rs` as the coded error needs (`error-import-unknown-file`)
- Test: the test modules of `export.rs` and `backend/mod.rs`

**Interfaces (produces):**
```rust
// hoprs-vault
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupScope { Full, Partial }
/// `None`: the file does not start with the hoprs magic. Reads only the header.
pub fn backup_scope(path: &Path) -> Result<Option<BackupScope>>;

// hoprs-app backend
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportSource { Backup(BackupScope), Filezilla }
// BackendApi
async fn identify_import(&self, path: PathBuf) -> Result<ImportSource>;
```
`FakeBackend::identify_import` answers `Filezilla` for a path whose extension is `xml`, else `Backup(Full)`, with a builder `with_import_source(ImportSource)` to fix the answer.

- [ ] **Step 1: Failing vault tests.** `backup_scope_reads_the_header`: an `ExportScope::All` export gives `Some(Full)`, a site export `Some(Partial)`. `the_name_does_not_decide`: the same file copied to `x.xml` and to `x` gives the same answers. `backup_scope_of_other_files`: empty, 3 bytes and `<?xml` give `Ok(None)`; the magic alone gives code `backup-truncated`; version 9 gives `backup-unsupported-version`; a missing path is an `Err`.
- [ ] **Step 2:** `cargo test -p hoprs-vault backup_scope`: fails to compile. Implement with the existing `Header::decode` (read at most `HEADER_LEN` bytes plus the file length; no Argon2 run). Run again: pass.
- [ ] **Step 3: Failing backend tests** (real backend, tempfile). `identify_import_by_content`: a real export is `Backup(..)`; `<FileZilla3>`, `\u{feff}<?xml` and `\n  <?xml` are `Filezilla`; `PK\x03\x04…`, an empty file and plain text give `ErrorKind::Protocol` with code `import-unknown-file` and message "This is not a .hoprs file or FileZilla's sitemanager.xml"; a missing file is an `Err`; a directory is an `Err`.
- [ ] **Step 4:** Implement `identify_import` with `blocking(..)`, off the vault lock, reading at most 4 KiB for the `<` test. Add the error key to the three catalogs. Tests pass.
- [ ] **Step 5:** fmt, clippy, `cargo test -p hoprs-vault -p hoprs-app`. Commit: `vault, app: tell a hoprs file from FileZilla's by content`.

### Task 2: One screen, and no restore panel in Settings

**Files:**
- Modify: `crates/hoprs-app/src/app/import.rs`, `app.rs`, `effects.rs`, `app/settings.rs`, `app/export.rs`, `app/lifecycle.rs`, `app/dialogs.rs`, `ui/import.rs`, `ui/settings.rs`, `ui/strings.rs`, the three catalogs
- Test: `app/tests/import_settings.rs`, `app/tests/export.rs`, the test module of `ui/import.rs`

**Interfaces:**
- Consumes: `ImportSource`, `BackupScope`, `BackendApi::identify_import`.
- Produces:
```rust
pub enum ImportStep { File, Checking, Folders, Backup, Running, Report }
pub struct BackupImport {
    pub scope: BackupScope,
    pub password: Password,
    pub mode: ImportMode,              // starts as Merge
    pub confirm_replace: bool,
    pub field_error: Option<&'static str>,
    pub error: Option<Error>,          // the last attempt's
    pub report: Option<BackupImportReport>,
}
// ImportFlow gains:
//   backup: Option<BackupImport>     Some once the file is known to be hoprs's
//   filezilla: Option<PathBuf>       the sitemanager.xml found in its usual place
//   unseen: bool                     a result landed while the screen was not shown
// ImportMsg gains: UseFilezilla, Password(Password), Mode(ImportMode), Submit, ConfirmReplace, CancelReplace
// Message gains: FilezillaFound(Option<PathBuf>), ImportIdentified { path: PathBuf, result: Result<ImportSource, Error> },
//                ImportFilePicked(Option<PathBuf>)
// Effect gains: FindFilezilla(PathBuf), IdentifyImport(PathBuf), PickImportFile
// App: pub fn restore_running(&self) -> bool   // import running with `backup` set
```
Removed: `PickTarget`, `Effect::PickFile`, `Message::FilePicked`, `BackupMsg`, `BackupPanel`, `Backup`, `App::backup`, `SettingsMsg::Backup`. `BackupState` stays (the export uses it). `Effect::RestoreBackup` and `Message::BackupRestored` stay.

Behaviour the signatures do not say:
- `OpenImport` starts a new flow (empty path) unless one runs, the screen is already shown, or `unseen` is set (then it shows the result and clears `unseen`). It returns `FindFilezilla` when `filezilla_default` is set; the effect answers the path only if it is a file.
- `Next` with an empty path sets `path_error` to `strings::backup_path_required()`; else `Checking` and `IdentifyImport`. `UseFilezilla` fills the path and does the same. Editing the path while `Checking` returns to `File`.
- `ImportIdentified` counts only in `Checking` with the same trimmed path; an `Err` returns to `File` with `error`. Each identified hoprs file builds a fresh `BackupImport`.
- `ImportFilePicked` counts only at step `File`.
- `Submit` at `Backup`: nothing while an export runs; an empty password sets `field_error` to `strings::backup_password_required()`; Replace asks first (`confirm_replace`); then the password leaves the state and `RestoreBackup` goes out. `Mode(Replace)` is ignored for a partial file.
- `BackupRestored(Err)` returns to `Backup` with the error; `Ok` goes to `Report` and reloads the profiles. Either sets `unseen` if the screen is not shown; so does `Imported`.
- After every update, if the import screen is not shown, its typed password and `confirm_replace` are dropped (the hook in `app.rs` that did it for Settings).
- The file dialog: title `pick-import`, filters `pick-filter-import` (`hoprs`, `xml`) then `pick-filter-all` (`*`), starting at home.

- [ ] **Step 1: Rewrite the tests first.** Port `import_flow_steps`, `backup_passwords_redacted_and_forgotten`, `restore_replace_needs_extra_confirmation`, `typed_passwords_forgotten_when_settings_not_shown` (keep its settings-field half) and the two export tests that drive `BackupMsg`, keeping every assertion that still has a meaning. Add: `the_file_decides_the_next_step` (Filezilla → `Folders`, Backup → `Backup`, `Err` → `File` with the error), `filezilla_is_offered_only_when_found`, `a_partial_file_has_no_replace` (after `Mode(Replace)` the effect still carries `ImportMode::Merge`, and no question is asked), and the four Task 2 tests named in Review Focus.
- [ ] **Step 2:** Run `cargo test -p hoprs-app import`: fails to compile.
- [ ] **Step 3:** Implement the state, effects and messages above. Classify the new messages in `lifecycle.rs` and `dialogs.rs` as their neighbours are: user input like `Import(_)`, answers like `Imported(_)`.
- [ ] **Step 4:** `ui/import.rs`: the steps header reads File, Options, Report; step File has the offer line (text, the path in mono, "Use") only when `filezilla` is set; step Backup shows the path, password field with its hint, then for a full file the Merge/Replace segments with today's hints, for a partial one `import-partial-note`, the error under `restore-failed`, and "Import" / "Back"; Report shows `restore_report` (moved here from `ui/settings.rs`) with "Done". The password field submits on Enter. `ui/settings.rs`: the panel goes; the second button is "Import backup…" → `OpenImport`.
- [ ] **Step 5:** Render tests: `view` is built for every step, both scopes, with and without the offer.
- [ ] **Step 6:** fmt, clippy, `cargo test --workspace`. Commit: `app: one Import sites screen for .hoprs files and FileZilla`.

### Task 3: Every way out has a way back

**Files:**
- Modify: `ui/sidebar.rs`, `app/menu.rs`, `ui/menu.rs`, `app/palette.rs`, `ui/export.rs`, `ui/strings.rs`, the three catalogs
- Test: `app/tests/menu.rs`, `app/tests/palette.rs`, the test module of `ui/export.rs`

**Interfaces:** `MenuAction::Import` (icon `DownloadSimple`, label `import-sites`, no shortcut), `PaletteItem::Import` (renames `ImportFilezilla`), `ui::export::import_hint(app: &App) -> Option<&'static str>`.

- [ ] **Step 1: Failing tests.** `sidebar_options_offer_import_and_export`: the items are `[ShowWorkspaces, ShowSites, Import, ExportAll]`, only `Import` has `rule_before`, choosing index 2 shows `Form::Import`, index 3 the export. `palette_finds_import_by_either_word`: the queries "import", "hoprs" and "filezilla" each list `PaletteItem::Import`, which opens the screen. `import_hint_after_an_export`: `None` before and on failure; the file text after a file export; the Drive text after an upload.
- [ ] **Step 2:** Run them: fail. Implement; the hint is muted text under the success report, above "Done". The sidebar footer uses `import-sites`; the empty list has a second action "Import sites…" under "New site".
- [ ] **Step 3:** Check the footer fits 256 px in the three languages (the gear must stay visible); if a label does not fit, say so in the report.
- [ ] **Step 4:** fmt, clippy, `cargo test --workspace`. Commit: `app: offer Import sites next to every export`.

### Task 4: Documents

**Files:** `README.md`, `CHANGELOG.md` (`## Unreleased`), `CLAUDE.md`, `docs/ROADMAP.md` and `docs/ARCHITECTURE.md` if they describe the old screens, `docs/superpowers/plans/2026-11-12-01-followups.md`, new `docs/qa/import-sites-checklist.md`

- [ ] **Step 1:** README: every "Import from FileZilla" and "Restore backup…" passage (Updates, First steps, Backup and export, Google Drive) names the new screen; "Backup and export" gains a short "Opening a .hoprs file" passage with the steps, and one sentence says that hoprs 1.6.0 and older have it in Settings → Backup → "Restore backup…".
- [ ] **Step 2:** CHANGELOG entry. Follow-ups: mark "Restoring a partial file has no wording of its own" resolved, reword "Restore from Google Drive", add a Plan 18 section (open a `.hoprs` by double-click or drop; site and README screenshots still show the old footer label, if they do; what the reviews left). CLAUDE.md: links to this spec, plan and checklist, and one status line.
- [ ] **Step 3:** QA checklist: automated rows with the test names, NEEDS HUMAN rows with steps (the file dialog's filters on three systems, a partial file, a full file with Replace, a wrong password, FileZilla offered and not offered, leaving during the import, the three languages).
- [ ] **Step 4:** Leave older QA checklists and older changelog sections as they are: they record past releases. Commit: `docs: describe the Import sites screen`.
