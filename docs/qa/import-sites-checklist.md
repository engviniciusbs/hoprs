# Import sites checklist (Plan 18, not released)

Automated rows first, then the steps that need a person, a real file dialog and, for most of
them, three operating systems and a second machine.

## One screen for `.hoprs` files and FileZilla (2026-12-17)

| Check | Result |
| --- | --- |
| The header says what a file is: full or partial, by its version; a file that is not a hoprs file reads as none; only the start of the file is read (by inspection of the code, not by a test) | Pass: `backup_scope_reads_the_header`, `backup_scope_of_other_files` (hoprs-vault) |
| The file name never decides: a `.hoprs` renamed to `.xml`, `.bak` or no extension is still a hoprs file | Pass: `the_name_does_not_decide` (hoprs-vault), `identify_import_by_content` (hoprs-app backend) |
| FileZilla's XML is told by its first byte (after an optional BOM and whitespace); anything else is refused with "This is not a .hoprs file or FileZilla's sitemanager.xml" | Pass: `identify_import_by_content`, `fake_backend_identify_import` |
| Step 1 sends the trimmed path off the UI thread, and the file decides the next step (FileZilla to the folders question, a hoprs file to the password, an error back to step 1); a new path clears the error | Pass: `the_file_decides_the_next_step`, `import_flow_steps` |
| An empty path is refused before anything is read; the field starts empty | Pass: `import_flow_steps` |
| FileZilla is offered, with "Use", only when its file is there (a directory or a missing path is not) | Pass: `filezilla_is_offered_only_when_found`, `find_filezilla_answers_only_a_file` |
| A late answer for a path that has since changed does not move the screen | Pass: `a_late_answer_for_another_path_is_dropped` |
| A partial file has no Replace and always imports with Merge | Pass: `a_partial_file_has_no_replace` |
| A full backup with Replace chosen, then Back and a partial file: the mode is Merge again, the password empty | Pass: `a_new_file_starts_from_merge` |
| Replace asks first; confirming sends the original path; nothing starts while an export runs | Pass: `restore_replace_needs_extra_confirmation` |
| The typed password never shows in `Debug` and is dropped on every way out of the screen (another form, Settings, a tab, Close) | Pass: `backup_passwords_redacted_and_forgotten`, `typed_passwords_forgotten_when_settings_not_shown` |
| A failed import (wrong password, file deleted after step 1) returns to the password with the error and the field empty; Back works | Pass: `a_failed_backup_import_returns_to_the_password` |
| A result that lands while the screen is left (success, failure, FileZilla) is shown when the screen is opened again, once | Pass: `a_result_that_landed_unseen_is_shown_on_return` |
| One vault operation at a time: no import during an export, no export during an import | Pass: `one_export_at_a_time_and_not_during_a_restore`, `one_export_at_a_time_for_drive_too` |
| FileZilla's folders question, report and "Delete sitemanager.xml" are as before | Pass: `import_report_sections`, `delete_source_needs_confirmation` |
| An import never sets the agent access level of a site | Pass: `restore_never_sets_the_access_level`, `imported_sites_have_no_agent_access` |
| Every step builds, in every language, with and without the FileZilla offer, with errors and the Replace question | Pass: `view_builds_for_every_step` |
| The effects reach the backend (the identify call) | Pass: `effects_reach_the_backend` |
| The entries: the sidebar footer and the ⋯ menu (above "Export everything…"), Ctrl+K finds it by "import", "hoprs" or "filezilla" | Pass: `sidebar_options_offer_import_and_export`, `palette_finds_import_by_either_word` |
| The export screen says how to open the file, once, after a file export and after a Drive export (the Drive text says to download it first), and nothing before or after a failure | Pass: `import_hint_after_an_export` |
| Counts and report texts in English and pt-BR | Pass: `english_counts_and_backup_reports`, `pt_br_counts_and_backup_reports` |
| Every new text in English, pt-BR and Turkish; no key or `strings.rs` function left unused | Pass: `every_en_key_is_used`, `strings_rs_keys_exist`, `catalogs_parse_without_errors`, `same_keys_and_variables_in_both_languages`, `pt_br_values_differ_from_english` |
| The file dialogs, the empty site list entry, a real partial file on a second machine and the look of the screen | NEEDS HUMAN: steps below |

### NEEDS HUMAN

Use a build of this branch. Make three files first with the export screen: a full backup
(everything), a partial file (one site) and, to try the wrong cases, a copy of the full backup
renamed to `backup.xml` and another with no extension. Keep FileZilla's `sitemanager.xml` at
hand (any copy) and an empty text file.

1. **File dialog, Linux.** Sidebar "Import sites…", then "Choose…". The dialog is titled
   "Choose a .hoprs file or FileZilla's sitemanager.xml", starts in the home folder and has two
   filters: "hoprs and FileZilla files" (`.hoprs`, `.xml`) and "All files". With "All files",
   the copy with no extension can be picked. hoprs builds `rfd` with `xdg-portal` only, so the
   dialog is the desktop portal's; without a portal, `rfd` falls back to `zenity`: try both
   if you can.
2. **File dialog, Windows.** The same. The filters show in the dialog's file type list; "All
   files" shows `backup` with no extension and picks it.
3. **File dialog, macOS.** The dialog has no filters (the system merges them, so hoprs sets
   none): every file can be picked, including the renamed ones. The title and the home folder
   are the same. After picking, Next reads the file and answers by content.
4. **The file decides.** On each system: the full backup, the one renamed `.xml` and the one
   with no extension all go to the password step. `sitemanager.xml` goes to the folders
   question. The empty text file shows "This is not a .hoprs file or FileZilla's
   sitemanager.xml" on step 1 and the path stays editable.
5. **Full backup, Merge.** Use a vault that already has other sites. Type the password: the
   report lists what came in, the sites you had stay, and the passwords work (open a site that
   needs one). Settings → Backup has no restore panel now: "Import backup…" opens this same
   screen.
6. **Full backup, Replace.** Choose Replace, then Import: the screen asks first. Cancel keeps
   everything. Confirm: only the file's sites, workspaces and passwords remain. Go Back before
   confirming, choose the partial file instead: the mode is Merge again and no Replace is
   offered.
7. **Partial file.** Import the one-site file into a vault that lacks the site: the screen
   shows "This file holds one site or one workspace. What is new is added; the sites and
   workspaces you have stay." and has no Merge/Replace choice. The site is added with its
   password. Import it again: the site is reported as already here and kept. Repeat with a
   workspace file. Do it once on a second computer.
8. **Wrong password.** Type a wrong password: the screen shows "Nothing was imported" with
   the error, the password field is empty, and Back returns to the file. The vault is unchanged.
9. **File deleted after step 1.** Pick a file, reach the password step, delete the file, then
   Import: the error shows at the password step and Back works.
10. **FileZilla offered and not offered.** With FileZilla's `sitemanager.xml` in its usual
    place (`~/.config/filezilla` on Linux and macOS, `%APPDATA%\FileZilla` on Windows), step 1
    shows "FileZilla found on this computer", the path and "Use"; Use goes straight to the
    folders question. Without the file, the line is not there. The path field starts empty in
    both cases.
11. **Leaving during the import.** Start a full backup import with Replace on a large vault (or
    a slow disk), click a site in the sidebar before it ends, then open "Import sites…" again:
    the report, or the error if it failed, is shown once. Do the same with a wrong password
    typed (the error is there on return) and with FileZilla.
12. **Entries.** The footer reads "Import sites…". The ⋯ menu has "Import sites…" above
    "Export everything…". Ctrl+K: typing "import", "hoprs" or "filezilla" finds "Import sites
    (.hoprs or FileZilla)…" (Ctrl+Shift+K inside a terminal). With no site saved, the list
    shows "New site" and "Import sites…". Settings → Backup shows "Import backup…".
13. **After an export.** Export to a file: the screen says, once, "To open it on another
    computer: "Import sites…", at the bottom of the hoprs sidebar." With Google Drive after
    an upload, the text also says to download it from Drive first. A failed export shows no
    such line.
14. **Languages.** Settings → General → Language: Português and Türkçe. Walk steps 1, 2 and 3
    for each kind of file: nothing is cut off, no English is left (the footer, the menu, the
    palette entry, the file dialog title and filters, the report included).
15. **Keyboard only.** Open the screen from Ctrl+K, Tab through File, Choose…, Next; on the
    password step Tab to the password (Enter imports), Merge/Replace and Import. Back, Done
    and the other buttons work from the keyboard.
16. **hoprs 1.6.0 and older.** On the released 1.6.0, the partial file opens in Settings →
    Backup → "Restore backup…" with Merge. On 1.5.0 it answers "Unsupported backup version".
    This is what the README says.

## Window check (2026-12-17, debug build in a Linux container, not in CI)

Seen in the running window:

- FileZilla's `sitemanager.xml` offered on step 1, used (folders question), and the report shown.
- An unsupported file refused with the error on step 1.
- A one-site file renamed `.bak`, opened in an empty profile: a wrong password first, then the right one.
- A full backup merged over an existing site: the site was kept and listed in the report.
- The same backup with Replace: the question first, then the sites became exactly the backup's (a site not in it was removed).
- "Import backup…" in Settings → Backup.
- The hint after an export.
- The footer and the screen in pt-BR and Turkish.

Not covered there: the native file dialog, a keyring (the container had none), macOS and Windows.
