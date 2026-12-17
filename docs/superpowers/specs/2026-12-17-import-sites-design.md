# One "Import sites" screen: design

Approved by the author on 2026-12-17 (in conversation). Plan: `docs/superpowers/plans/2026-12-17-18-import-sites.md`.

## Why

Users exported `.hoprs` files and then did not find how to open them; the author forgot too. The export is reachable from right-click, the ⋯ menu, Ctrl+K and the forms, but the way back is only Settings → Backup → "Restore backup…", under another name. The sidebar button and the palette say only "Import from FileZilla", which reads as "not for you" to someone holding a `.hoprs` file.

## Goals

- Someone holding a `.hoprs` file finds where to open it without help, from the sidebar.
- One screen for both kinds of file; hoprs tells them apart by content, never by file name.
- The export screen says how to open the file it just made.

## Non-goals

- Opening a `.hoprs` by double-click or by dropping it on the window (needs installer work on three systems, and a drop already means "upload"). Follow-up.
- Reading from Google Drive, merging conflicting sites, any change to the file format or to what Merge and Replace do.

## Approaches considered

1. **One screen, the file decides** (chosen). One entry, one name, no question the file already answers.
2. Rename only ("Import or restore…") and keep two screens. Cheaper, but two places remain, which is the problem.
3. One screen that first asks "FileZilla or hoprs?". One more step, and the file answers it.

## Design

**Entries**, all opening the same screen: the sidebar footer ("Import sites…", in place of "Import from FileZilla"), the ⋯ menu (above "Export everything…"), Ctrl+K ("Import sites (.hoprs or FileZilla)…", so typing either word finds it), the empty site list (under "New site"), and Settings → Backup ("Import backup…", in place of "Restore backup…"; the restore panel there goes away).

**Step 1, File.** An empty path field, "Choose…", and the hint naming both kinds. If FileZilla's `sitemanager.xml` exists in its usual place, a line offers it with "Use", which goes straight on. The field no longer starts filled with FileZilla's path. "Next" reads the start of the file, off the UI thread:

- the `HOPRSVLT` magic: a hoprs file, full or partial by its header version; header errors (truncated, unsupported version) show here;
- otherwise, first byte `<` (after an optional UTF-8 BOM and whitespace): FileZilla; a bad XML fails later with the importer's own error, as today;
- anything else: "This is not a .hoprs file or FileZilla's sitemanager.xml".

**Step 2, Options.** FileZilla: the folders question, unchanged. A hoprs file: the password, with a hint that it is the one typed at export. A full backup also offers Merge (default) or Replace, which keeps its confirmation. A partial file has no mode choice, only a note that new things are added and what is here stays.

**Step 3, Report.** FileZilla's is unchanged, "Delete sitemanager.xml" included. A hoprs file shows today's restore report. A wrong password returns to step 2 with the error and an empty password field.

**Kept rules.** One vault operation at a time: a hoprs import does not start during an export, nor an export during a hoprs import. The typed password never shows in `Debug`, and is dropped when the screen is left. Agent access is never set by an import.

**Left while running** (my call): the import goes on, and its result, success or failure, is shown when the screen is opened again. Settings kept a restore's outcome until now, so dropping it would be a regression.

**Export screen.** After a successful export, one line: to open it on another computer, "Import sites…" at the bottom of the sidebar (for Google Drive: download it first).

Texts in English, Brazilian Portuguese and Turkish.
