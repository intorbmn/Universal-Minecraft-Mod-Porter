# ADR 0031: Features written by AI

- Status: Accepted
- Date: 2026-12-06
- Phase: 15.F

## Context
Template features (ADR 0027) cover blocks, items, recipes, creative tabs and commands with
fixed properties. Users also want behaviour the templates do not have, written by AI through
the existing providers. AI output must stay `FileEdit`s applied by `MigrationEngine` after a
checkpoint and a per-file human approval (ADR 0005/0006).

## Decision
- `Orchestrator::write_feature`: feature agent (prompt `feature/1`) → validation → review
  agent → per-file approval → checkpointed apply. It reuses the assist pipeline's review,
  approval, audit, cost and rollback code.
- The model gets the request, the version-exact guide (`mod_guide`), the file list, and the
  text of `ummp-mod.toml` and the hand-written files under `src/`. Generated files are listed
  by name only, as read-only.
- Validation (`validate_feature_edits`) keeps the search/replace rules for files the model saw
  and, new here, lets it **create** a file when the search text is empty, the path does not
  exist, is not generated, and is a `.java` file under `src/main/java/` or a `.json`,
  `.mcmeta`, `.lang`, `.toml` or `.txt` file under `src/main/resources/`. Build files,
  generated files, escapes, other folders and binary files are refused with a reason.
- `AppServices::start_ai_feature` runs it as a job with the same `ChannelGate` as AI assist;
  the desktop Run screen shows each diff for approval. The provider is the one saved in
  settings, choosable on the Creator screen.
- No CLI or MCP command: Claude Code and Codex write code themselves (ADR 0028).

## Consequences
- AI cannot change build files or dependencies; a feature that needs a new library must be
  added by hand.
- The feature agent uses the migration agent's model and budget settings.
- AI-written code is not compiled before approval; the build shows errors and AI assist can
  debug them.
