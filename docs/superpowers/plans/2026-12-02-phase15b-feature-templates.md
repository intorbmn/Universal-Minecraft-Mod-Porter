# Phase 15.B Feature Templates Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `ummp feature add|set|remove|list` adds block, item, recipe, creative tab and command features to a mod made by `ummp new`, regenerating UMMP-owned files from `ummp-mod.toml`.

**Architecture:** Data templates in `core/features/` (eras, content class with slots, per-feature snippets and resource files, property table) embedded by `core/build.rs`. `core/src/feature/` validates the manifest and renders the full set of generated files; `AppServices` diffs that set against disk (hash check) and applies creates/edits/deletes through `MigrationEngine` after a checkpoint.

**Tech Stack:** Rust (ummp-core, ummp CLI), `toml`/`serde`, `sha2` (already used), GitHub Actions + Gradle for the build matrix.

**Spec:** `docs/superpowers/specs/2026-12-02-phase15b-feature-templates-design.md`

## Global Constraints
- Loaders Forge, NeoForge, Fabric; Minecraft 1.20 → newest (same as 15.A).
- IDs `[a-z][a-z0-9_]{0,63}`; command names `[a-z][a-z0-9_]*`; references `namespace:path`.
- Property bounds exactly as spec §5 (stack 1–64 before 1.20.5, 1–99 from 1.20.5; hardness 0–50; resistance 0–3600000; light 0–15; permission 0–4; reply ≤ 256 chars; recipe count 1–64; pattern ≤ 3×3; shapeless 1–9 ingredients).
- All writes via `MigrationEngine` after a checkpoint; `resolve_within` for every path; no new crate dependency.
- Invalid input → exit 5, nothing written. Hand-edited generated file (rewrite or delete) → refuse unless `--force`.
- Synthetic names in fixtures (`demo_widget`, `com.example.demowidget`); no Mojang assets.
- Four CI commands pass before every commit (`RUSTUP_TOOLCHAIN=stable`).

## Review Focus
1. Text values with quotes, backslashes, newlines or `{{` (names, titles, replies): must stay text in Java and JSON. → Task 2 escaping tests.
2. Removing an item that an explicit tab list or a recipe references: refused, nothing written. → Task 5 test.
3. Hand edit to a file that only gets deleted (remove): refused without `--force`. → Task 5 test.
4. Hand-edited `ummp-mod.toml` with an out-of-range value or an unknown key: exit 5 naming the entry. → Task 2 + Task 6 tests.
5. Add then remove returns the generated tree byte for byte to the no-feature state. → Task 5 test.

---

### Task 1: PNG placeholder encoder
**Files:** Create `core/src/feature/mod.rs` (`pub mod png;`) and `core/src/feature/png.rs`; register `pub mod feature;` in `core/src/lib.rs`.
**Produces:** `pub fn solid_png(rgb: [u8; 3]) -> Vec<u8>` — 16×16 RGB, stored deflate, valid CRCs and Adler-32.
- [ ] Test `solid_png_is_valid`: signature, IHDR (16, 16, depth 8, color type 2), every chunk CRC matches, zlib Adler-32 of the scanlines matches; a flipped byte fails the CRC check.
- [ ] RED → implement → GREEN; commit `feat(feature): placeholder PNG encoder`.

### Task 2: Manifest, properties and validation
**Files:** `core/src/feature/mod.rs`, `core/features/properties.toml`, test `core/tests/feature_manifest.rs`.
**Produces:**
- `pub struct ModManifest { pub loader: ModLoader, pub minecraft: String, pub mod_id: String, pub name: String, pub package: String, pub main_class: String, pub features: Vec<Feature>, pub generated: BTreeMap<String, String> /* path → sha256 hex */ }`, `ModManifest::load(dir)` (missing file → `FeatureError::NotAFeatureMod`), `to_toml()`. File name constant `MANIFEST = "ummp-mod.toml"`.
- `pub enum FeatureKind { Block, Item, Recipe, CreativeTab, Command }` (serde snake_case).
- `pub struct Feature { pub kind: FeatureKind, pub id: String, pub props: BTreeMap<String, toml::Value> }`.
- `pub fn validate(&ModManifest) -> Result<(), FeatureError>`: kind, id shape, unknown property refused, types and bounds from `properties.toml` (per-version stack bound), durability > 0 ⇒ stack 1, recipe pattern/keys consistency, references resolve to a mod feature or a well-formed `minecraft:` id, duplicate ids per kind refused. Errors name the feature and property.
- `pub fn with_defaults(&Feature) -> Feature`.
- `pub fn java_string(&str) -> String`, `pub fn json_string(&str) -> String` (quoted; escape `"`, `\`, control chars; Java non-ASCII as `\uXXXX`).
- `pub fn dependants(&ModManifest, FeatureKind, &str) -> Vec<String>`.
- [ ] Tests: `rejects_out_of_range_per_era`, `stack_size_99_only_from_1_20_5`, `durability_forces_stack_one`, `unknown_property_named_in_error`, `dangling_reference_refused`, `duplicate_id_refused`, `escaping_keeps_text_as_text` (`a"b\c`, newline, `{{x}}`, `é`), `explicit_tab_list_is_a_dependant_live_list_is_not`, `missing_manifest_is_not_a_feature_mod`.
- [ ] RED → implement → GREEN; mutation-check one bound; commit `feat(feature): manifest model and validation`.

### Task 3: Templates, eras and rendering
**Files:** `core/features/eras.toml`, `core/features/<era>/content.java`, `core/features/<era>/<kind>/snippets.toml` + resource files, `core/build.rs` (embed `core/features/**` into `OUT_DIR/feature_files.rs`), `core/src/feature/render.rs`, test `core/tests/feature_render.rs`, goldens `tests/fixtures/golden/features/<era>.txt`.
**Produces:** `pub fn feature_era(ModLoader, &str) -> Result<&'static FeatureEra, FeatureError>`; `pub fn render(&ModManifest) -> Result<BTreeMap<PathBuf, Vec<u8>>, FeatureError>` (every UMMP-owned file). Slots `imports`, `fields`, `register`, `commands`; snippets in manifest order; imports de-duplicated and sorted.
- Starting feature eras (CI decides, Task 7 may split): forge-1.20, forge-1.20.5, forge-26; neoforge-1.20, neoforge-1.20.5, neoforge-26; fabric-1.20, fabric-1.20.5, fabric-1.21.2, fabric-26.
- Data layout chosen from `mc` inside an era: recipes `recipes/` before 1.21, `recipe/` from 1.21; recipe result key `item` before 1.20.5, `id` from 1.20.5; item definitions `assets/<id>/items/` from 1.21.4; loot tables `loot_tables/blocks` before 1.21, `loot_table/blocks` from 1.21.
- [ ] Tests: `golden_all_features_per_era` (UMMP_BLESS=1; synthetic manifest with one of each feature and hostile text), `empty_manifest_renders_only_content_and_lang`, `no_placeholder_left`, `imports_deduplicated`, `layout_switches_by_minecraft_version`.
- [ ] RED → implement → GREEN; commit `feat(feature): data templates and rendering`.

### Task 4: `ummp new` writes a feature-ready mod
**Files:** skeleton main classes (replace `// ummp:registrations` with the era's `{{main_class}}Content.register(...)` call and needed imports or constructor parameters), `core/skeletons/*/manifest.toml` (anchor removed), `core/src/create_mod.rs` (`plan_mod` also writes `ummp-mod.toml` and `render()` output for an empty manifest, with hashes), goldens re-blessed.
- [ ] Tests: `new_mod_has_manifest_and_content_class`; CLI `new_offline_creates_project` asserts `ummp-mod.toml`.
- [ ] RED → implement → GREEN; commit `feat(create-mod): new mods are feature-ready`.

### Task 5: Apply changes safely
**Files:** `core/src/feature/mod.rs` (`plan_regeneration`), `core/src/app/mod.rs` (`FeatureChange`, `feature_list`, `feature_apply`), test `core/tests/feature_apply.rs`.
**Produces:** `pub fn plan_regeneration(root: &Path, old: &ModManifest, new: ModManifest, force: bool) -> Result<EditSet, FeatureError>`: render new; same bytes → skip; changed → edit/create; owned before but not now → delete; a path to rewrite or delete whose disk hash ≠ recorded hash → `HandEdited(paths)` unless force; missing on disk → recreate; manifest rewritten with new hashes. `AppServices` loads and validates, builds the new manifest (add / set without id change / remove with dependants check), plans, applies after checkpoint, removes the snapshot dir like `create_mod`.
- [ ] Tests: `add_then_remove_is_byte_identical`, `hand_edit_refused_then_forced`, `hand_edit_on_deleted_file_refused`, `missing_generated_file_recreated`, `remove_with_dependants_refused_nothing_written`, `set_cannot_change_id`, `invalid_manifest_writes_nothing`, `user_file_never_touched`.
- [ ] RED → implement → GREEN; mutation-check the hash comparison; commit `feat(app): add, set and remove features`.

### Task 6: CLI
**Files:** `cli/src/args.rs` (`Feature { cmd: FeatureCmd }`: `List`, `Add`, `Set`, `Remove`; `--project` default `.`; repeatable `--set key=value`; `--force`), `cli/src/main.rs`, `docs/CLI.md`, test `cli/tests/feature_cli.rs`.
- `--set` values: integer, then bool, then string; list properties (`items`, `ingredients`, `pattern`) comma-separated; `keys` as `X=minecraft:stick;Y=demo_widget:ruby`.
- [ ] Tests: `add_list_remove_roundtrip`, `bad_value_exits_5_and_writes_nothing`, `hand_edit_exits_with_files_named`, `json_list_output`.
- [ ] RED → implement → GREEN; commit `feat(cli): ummp feature`.

### Task 7: Build matrix with all features
**Files:** `.github/workflows/skeleton-build.yml` (job `features`, one row per feature era), `scripts/skeleton-build.sh` (`features` mode: add a block, an item with properties, a shaped and a shapeless recipe, a creative tab, a command), `cli/tests/skeleton_workflow_contract.rs` (`every_feature_era_is_built`).
- [ ] RED → implement → GREEN; push; fix templates until every row builds a jar; record run ID; commit `ci: build every feature era`.

### Task 8: ADR and docs
**Files:** `docs/decisions/0027-feature-templates.md`, decisions README, `docs/SUMMARY.md`, `CLAUDE.md` (next ADR 0028), `docs/PROJECT_STATUS.md`, `docs/phase/phase-15-mod-creator.md`, `CHANGELOG.md`, `docs/KNOWN_LIMITATIONS.md`, `docs/USER_GUIDE.md`, `docs/USER_GUIDE.vi.md`.
- [ ] ADR (owned files, manifest, hash rule, feature eras as built, layout switches); status with run ID; limitations (placeholder textures, five features, no renames, no adoption of pre-15.B mods, 1.20+).
- [ ] `cargo test --all` → PASS; commit `docs: Phase 15.B feature templates`.
