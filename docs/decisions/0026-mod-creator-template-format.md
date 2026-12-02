# ADR 0026: Mod Creator template format

**Status:** Accepted
**Date:** 2026-12-02
**Scope:** `core/src/creator.rs`, `core/src/creator_templates.toml`, Phase 15.A/15.B

## Context

Phase 15 generates a new mod project from a loader, a Minecraft version and a feature list. Every
loader × version has different build files, registration code and resource folder names (for
example `recipes/` became `recipe/` in 1.21). The set will grow toward every moddable version, so
adding a version must not mean writing Rust. The user decided (2026-12-02): Forge, NeoForge and
Fabric on 1.20.1 and 1.21.1 first, with the features block, item, recipe and creative tab.

## Decision

1. **Templates are data.** One embedded TOML file, `schema = 1`, like `loader_templates.toml`.
   `[[base]]` rows hold the files every mod of a `(loader, minecraft)` needs. `[[feature]]` rows
   hold the files one feature adds. A row matches a spec when its `loader` and `minecraft` equal the
   spec's, or are `"any"` (shared JSON such as models). A feature is **supported** only when a row
   with the exact loader and version exists; otherwise the generator names the missing pair.
2. **Features never edit the same text.** A feature adds its own files. Three shared outputs are
   rendered from the feature list through slots in the base files: `@@REGISTRY@@` (registration
   code), `@@LANG@@` (lang entries, joined with commas) and `@@TAB_ITEMS@@` (creative-tab items).
   Each feature row may contribute `registry`, `lang` and `tab_items` snippets, concatenated in
   the order the features were chosen. Removing a feature is generating again without it.
3. **Placeholders** are `@MOD_ID@ @NAME@ @PACKAGE@ @PACKAGE_PATH@ @CLASS@`; a path may use them too.
   An unknown `@WORD@` left in output is an error, not text to ship.
4. **Validation before anything is built.** `mod_id` matches `^[a-z][a-z0-9_]{1,63}$`; `package`
   is dot-separated Java identifiers that are not keywords; `name` is non-empty without control
   characters; features are unique and each `requires` entry is also chosen.
5. **Writing.** `generate` is pure and sorted. `create_project` writes into `<parent>/<mod_id>`
   (new or empty, resolved with `resolve_within`) through `MigrationEngine::apply_edit_set` as
   new-file `FileEdit`s after a checkpoint (ADR 0005/0006). No second writer exists.
6. **Build files are pinned from the official MDK or example mod**, with the source named in a
   comment on each row. A row without a verified pin is not shipped: a combination is either
   supported with a cited source or listed as unsupported.

## Consequences

- Generated projects are byte-identical for the same spec, so golden tests are exact.
- Golden tests prove structure, not that the mod compiles; compiling each combination is 15.D
  (build in the app) and 15.G (CI matrix). Until then a template can be wrong at compile time.
- Without the creative-tab feature, blocks and items are registered but not placed in a tab.
- Templates reference vanilla textures by name only; textures and models made for the user are
  15.I.

## Rejected alternatives

- **Marker comments in shared files:** two features can collide, removal means editing text.
- **A Java syntax-tree editor:** needs a Java parser; far larger than the problem.
- **Templates as Rust code:** every new version becomes a code change and a release.
