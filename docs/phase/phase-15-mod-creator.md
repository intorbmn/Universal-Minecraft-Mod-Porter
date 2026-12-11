# Phase 15 — Mod Creator (IN_PROGRESS)

Requested by the user on 2026-11-27. Start only after Phases 13 and 14 are COMPLETED and the
user says so. This file records the request; it is not an approved design. Design it with
brainstorming and an ADR before any code. Step-by-step guide:
[`docs/guides/phase-15-mod-creator.md`](../guides/phase-15-mod-creator.md).

## Progress

### 15.A Mod skeletons and `ummp new` — COMPLETED (pending merge)
Design: `docs/superpowers/specs/2026-12-02-phase15a-mod-skeletons-design.md`; plan:
`docs/superpowers/plans/2026-12-02-phase15a-mod-skeletons.md`; ADR 0026; PR #47.

Acceptance and evidence:
- 9 eras (Forge, NeoForge, Fabric × 1.20 / 1.20.5 / 26.1) create a mod that builds with Gradle
  and produces a jar: `Skeleton build` run 46855090008 (all 9 era jobs and 5 offline fallback jobs green). The first run
  (46784247251) failed forge-26 and fabric-26 on wrong pins; fixed from the Forge 26.1 MDK
  and Fabric's 26.1 example branch.
- Golden skeleton dumps, placeholder and era tests: `core/tests/skeletons.rs`.
- Spec validation, refusal of non-empty output, offline fallback: `core/tests/create_mod.rs`,
  `cli/tests/new_cli.rs` (exit 5 and nothing written on bad input).
- Online lookup parsing per source: `providers/src/loader_versions.rs` tests.
- Binary creates go through `MigrationEngine` and roll back: `core/src/migration.rs` tests.
- Matrix covers every era: `cli/tests/skeleton_workflow_contract.rs`.
- Mutation checks: stderr fallback text, a removed matrix entry and the binary-create path each
  turned their test red.

### 15.B Feature templates and `ummp feature` — COMPLETED (pending merge)
Design: `docs/superpowers/specs/2026-12-02-phase15b-feature-templates-design.md`; plan:
`docs/superpowers/plans/2026-12-02-phase15b-feature-templates.md`; ADR 0027; PR #48.

Acceptance and evidence:
- Every feature era builds a jar with one block, two items (properties incl. durability,
  rarity, fire resistance), a shaped and a shapeless recipe, a creative tab and two commands:
  `Skeleton build` run 46875973395 (11 feature builds incl. commands at permission 0–4, Forge 1.20.1/1.21.1/1.21.4/26.1,
  NeoForge 1.20.4/1.21.1/26.1.2, Fabric 1.20.1/1.21.1/1.21.4/26.1), plus all 15.A jobs.
- Golden output per feature era with hostile text: `core/tests/feature_render.rs`.
- Manifest validation, bounds per version, references, escaping: `core/tests/feature_manifest.rs`.
- Add then remove is byte-identical; hand edits refused (rewrite and delete) until `--force`;
  dependants; invalid manifest writes nothing; user files untouched: `core/tests/feature_apply.rs`.
- CLI exit codes and JSON: `cli/tests/feature_cli.rs`; new mods are feature-ready:
  `core/tests/create_mod.rs`, `core/tests/skeletons.rs`.
- Mutation checks: stack-size bound, 1.21 recipe folder, hash comparison, list parsing — each
  turned its tests red.

### 15.H Create mods from Claude Code and Codex — COMPLETED (automated; manual client check pending)
Design: `docs/superpowers/specs/2026-12-02-phase15h-mcp-mod-creator-design.md`; plan:
`docs/superpowers/plans/2026-12-02-phase15h-mcp-mod-creator.md`; ADR 0028.

Acceptance and evidence:
- MCP stdio test `cli/tests/mcp_mod_creator.rs`: the five tools are listed; templates and a
  guide are returned; create and feature previews write nothing; approved calls write;
  output or project outside `allowed_roots` (including `..`) is refused; invalid props fail.
- Guides: `core/tests/feature_guide.rs` checks every feature era's guide contains the Java
  version, the rendered example `Content` class verbatim and the right data folder.
- Previews: `core/tests/feature_apply.rs` (`dry_run_writes_nothing_and_lists_files`,
  `create_preview_writes_nothing`, `templates_view_lists_eras_and_properties`,
  `props_from_json_types_and_errors`).
- Mutation checks: create gate (`dry_run` forced off) → stdio test red; feature dry run
  ignored → test red; guide without the example class → guide test red.
- Pending (user): create and build a small mod from Claude Code and from Codex
  (`docs/agents/`).

### 15.C JDK manager — COMPLETED
Design: `docs/superpowers/specs/2026-12-03-phase15c-jdk-manager-design.md`; plan:
`docs/superpowers/plans/2026-12-03-phase15c-jdk-manager.md`; ADR 0029.

Acceptance and evidence:
- Detection on fake folders from `JAVA_HOME`, `PATH` and standard roots, once each; a JRE, an
  empty folder, a file and a bad version are refused: `core/tests/jdk.rs`.
- Add, remove and hide change only `jdks.json`, never files; corrupt list → clear error;
  exact-major choice with the Temurin link when missing; Java table matches `required_java`.
- CLI: `cli/tests/jdk_cli.rs` (exit 5 for a non-JDK and a missing Java, JSON list).
- UI: `ui/tests/jdk_settings.test.ts` (list, missing link, add, refused folder, remove);
  installer hook contract: `ui/tests/installer_jdk_hook.test.ts`.
- Mutation check: JRE rule removed → two JDK tests red.

### 15.D Build in the app — COMPLETED
Acceptance and evidence:
- The build runs with the JDK the manager chose (`JAVA_HOME`) and lists the mod jars, not
  `-sources`/`-javadoc`: `core/tests/build_local.rs::chosen_java_home_is_used_and_jars_are_listed`
  (fake Gradle). Mutation: `java_home` ignored → red.
- JDK choice from `ummp-mod.toml`, explicit Java wins, missing JDK → message with the Temurin
  link and Settings > Java: `core/tests/jdk.rs::build_jdk_comes_from_the_mod_manifest`.
- CLI result shape includes `jars`: `cli/tests/phase12_cli.rs` golden.
- UI: first-build network note, "Open Java settings" on a missing JDK, jars in the report:
  `ui/tests/build_jdk_and_jars.test.ts`.
- Cancel: unchanged Phase 8 job cancellation (`core/tests/app.rs`).

### 15.E Mod Creator screen and editor — COMPLETED
ADR 0030.

Acceptance and evidence:
- Editor services: file tree with generated files marked (build output skipped), text-only
  open, save through `MigrationEngine` with a checkpoint, refused when the file changed since
  it was opened, refused for generated files (pointer to features), `ummp-mod.toml` editable,
  new files, `../` escapes refused: `core/tests/mod_editor.rs`. Mutation: hash check
  disabled → `save_writes_through_the_engine_and_refuses_conflicts` red.
- Tauri commands: create (preview, then create), add a feature, list/open/save files,
  conflict as an `input` error: `ui/src-tauri/src/commands.rs::creator_flow_creates_a_mod_adds_a_feature_and_edits_a_file`
  (real `AppServices`, offline versions).
- Screen: preview before Create, typed feature properties, save with the opened hash,
  conflict shown, switching away from unsaved text refused, generated files read-only:
  `ui/tests/creator.test.ts`. Mutation: unsaved-switch guard removed → red.
- Flow (mocked backend): new mod → add block → edit and save → Build screen:
  `ui/e2e/creator.spec.ts`.
- MCP feature tool still green after the shared `FeatureChange::from_json`:
  `cli/tests/mcp_mod_creator.rs`.

### 15.F Features written by AI — COMPLETED
Design: `docs/superpowers/specs/2026-12-06-phase15f-ai-features-design.md`; ADR 0031.

Acceptance and evidence:
- Approved feature creates a new class and edits the hand-written main class; escape,
  generated file (edit and create), build file, other folder and binary file are refused;
  the model sees the guide and hand-written code, generated files by name only:
  `core/tests/ai_feature.rs`. Mutation: new-file location check off → red.
- Nothing written without approval (`DenyAll`): same file.
- Job through `AppServices`: waits for the person's decision, writes after approval, refuses
  a folder UMMP did not make: `core/tests/app.rs::ai_feature_job_waits_for_approval_and_refuses_folders_ummp_did_not_make`.
  Mutation: auto-approve gate → red.
- Desktop: no saved key → refused before a job starts (`ui/src-tauri` test); Creator AI
  section starts the job for the open mod and returns to it (`ui/tests/creator.test.ts`).

Self-test (2026-12-11): a realistic AI reply (speed pad block on Fabric 1.21.1) applied
through the real pipeline and compiled with Gradle in the `Skeleton build` job
`AI feature (Fabric MC 1.21.1)`.

### 15.G Version coverage — COMPLETED
ADR 0032. Covered now: Fabric 1.16-1.19.4 (eras fabric-1.16/1.17/1.18; feature eras 1.16,
1.19, 1.19.3, 1.19.4) and Forge 1.16-1.19.4 (eras forge-1.16/1.17/1.18; feature eras 1.16,
1.17, 1.18, 1.19, 1.19.3, 1.19.4). Evidence: all 46 skeleton and all-features builds green in
the `Skeleton build` workflow on PR #54 (skeletons 1.16.5, 1.17.1, 1.18.2 per loader; features
on 1.16.5, 1.17.1, 1.18.2, 1.19.2, 1.19.3, 1.19.4), plus unit tests for era ranges, the build
JDK of old eras (`core/tests/jdk.rs`) and the Fabric API minor-line lookup.

Part 4 (PR #55): Forge and Fabric 1.14.4-1.15.2 (eras forge-1.14, fabric-1.14); property
chains per era with refusal of missing properties (`core/tests/feature_render.rs::properties_missing_on_old_versions_are_refused_by_name`);
skeletons built on 1.14.4 and all features on 1.15.2 in `Skeleton build`.

Part 5 (PR #56): Forge 1.12.2 with RetroFuturaGradle (era forge-1.12, `max_mc`), the 1.12
resource layout in the renderer (`core/tests/feature_render.rs::minecraft_1_12_uses_the_old_resource_layout`);
skeleton and all-features builds green in `Skeleton build`.

Not covered (ADR 0032): Minecraft 1.13.x and 1.14-1.14.3; 1.11 and older out of scope.

## What the user asked for
- **Create a simple mod by picking features.** The user chooses features from a list; UMMP
  generates the project and packs it into a `.jar`.
- **Feature templates.** Each feature (examples to confirm: block, item, recipe, command)
  inserts its code into the project automatically.
- **AI option.** Instead of a template, a feature can be written by AI through the existing
  providers (`providers/`). AI output stays `FileEdit`s applied by `MigrationEngine` after a
  checkpoint (ADR 0005/0006).
- **Edit files directly.** A place in the app to write code file by file.
- **Build in the app.** Build the generated or edited source to a `.jar` (reuse the Phase 8
  build engine and malware scan).
- **Choose versions.** Pick the Minecraft version(s) and loader the mod targets; the goal is
  every version that can be modded.
- **Desktop app first.** The tool is delivered as the desktop app.
- **Bundled toolchain.** Software needed to build (JDK, and anything else) is installed with
  the app, so users do not set it up by hand.

## Decided by the user (2026-11-27)
- **Loaders:** Forge, NeoForge and Fabric.
- **JDK at install:** the installer shows a step asking whether to install a JDK; the user
  may skip it.
- **JDK manager in Settings:** after install, Settings lists installed JDK versions and lets
  the user add more or remove some, like NI Package Manager for LabVIEW.
- **No Free/Pro split for now.** All Mod Creator features are in the open-source app.

## Added by the user (2026-12-02): create mods from Claude Code and Codex
- A user asks Claude Code or Codex to make a new mod, and the agent creates it through
  UMMP (MCP tools), not by writing a project from scratch.
- UMMP provides **mod skeletons** for each Minecraft version and loader (the same template
  base as the app). The agent fills in the mod following the skeleton.
- UMMP provides **knowledge guides** the agent reads: per loader/version APIs, registration
  patterns, resources, build setup, and common mistakes.
- Detailed guides for Claude Code and Codex on how to do this (setup, prompts, steps).

## Added by the user (2026-12-02): AI textures and models
- AI helps make textures and models so generated mods look alive, in the app and when
  Claude Code or Codex builds a mod.

## Answered by the user (2026-12-02) — these replace the defaults in the guide
- **First features:** block, item, recipe, creative tab, command. Item properties are
  editable (for example stack size, durability, rarity; exact list per loader/version).
- **Versions:** every loader on every version it supports from Minecraft 1.12.x to the newest.
  First 1.20.x → newest, then back to 1.12.x. 1.11.x and older are out of scope
  (user, 2026-12-02; replaces the earlier 1.7 lower bound).
- **JDK:** UMMP does not download JDKs. It shows the official download link, or the name and
  version to install, and the user installs it. The installer step and the Settings JDK
  manager therefore guide the user, detect installed JDKs, let the user add a JDK path, and
  remove a JDK from UMMP's list (they do not install or uninstall JDKs themselves).
- **Editor:** a tab with a code editor that is easy to read and edit.
- **Textures:** the user uploads their own images or picks a game texture as a starting
  point, and may make textures with other tools or websites. Game textures are Mojang's and
  are **not shipped** with UMMP: they are read at runtime from the user's own installed
  Minecraft. Mod skeletons and fixtures use synthetic placeholder images.
- AI-drawn textures (15.I grid-to-PNG) are not chosen; 15.I keeps model JSON help,
  validation, preview, user uploads and game-texture picking.

## Points to settle in the design
- "Every moddable version" is very large (each loader × version needs its own templates and
  APIs). Decide the first set and how templates are generated, tested and kept current.
- JDK manager details: which JDK versions (Minecraft versions need different Java versions),
  installer size, license of the bundled JDK (for example an OpenJDK build such as
  Temurin), and update path. Gradle still downloads Minecraft and loader libraries on the
  first build, so a network connection is needed at least once.
- Editor: plain text editor vs a code editor component; syntax checks.
- Templates must use synthetic sample names in repo fixtures (CLAUDE.md) and must not
  contain Mojang code.
- Mods users create are their own; UMMP does not publish them.
