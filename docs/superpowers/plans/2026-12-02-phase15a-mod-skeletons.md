# Phase 15.A Mod Skeletons Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `ummp new` creates an empty, buildable Forge/NeoForge/Fabric mod project for Minecraft 1.20.x to the newest version each loader supports.

**Architecture:** Per-era skeleton directories (data) under `core/skeletons/`, rendered with placeholders filled from the user's spec and from loader versions looked up online (`providers`) with a bundled fallback. Files are written as one `EditSet` through `MigrationEngine` after a checkpoint. `AppServices::create_mod` is the single entry point; the CLI calls it now, the app and MCP later.

**Tech Stack:** Rust (core, providers, cli), TOML data, `ureq` via `providers::download::fetch_limited`, GitHub Actions for the build matrix.

**Spec:** `docs/superpowers/specs/2026-12-02-phase15a-mod-skeletons-design.md`

## Global Constraints
- Versions: Minecraft 1.20.x up to the newest version each loader supports (Forge, NeoForge, Fabric). Nothing below 1.20 in this PR; never 1.11.x or older.
- Templates are data files, not Rust code. No Mojang code or assets. Fixtures use synthetic names: mod ID `demo_widget`, name `Demo Widget`, package `com.example.demowidget`.
- Only `providers` does HTTP. Every fetch is size-limited (`fetch_limited`) and has a timeout.
- Writes only through `MigrationEngine::apply_edit_set` after a checkpoint; every path passes `resolve_within`.
- Output directory must be missing or empty. Default `D:\Claude\ummp-mods\<mod_id>-<mc>-<loader>-<time>` on Windows, `~/ummp-mods/...` elsewhere.
- Mappings: official Mojang mappings in every era of this PR.
- Every new test must be able to fail; starred tests are mutation-checked (README §4).
- Next ADR number: 0026.
- The four CI commands pass before each commit (CLAUDE.md).

## Review Focus
1. A Minecraft version inside the supported range but with no published loader build (for example a NeoForge gap): must fail with a clear message, not generate an unbuildable project.
2. Offline or a source returning HTML/garbage: must use the fallback table and say so, never write a project with empty version fields.
3. A mod ID or package that is valid by regex but a Java keyword (`package`, `class`): must be refused.
4. An output path that exists and is non-empty, or is a file: refused before any write.
5. Rollback after a failure midway (including the binary wrapper jar): the output directory is left empty.

---

### Task 1: Binary file creation in the engine

**Files:**
- Modify: `core/src/migration.rs` (`EditSet`, `MigrationEngine::apply`)
- Test: `core/src/migration.rs` (unit tests module)

**Interfaces:**
- Produces: `pub struct BinaryFile { pub path: PathBuf, pub bytes: Vec<u8> }`; `EditSet.creates: Vec<BinaryFile>` (default empty). `apply_edit_set` treats a set with only `creates` as non-empty.

- [ ] **Step 1: Write failing tests** `binary_creates_are_written_and_rolled_back` ★: an `EditSet` with one text edit and one `BinaryFile` (`[0x50, 0x4B, 0x03, 0x04, 0, 0xFF]`) into an empty temp project; after `apply_edit_set` the file bytes are identical; `store.restore(cp, root)` leaves the directory with no files. And `binary_create_outside_project_is_refused`: path `../x.jar` → `ApplyFailed`, nothing written.
- [ ] **Step 2:** `cargo test -p ummp-core binary_create` → FAIL (no field `creates`).
- [ ] **Step 3:** Add the type and field; in `apply`, write each create with `resolve_within` + `project.fs.write(&abs, &bytes)`; update the 3 `EditSet {` construction sites if they do not use `..Default::default()`; include `creates` in the empty check.
- [ ] **Step 4:** Run tests → PASS; run the four CI commands.
- [ ] **Step 5:** Commit `feat(engine): create binary files through the migration engine`.

### Task 2: Skeleton model, era lookup and renderer

**Files:**
- Create: `core/src/skeleton.rs`, `core/skeletons/eras.toml`
- Modify: `core/src/lib.rs` (`pub mod skeleton;`)

**Interfaces:**
- Produces:
  - `pub enum ModLoader { Forge, NeoForge, Fabric }` with `FromStr`/`Display` (`forge`, `neoforge`, `fabric`).
  - `pub struct Era { pub id: String, pub loader: ModLoader, pub min_mc: String, pub max_mc: Option<String>, pub java: u32, pub gradle: String, pub plugin_version: String, pub skeleton: String }`
  - `pub fn eras() -> &'static [Era]`; `pub fn era_for(loader: ModLoader, mc: &str) -> Option<&'static Era>` (inclusive range via `compare_versions`; `max_mc = None` = open-ended).
  - `pub struct SkeletonFile { pub path: String, pub body: SkeletonBody }`, `pub enum SkeletonBody { Text(&'static str), Binary(&'static [u8]) }`.
  - `pub fn skeleton_files(era: &Era) -> &'static [SkeletonFile]`.
  - `pub fn render(template: &str, values: &BTreeMap<&str, String>) -> Result<String, SkeletonError>`: replaces `{{key}}`; an unknown or unclosed placeholder is an error.
  - `pub enum SkeletonError { UnknownPlaceholder(String), Unclosed, UnsupportedVersion { loader, mc } }` (thiserror).

- [ ] **Step 1: Write failing tests**: `render_replaces_known_placeholders` (`"{{mod_id}}:{{mod_id}}"` → `"demo_widget:demo_widget"`); `render_rejects_unknown_placeholder` ★ (`{{nope}}` → `UnknownPlaceholder("nope")`); `render_rejects_unclosed`; `era_for_picks_the_range` (each era's `min_mc` maps to that era; `1.19.4` → `None`; `1.11.2` → `None`); `eras_do_not_overlap_per_loader` ★.
- [ ] **Step 2:** Run → FAIL.
- [ ] **Step 3:** Implement. `eras.toml` lists the eras of Task 3; parse once with `OnceLock` like `adapter/loader.rs`. Embed files with `include_str!`/`include_bytes!` in a table built per era (no new dependency).
- [ ] **Step 4:** Run → PASS; four CI commands.
- [ ] **Step 5:** Commit `feat(skeleton): era table and placeholder renderer`.

### Task 3: Skeleton files per era

**Files:**
- Create: `core/skeletons/<era-id>/…` for each era below; `core/skeletons/versions.toml` (fallback); `core/skeletons/wrapper/gradle-wrapper-<gradle>.jar` (copied from the official Gradle distribution; Apache-2.0, note in `docs/decisions/0026-…`).
- Test: `core/tests/skeletons.rs`, goldens in `tests/fixtures/golden/skeletons/<era-id>/`

**Interfaces:**
- Consumes: Task 2 types.
- Produces: era ids used by later tasks. Starting table (verify every value against the loader's official docs/MDK while writing; adjust the boundaries if a toolchain or Java change falls elsewhere, and record the final table in ADR 0026):

| era id | loader | Minecraft | Java | build plugin |
|---|---|---|---|---|
| `forge-1.20.1` | Forge | 1.20.1–1.20.4 | 17 | ForgeGradle |
| `forge-1.20.5` | Forge | 1.20.5–1.21.x | 21 | ForgeGradle |
| `forge-26` | Forge | 26.x | 25 | ForgeGradle |
| `neoforge-1.20` | NeoForge | 1.20.2–1.20.4 | 17 | ModDevGradle or NeoGradle |
| `neoforge-1.21` | NeoForge | 1.20.5–1.21.x | 21 | ModDevGradle |
| `neoforge-26` | NeoForge | 26.x | 25 | ModDevGradle |
| `fabric-1.20` | Fabric | 1.20–1.20.4 | 17 | Loom |
| `fabric-1.20.5` | Fabric | 1.20.5–1.21.x | 21 | Loom |
| `fabric-26` | Fabric | 26.x | 25 | Loom |

Each skeleton contains: `settings.gradle`, `build.gradle`, `gradle.properties`, `gradle/wrapper/gradle-wrapper.properties`, `gradle/wrapper/gradle-wrapper.jar` (Binary), `gradlew`, `gradlew.bat`, main class `src/main/java/{{package_path}}/{{main_class}}.java` with anchor comments `// ummp:registrations` and `// ummp:client`, the loader descriptor (`fabric.mod.json`, `META-INF/mods.toml` or `META-INF/neoforge.mods.toml`), `assets/{{mod_id}}/lang/en_us.json`, `pack.mcmeta` where the era needs it, and `manifest.toml` (files, anchors).

- [ ] **Step 1: Write failing tests** in `core/tests/skeletons.rs`: `every_era_has_a_skeleton_and_manifest`; `every_placeholder_in_every_skeleton_is_known` ★ (render each text file with the full key set; no error, no `{{` left); `anchors_listed_in_manifest_exist_in_files`; `rendered_tree_matches_golden` per era with the synthetic spec and the versions from `versions.toml` (golden = file list + text contents; binary compared by SHA-256).
- [ ] **Step 2:** Run → FAIL.
- [ ] **Step 3:** Write the skeletons and `versions.toml` (loader, Minecraft → loader version, Fabric API version, date of the table). Generate goldens with a `UMMP_BLESS=1` env switch in the test, then review them by hand.
- [ ] **Step 4:** Run → PASS; four CI commands.
- [ ] **Step 5:** Commit `feat(skeleton): modern-era skeletons for Forge, NeoForge and Fabric`.

### Task 4: Online loader version lookup

**Files:**
- Create: `providers/src/loader_versions.rs`
- Modify: `providers/src/lib.rs`

**Interfaces:**
- Produces: `pub struct LoaderVersions { pub loader: String, pub api: Option<String> }`; `pub fn lookup(loader: &str, mc: &str) -> Result<LoaderVersions, String>`; `pub fn lookup_at(base: &Sources, loader: &str, mc: &str) -> Result<LoaderVersions, String>` with `pub struct Sources { pub fabric_meta: String, pub fabric_maven: String, pub forge_promotions: String, pub neoforge_maven: String }` and `Sources::official()`.
- Sources (verify while implementing): Fabric `{fabric_meta}/v2/versions/loader/{mc}` (first entry's `loader.version`, stable preferred); Fabric API `{fabric_maven}/net/fabricmc/fabric-api/fabric-api/maven-metadata.xml`, newest `<version>` ending `+{mc}`; Forge `{forge_promotions}` JSON `promos["{mc}-recommended"]` else `["{mc}-latest"]`; NeoForge `{neoforge_maven}/…/neoforge/maven-metadata.xml`, newest non-beta version matching the Minecraft version (record the 26.x scheme in ADR 0026).

- [ ] **Step 1: Write failing tests** with the fake local server pattern from `releases.rs`: one success test per loader; `missing_mc_is_an_error` (no `+1.20.1` Fabric API / no Forge promo → `Err`); `html_instead_of_json_is_an_error` ★; `neoforge_skips_beta_versions` ★.
- [ ] **Step 2:** Run → FAIL.
- [ ] **Step 3:** Implement with `fetch_limited(url, 2 MiB)`, `serde_json` and a minimal `<version>` extractor (no XML dependency).
- [ ] **Step 4:** Run → PASS; four CI commands.
- [ ] **Step 5:** Commit `feat(providers): official loader version lookup`.

### Task 5: Mod spec validation and project generation

**Files:**
- Create: `core/src/create_mod.rs`
- Modify: `core/src/lib.rs`

**Interfaces:**
- Consumes: Task 1 `BinaryFile`, Task 2 `era_for`/`render`/`skeleton_files`, Task 3 `versions.toml`.
- Produces:
  - `pub struct ModSpec { pub loader: ModLoader, pub minecraft: String, pub mod_id: String, pub name: String, pub package: String }` with `pub fn validate(&self) -> Result<&'static Era, CreateError>`.
  - `pub enum VersionSource { Online, Fallback { table_date: String } }`
  - `pub struct ResolvedVersions { pub loader: String, pub api: Option<String>, pub source: VersionSource }`
  - `pub fn plan_mod(spec: &ModSpec, versions: &ResolvedVersions) -> Result<EditSet, CreateError>` (pure; `edits` for text with `original: ""`, `creates` for binary).
  - `pub fn fallback_versions(loader: ModLoader, mc: &str) -> Option<ResolvedVersions>`
  - `pub enum CreateError { InvalidModId, InvalidPackage, EmptyName, Unsupported{..}, OutputNotEmpty(PathBuf), NoVersions{..}, Skeleton(SkeletonError), Migration(MigrationError) }`
  - Main class name: `{{mod_name}}` in PascalCase without non-alphanumerics, prefixed `Mod` if it starts with a digit.

- [ ] **Step 1: Write failing tests**: `valid_spec_passes`; `mod_id_rules` ★ (`Demo`, `1demo`, `a`, 65 chars, `demo-widget` refused; `demo_widget` ok); `java_keyword_package_refused` ★ (`com.example.class`); `unsupported_versions_refused` (`1.19.4`, `1.11.2`); `plan_contains_every_skeleton_file_and_no_placeholders`; `fallback_reports_table_date`.
- [ ] **Step 2:** Run → FAIL.
- [ ] **Step 3:** Implement. Values map: `mod_id`, `mod_name`, `package`, `package_path` (`.`→`/`), `main_class`, `minecraft_version`, `loader_version`, `api_version`, `gradle_version`, `java_version`, `pack_format` (from the era table).
- [ ] **Step 4:** Run → PASS; four CI commands.
- [ ] **Step 5:** Commit `feat(core): validate a mod spec and plan the new project`.

### Task 6: AppServices entry and `ummp new`

**Files:**
- Modify: `core/src/app/mod.rs`, `cli/src/args.rs`, `cli/src/main.rs`, `docs/CLI.md`
- Test: `cli/tests/new_cli.rs`

**Interfaces:**
- Consumes: Task 4 `lookup`, Task 5 `plan_mod`, `MigrationEngine::apply_edit_set`.
- Produces: `pub struct CreateModRequest { pub spec: ModSpec, pub output: Option<PathBuf>, pub offline: bool }`; `pub struct CreateModView { pub output: PathBuf, pub files: Vec<String>, pub loader_version: String, pub api_version: Option<String>, pub version_source: String, pub java: u32 }`; `AppServices::create_mod(&self, req: CreateModRequest) -> Result<CreateModView, AppError>`; `pub fn default_mod_root() -> PathBuf` next to `default_port_root`.
- CLI: `ummp new --loader <l> --mc <v> --mod-id <id> --name <n> --package <p> [--out <dir>] [--offline]`; `ummp new --list` prints `loader  min–max  java` per era. Exit codes as `docs/CLI.md` (input error = existing input-error code).
- Behaviour: online lookup unless `--offline`; on lookup error fall back and print `offline: used bundled versions from <date>` (stderr, and `version_source` in JSON); output must be missing or empty, else refuse before writing.

- [ ] **Step 1: Write failing tests** (real binary): `new_offline_creates_project` ★ (fabric `1.21.1`, `--offline`, temp out: files exist, `fabric.mod.json` has `demo_widget`, no `{{`); `new_refuses_non_empty_output` (a file in out → non-zero, file untouched, nothing else written); `new_list_prints_eras`; `new_json_reports_version_source`.
- [ ] **Step 2:** Run → FAIL.
- [ ] **Step 3:** Implement; reuse the port command's output-root pattern and JSON output helpers.
- [ ] **Step 4:** Run → PASS; four CI commands.
- [ ] **Step 5:** Commit `feat(cli): ummp new creates a mod from a skeleton`.

### Task 7: Build matrix workflow (manual)

**Files:**
- Create: `.github/workflows/skeleton-build.yml`, `scripts/skeleton-build.sh`
- Test: `cli/tests/skeleton_workflow_contract.rs`

**Interfaces:**
- Consumes: `ummp new --list`, `ummp new`.
- Produces: `workflow_dispatch` job matrix, one job per era id; each installs the era's JDK (`actions/setup-java`, Temurin), builds `ummp`, runs `ummp new` for the era's newest supported Minecraft version (online), then `./gradlew build --no-daemon` and checks a `.jar` exists in `build/libs`.

- [ ] **Step 1: Write failing test** `workflow_covers_every_era` ★: parses the workflow matrix and compares it with the era ids in `core/skeletons/eras.toml`.
- [ ] **Step 2:** Run → FAIL.
- [ ] **Step 3:** Implement the workflow and script.
- [ ] **Step 4:** Run the test → PASS; four CI commands; dispatch the workflow once on the branch and record the run ID. Every era must build; fix skeletons until they do.
- [ ] **Step 5:** Commit `ci: manual build matrix for mod skeletons`.

### Task 8: ADR and documentation

**Files:**
- Create: `docs/decisions/0026-mod-skeletons.md`
- Modify: `docs/decisions/README.md`, `CLAUDE.md` (next ADR 0027), `docs/PROJECT_STATUS.md`, `docs/phase/phase-15-mod-creator.md`, `CHANGELOG.md`, `docs/KNOWN_LIMITATIONS.md`, `docs/USER_GUIDE.md`, `docs/USER_GUIDE.vi.md`

- [ ] **Step 1:** ADR 0026: skeleton format, final era table, version sources and NeoForge scheme, fallback table, binary creates, wrapper jar licence.
- [ ] **Step 2:** Status (15.A with test evidence and the build-matrix run ID), changelog, limitations (eras shipped; online lookup; fallback can be stale; no features yet), user guide section "Create a new mod" in both languages.
- [ ] **Step 3:** `cargo test --all` (docs_book link check) → PASS; commit `docs: Phase 15.A mod skeletons`.
