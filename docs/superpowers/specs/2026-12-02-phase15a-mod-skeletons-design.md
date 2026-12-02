# Phase 15.A — Mod skeletons and project generator: design

Status: draft for user review (2026-12-02). Parent: `docs/phase/phase-15-mod-creator.md`,
guide `docs/guides/phase-15-mod-creator.md` §5 15.A.

## Intent
A user (desktop app, CLI, later Claude Code/Codex through MCP) gives loader, Minecraft
version, mod ID, name and package; UMMP writes a new, empty but buildable mod project.
Feature code (block, item, recipe, creative tab, command) is 15.B and inserts into these
skeletons, so the skeleton is the base every later milestone builds on.

## Goals
- Data-driven skeletons, one per **loader × era**, not per exact version.
- Loader/tooling version numbers looked up **online** from official sources, with a bundled
  fallback table when offline (user decision 2026-12-02, option 2).
- Generation goes through `MigrationEngine` with a checkpoint into a new, empty directory.
- One entry point in `AppServices`, used by a new CLI command now and by the app (15.E) and
  MCP (15.H) later.

## Non-goals (15.A)
- Features (15.B), JDK manager (15.C), building (15.D), UI (15.E), AI (15.F), old eras
  (15.G, down to 1.12.x), MCP tools (15.H), textures/models (15.I).
- Downloading Minecraft or running Gradle.

## Anti-goals
- Shipping Mojang code or assets, or names that look like real Minecraft APIs in fixtures.
- A skeleton that only looks right: each era must be proven to build (see Tests).

## Approaches considered
- **A. UMMP skeletons as data (chosen by the user).** Per-era directories of template files
  with `{{placeholders}}`. UMMP controls the content, 15.B can insert at known anchors, MCP
  reuses it. Cost: UMMP maintains one skeleton per era.
- B. Download and patch official MDKs / example mods. Always current, but depends on
  third-party archive layouts, differs per loader, ships example code to strip, and carries
  its own license terms. Rejected by the user.
- C. Generate files from Rust code. Rejected in the guide (templates must be data).

## Scope (decided by the user, 2026-12-02)
- **First PR:** every loader from Minecraft 1.20.x up to the newest version each of the three
  loaders supports (Forge, NeoForge, Fabric), split into eras where the toolchain or Java
  changes (for example 1.20.1–1.20.4 on Java 17, 1.20.5–1.21.x on Java 21, 26.x on Java 25).
  NeoForge starts where it exists in that range.
- **Later (15.G):** back to Minecraft 1.12.x.
- **Never:** 1.11.x and older.

## Design

### Skeleton data
```
core/skeletons/
  eras.toml                      # era list: loader, mc range, skeleton dir, java, gradle
  fabric-modern/
    manifest.toml                # files, placeholders used, feature anchors (for 15.B)
    files/...                    # build.gradle, settings.gradle, gradle.properties,
                                 # src/main/java/{{package_path}}/{{main_class}}.java,
                                 # src/main/resources/fabric.mod.json, lang/en_us.json,
                                 # pack.mcmeta (where the era needs it) ...
  forge-1.20/  neoforge-1.21/  ...
```
- Embedded with `include_str!` lists or a build-time table (implementer's call; no new
  dependency if `include_str!` is enough).
- Placeholders: `mod_id`, `mod_name`, `package`, `package_path`, `main_class`,
  `minecraft_version`, `loader_version`, `api_version` (Fabric API), `mappings`,
  `gradle_version`, `java_version`, `pack_format`. Unknown placeholder in a file = test fails.
- Anchors for 15.B: comment markers such as `// ummp:registrations` in the main class and
  `// ummp:client` where needed, listed in `manifest.toml`.
- Mappings: official Mojang mappings where the toolchain supports them (Fabric Loom
  `officialMojangMappings()`, ForgeGradle/NeoGradle official), so no Yarn lookup is needed
  in the modern eras.

### Version resolution (providers crate)
`providers` already owns HTTP (`fetch_limited`). New `providers::loader_versions`:
- Fabric: loader from `https://meta.fabricmc.net/v2/versions/loader/<mc>`; Fabric API from
  the Fabric Maven metadata
  (`maven.fabricmc.net/net/fabricmc/fabric-api/fabric-api/maven-metadata.xml`), newest
  `+<mc>` build.
- Forge: `files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json`
  (`<mc>-recommended`, else `<mc>-latest`).
- NeoForge: `maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml`, newest
  stable version whose prefix matches the Minecraft version.
- Size-limited, timeout as `fetch_limited`; parse errors are errors, not guesses.
- Fallback: `core/skeletons/versions.toml` (loader, mc → versions), used when offline, and
  reported in the output ("offline: used bundled versions from <date>").
- Gradle version, plugin versions (Loom, ForgeGradle, NeoGradle/ModDevGradle) and Java come
  from `eras.toml`, not online.
- Verify the exact endpoints and the NeoForge 26.x version scheme during implementation;
  record them in the ADR.

### Generation
- `ModSpec { loader, minecraft, mod_id, name, package }` validated before anything is
  written: mod ID `^[a-z][a-z0-9_]{1,63}$`, package is a Java package of lowercase
  identifiers, name non-empty, (loader, minecraft) must fall in a shipped era.
- Output directory: new, empty or missing; default
  `D:\Claude\ummp-mods\<mod_id>-<mc>-<loader>-<time>` on Windows, `~/ummp-mods/...`
  elsewhere (same pattern as `ummp-ports`). Paths from templates pass `resolve_within`.
- Files are rendered in memory, then written as one `EditSet` through `MigrationEngine`
  after a checkpoint, so rollback removes the generated files.
- **Binary files:** the Gradle wrapper needs `gradle/wrapper/gradle-wrapper.jar`. The engine
  is text-only today; 15.A adds create-only binary assets to it (checkpointed, removed on
  rollback). The wrapper jar (Gradle, Apache-2.0) is embedded per Gradle version used.
- Result: files written, versions used and their source (online/fallback), required Java
  version, and next steps ("install Java N", "build in 15.D").

### Entry points
- `AppServices::create_mod(spec, out) -> CreateModView` (core).
- CLI: `ummp new --loader <fabric|forge|neoforge> --mc <version> --mod-id <id> --name <name>
  --package <pkg> [--out <dir>] [--offline]`, JSON output with `--json`.
- `ummp new --list` prints the supported loader × version ranges.

## Tests (each must be able to fail)
- Golden file trees per shipped era (synthetic `demo_widget` / `com.example.demowidget`).
- Every placeholder in every skeleton file is known and replaced (no `{{` left).
- Invalid mod ID, package, unsupported version, non-empty output dir: refused, nothing
  written.
- Version lookup against a fake local HTTP server for each source; malformed JSON/XML
  refused; offline uses the fallback and says so.
- Rollback removes all generated files including the binary wrapper jar.
- **Builds:** a manual-dispatch CI workflow generates one mod per era and runs
  `./gradlew build` with the right JDK; required before 15.A is marked done. Not on every PR
  (needs network and minutes).
- Mutation checks on the starred tests per README §4.

## Docs and ADR
- ADR 0026: skeleton format, eras, online version sources and fallback, binary assets in
  the engine.
- `PROJECT_STATUS.md`, phase file, `CHANGELOG.md`, `KNOWN_LIMITATIONS.md` (eras shipped,
  network needed for current versions), `docs/CLI.md` (`ummp new`).

## Left to the implementer
Embedding mechanism, exact file list per era, internal module names, fallback table refresh
script.
