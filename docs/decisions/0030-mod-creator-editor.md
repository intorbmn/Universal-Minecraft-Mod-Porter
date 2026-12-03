# ADR 0030: Mod Creator screen and file editor

- Status: Accepted
- Date: 2026-12-03
- Phase: 15.E

## Context
Users asked for one place in the app to create a mod, pick features, write code file by file
and build. Edits must still go through `MigrationEngine` after a checkpoint (ADR 0005/0006),
and the files UMMP generates from `ummp-mod.toml` must not drift from the feature list
(ADR 0027).

## Decision
- A Creator screen calls `AppServices` only (ADR 0004): `create_mod` (preview first, then
  create), `feature_list`/`feature_apply`, and three new editor services: `mod_files`,
  `read_mod_file`, `save_mod_file`.
- The editor is a plain monospace text area, not a code-editor dependency (Monaco or
  CodeMirror would add megabytes for highlighting only).
- `save_mod_file` takes the SHA-256 the file had when it was opened and refuses if the disk
  differs (optimistic concurrency: a build, an AI edit or another editor may have changed it).
  A new file is "opened" with the hash of empty content. The write is a `FileEdit` applied by
  `apply_now`, so a checkpoint is taken first.
- Files listed in `ummp-mod.toml` `generated` open read-only and cannot be saved: they are
  changed through features. `ummp-mod.toml` itself can be edited.
- Paths go through `resolve_within`; symlinks are not followed; files over 1 MiB, non-UTF-8
  files and projects over 5000 source files are refused; `build`, `.gradle`, `run`, `.git`,
  `.idea`, `out`, `bin` at the root are not listed.
- JSON-to-feature parsing moved to `FeatureChange::from_json`, shared by MCP and the UI.

## Consequences
- No syntax highlighting, completion or Java error markers in the app; the build shows errors.
- Every save makes a checkpoint, so many small saves make many checkpoints.
- Creating a mod from the UI writes directly after the preview the user saw; the
  `plan_token` gate stays MCP-only, because the user clicks Create on the preview itself.
