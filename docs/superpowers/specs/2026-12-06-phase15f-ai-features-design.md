# Phase 15.F — Write a feature with AI (design)

Approved under the user's standing delegation (2026-12-02: pick the most reasonable option,
ask only when a test by the user is needed).

## Intent
In the Creator screen, the user describes a feature in plain words ("a block that gives
speed when walked on"). AI writes the code into the mod. Nothing is written until the user
approves each file's diff. Template features (15.B) stay the main path; AI covers what the
templates do not.

## Approaches
1. **Reuse the assist pipeline with a feature prompt (chosen).** Orchestrator gets a
   `write_feature` entry: feature agent → validation → review agent → per-file approval
   (`ChannelGate`, the Run screen's existing diff/approve UI) → `MigrationEngine` after a
   checkpoint. Smallest change; the approval, audit, cost and cancel/rollback already exist.
2. AI emits new `ummp-mod.toml` features. Rejected: AI is wanted exactly where the fixed
   feature kinds do not reach.
3. AI writes whole files with no review/approval. Rejected: breaks ADR 0005 and the
   "nothing written without approval" requirement.

## Decisions
- Context: `ummp-mod.toml`, the version-exact guide (`mod_guide`) and the hand-written text
  files under `src/` (budgeted); generated files are listed by name as read-only.
- Edits: search/replace on files in context (existing rules), plus **new files** when the
  search text is empty, the path does not exist, is not a generated file, and is under
  `src/main/java/` (`.java`) or `src/main/resources/` (`.json`, `.mcmeta`, `.lang`, `.toml`,
  `.txt`). Everything else is rejected with a reason.
- Provider: the one saved in settings, choosable on the Creator screen (same setting as the
  AI tab). OpenAI uses the same model mapping as AI assist.
- Surfaces: core + app job + Tauri + Creator screen. No CLI/MCP command: agents in Claude
  Code/Codex write code themselves (15.H).

## Tests
Scripted provider: new file + main-class edit applied after approval; escape path,
generated file, existing-path create and disallowed folder rejected; declined → nothing
written; job through `AppServices` with approvals; Vitest for the Creator AI section.
