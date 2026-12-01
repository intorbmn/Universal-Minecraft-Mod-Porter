# ADR 0023: Community rule files and port recipes

**Status:** Accepted
**Date:** 2026-12-02
**Scope:** `core/src/rulefile.rs`, `core/src/recipe.rs`, `ummp kb`, `ummp recipe`, `ummp port --recipe`, `docs/COMMUNITY_RULES.md`

## Context

Phase 14.C needs a way for people to share API renames and compatibility rows, and 14.D a way to
share a whole migration ("these options plus these rules"). Both come from strangers, so they are
untrusted input. The maintainer decided (2026-11-27): community data is CC0, it lives in a
separate repository later, and every contribution is reviewed by a person with automatic
validation doing the format work.

Three questions needed an answer:

1. **File format and who guards it.** SQLite exports are opaque in a pull request. Reviewers need
   a text format that diffs well and that the tool can check.
2. **What "validated" means.** A rule that parses can still do nothing, or the wrong thing.
3. **How a recipe's rules reach a port without changing the person's knowledge base.**

## Decision

1. **TOML, `schema = 1`.** A rule file has `[[mapping]]` (the fields of `knowledge::Mapping`),
   `[[compatibility]]` and `[[case]]` rows. Unknown keys are errors, not ignored, so a typo does
   not silently disable a rule. A file with another schema number is refused with a message that
   names both numbers.
2. **A rule is only valid with a test that runs.** Every `[[mapping]]` must be covered by a
   `[[case]]` in the same file (`rule = <from_api>`, optional `version`/`loader` to pick a row).
   `ummp kb validate` feeds `input` through the real `TokenRenameTransformer` and compares with
   `expected`; failures are reported as `file:line`. Validation also reports duplicates and
   conflicts (same version, loader, `from_api` and kind with another `to_api`), inside the folder
   and against the knowledge base given with `--kb`.
3. **Import is plan, then confirm, then write.** `plan_import` validates and lists what would be
   added without writing. `ummp kb import` prints the summary and asks; without a terminal it
   refuses unless `--yes`. Nothing is written when validation has errors, even with `--yes`.
4. **A recipe is a rule file plus options.** `recipe.toml` adds `name`, `description`, `to`, and
   optional `from`, `loader`, `min_confidence`. `port --recipe <name|file>` takes the options the
   flags did not give (flags win) and adds the recipe's rules to an **in-memory copy** of the
   knowledge base for that run (`KnowledgeBase::duplicate_in_memory`, SQLite backup API). The
   person's KB file is never written by a port. A recipe must pass `validate_recipe` before the
   job starts.
5. **Names are file stems.** Recipe names are `[a-z0-9-]`, at most 64 characters, so
   `--recipe ../x` cannot leave the recipes folder (`<data dir>/recipes`). A value that is an
   existing file is used as a path instead.
6. **Untrusted-input limits.** Rule and recipe files are limited to 1 MiB, a folder to 10,000
   files, and symlinks inside a rule folder are skipped.

Name clash: `knowledge::Recipe` is the SQLite row the planner reads (steps `rename`/`warn`). The
file-based type is `recipe::PortRecipe`. They are unrelated and not merged.

## Not done (deliberately, see KNOWN_LIMITATIONS)

- `[[replacement]]` and `[[config_rule]]` (modpack rules) are not importable: the pack engine
  reads them from an embedded file, and loading extra rules there is a separate change.
- `kb import` takes a folder only. Fetching from a release URL needs the download allowlist and a
  hash, and belongs with 14.E.
- Compatibility rows need no case: they are facts, not behaviour.
- Case coverage is per file: a case cannot cover a mapping in another file.

## Consequences

- A maintainer reviewing a rule pull request reads intent; CI (`ummp kb validate`) has already
  checked format, conflicts and behaviour.
- A broken rule cannot reach a user through `import`, and a recipe cannot change the user's KB.
- The SQLite `backup` feature of `rusqlite` is now enabled (no new crate).
- Cases test the token renamer only. A rule that is right for the renamer but wrong for the real
  game still needs a human reviewer; validation proves the rule does what its author says, not
  that the author is right.
