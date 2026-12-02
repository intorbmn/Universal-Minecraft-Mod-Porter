# Phase 15 PR 1 — Mod Creator core: templates and generator (15.A + 15.B)

**Status:** proposed, waiting for the user's approval. No code yet.
**Request:** `docs/phase/phase-15-mod-creator.md`; guide: `docs/guides/phase-15-mod-creator.md`.

## Intent

A person picks a loader, a Minecraft version and a few features and gets a buildable mod project
in a new folder, without writing build files by hand. This PR delivers the generator in `core/`
and its tests. Screens, JDK manager, build button, AI and the MCP tools are later PRs (15.C–15.I).

## Decided by the user (2026-12-02)

- Versions in this PR: **1.21.1 and 1.20.1 for Forge, NeoForge and Fabric** (six combinations).
- Features in this PR: **block, item, recipe, creative tab**. Commands come later.
- From 2026-11-27: loaders are Forge, NeoForge and Fabric; no Free/Pro split.

## Goals, non-goals, anti-goals

- **Goals:** `ModSpec` in, project files out; templates are data, so adding a version is adding
  rows, not Rust; generated output is identical on every run (golden tests).
- **Non-goals now:** building the jar, JDK handling, UI, AI, MCP, commands, mod updates after
  generation.
- **Anti-goals:** templates containing Mojang code or real-looking sample names in repo
  fixtures (CLAUDE.md); a generator that can write outside its target folder.

## Approaches considered

1. **Insert snippets into shared files** (marker comments in `Mod.java`). Smallest templates,
   but two features editing one file can conflict, and removing a feature means editing text.
2. **One file per feature plus one generated registry file (picked).** A feature only adds its
   own files (a Java class, assets, lang entries, recipe JSON). The one shared Java file, which
   lists the features to register, is rendered from the feature list, so features never edit the
   same text and removing a feature is "render again without it".
3. **Parse and edit Java syntax trees.** Most flexible, needs a Java parser; far too big.

Shared JSON (lang file, creative-tab contents) is also rendered from the feature list, for the
same reason as the registry file.

## Design

**Data.** `core/src/creator_templates.toml`, embedded like `loader_templates.toml`:

- `[[base]]` per `(loader, minecraft)`: the files every mod needs (build files reuse the existing
  `loader_templates.toml` rows for NeoForge and Fabric 1.21.1; Forge rows and the 1.20.1 rows are
  new, pinned from the official MDKs/example mods with the source named in a comment).
- `[[feature]]` per `(id, loader, minecraft)`: files to add, with placeholders
  `@MOD_ID@ @PACKAGE@ @PACKAGE_PATH@ @NAME@ @CLASS@`, plus the lines it contributes to the
  rendered registry, lang file and tab list.
- A row declares a Minecraft range (`1.20.1`, `1.21.1`); a missing row means "not supported", and
  the generator reports it by name instead of guessing.

**Code (`core/src/creator.rs`).**

- `ModSpec { loader, minecraft, mod_id, name, package, features: Vec<FeatureId> }`.
- `validate(&ModSpec) -> Result<(), CreatorError>`: `mod_id` matches `^[a-z][a-z0-9_]{1,63}$`;
  `package` is dot-separated Java identifiers, not keywords; `name` is non-empty and has no control
  characters; the loader/version pair has a `[[base]]`; every feature has a row for it; features
  are unique. Every failure names the field.
- `generate(&ModSpec) -> Result<Vec<GeneratedFile>, CreatorError>`: pure, sorted by path, no I/O.
- `create_project(&ModSpec, parent, engine, store) -> Result<PathBuf>`: the target folder is
  `parent/<mod_id>`, resolved with `resolve_within`, and must not exist or must be empty. Files
  are written through `MigrationEngine::apply_edit_set` as `FileEdit`s with an empty `original`
  (new files) after a checkpoint, so a failure rolls back. Confirmed (user, and
  `LocalFileSystem::write`): the write path creates new files and their parent folders, so no
  second writer is needed. The first test still proves it end to end.

**Not changed:** `loader_templates.toml` keeps serving loader conversion (Phase 9).

## Tests (each must be able to fail)

- Golden file trees for an empty mod, for each of the six loader × version pairs.
- Golden output per feature on each pair (block, item, recipe, tab), and a spec with all four.
- Two features together never touch the same file; removing a feature gives exactly the tree of a
  spec without it.
- Validation: bad `mod_id`, Java keyword in the package, unknown version, unsupported feature,
  duplicate feature, existing non-empty target (all refused, nothing written).
- A generated path that would leave the target (`..`) is refused.
- Same spec twice gives byte-identical output.
- Mutation checks on the starred ones (validation, path guard, registry rendering).

## Left to the builder

Exact pinned versions of Gradle plugins and loaders per row (taken from the official MDKs, listed
in the ADR), the Java code of each feature, the file names inside each template, and the error
message wording.

## Open points that need the maintainer later

- Compiling a generated mod per loader × version (CI matrix) is 15.G; this PR proves structure
  with golden files only, so a template can still be wrong at compile time until 15.D/15.G.
- ADR 0026 records the template format once this design is approved.
