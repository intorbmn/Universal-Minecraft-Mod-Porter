# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed (loader and version conversion, ADR 0033)
- Converting to a loader/version without a build template now uses the `ummp new` skeleton of that version, so Fabric/NeoForge -> Forge get a Forge build instead of a "convert by hand" note.
- `ummp port` looks the loader and Fabric API versions up online like `ummp new` (`--offline` to skip), then falls back to the knowledge base and the bundled table; `fabric_version` is set when known.

### Fixed (tests on real mods: AppleSkin, Clumps)
- `analyze`/`port` find mods whose resources are in folders declared in `build.gradle` (`sourceSets.main.resources.srcDirs += 'resources'`), not only `src/main/resources`.
- The Minecraft version of a source project comes from `gradle.properties` (`minecraft_version`) when present; descriptors without a Minecraft dependency no longer report 1.20.1.
- `ummp analyze` prints technology findings and the Java version as text instead of debug output.
- A multi-loader repository root names its mod subfolders (`fabric`, `forge`) instead of "no mod found"; porting one subfolder warns that the output cannot build alone.
- Loader conversion with a build template keeps the old build's source-folder lines.
- `ummp new --help` and `docs/CLI.md` list the 15.G version ranges.
- Ports from before Minecraft 1.13 to 1.13 or newer are refused with an explanation (AppleSkin 1.12 -> 1.20.1 had "succeeded" changing one line).
- Forge <-> NeoForge conversion renames 11 more classes that only moved package (`api.distmarker`, `fml.loading`, lifecycle events, `ModConfig`, `ForgeConfigSpec` <-> `ModConfigSpec`); AppleSkin's leftover findings fell from 38 to 22.

### Added
- Phase 15.G: create mods for Forge 1.12.2 and 1.14.4+ and Fabric 1.14.4+ (properties a version lacks are refused by name); they build with JDK 17 and compile for that version's Java (ADR 0032).
- Phase 15.F: "Write a feature with AI" in the Create mod screen — describe a feature, AI writes code for the mod's loader and version, and each file is written only after you approve its diff; build and generated files are never changed (ADR 0031).
- Phase 15.E: "Create mod" screen in the desktop app — preview and create a new mod, add or remove features with a form for their properties, edit the mod's files in a text editor (saved after a checkpoint, refused if the file changed on disk; generated files are read-only), and go to Build (ADR 0030).

### Added
- Phase 15.D: local builds use the JDK from the JDK manager (from `ummp-mod.toml` for UMMP mods) and stop before starting with the install link when it is missing; build results list the produced jars; the Build screen says the first build needs the internet and links Java settings.

### Added
- Phase 15.C: JDK manager — UMMP finds installed JDKs (`JAVA_HOME`, `PATH`, standard folders), lets you add or hide one, shows which Minecraft versions each Java serves and links Eclipse Temurin for missing ones. `ummp jdk list|add|remove|which`, a Java section in Settings, and an installer message on Windows (ADR 0029). UMMP never downloads or deletes a JDK.

### Added
- Phase 15.H: MCP tools `ummp_mod_templates`, `ummp_mod_guide`, `ummp_create_mod`, `ummp_features` and `ummp_feature` let Claude Code and Codex create and extend mods through UMMP (preview unless `approve=true`). Version-exact knowledge guides are generated from the CI-built templates (ADR 0028). Client guides: `docs/agents/claude-code.md`, `docs/agents/codex.md`.
- Approved MCP writes must carry the preview's `plan_token` and are refused if the plan changed. `ummp feature set --unset KEY` (MCP: `null`) resets a property to its default.

### Fixed
- `ummp-mod.toml` `generated` keys with Windows backslashes are normalised on load; wrong-typed colour and choice values name the type; create previews no longer show placeholder versions.

### Added
- Phase 15.B: `ummp feature add|set|remove|list` adds blocks, items (stack size, durability, rarity, fire resistance), recipes (shaped, shapeless), creative tabs and commands to a mod made by `ummp new` (ADR 0027). The feature list lives in `ummp-mod.toml`; UMMP rebuilds the files it generated and refuses to overwrite or delete hand-edited ones without `--force`.
- `Skeleton build` workflow builds every feature era with all five features.

### Changed
- `ummp new` writes `ummp-mod.toml` and an empty `<Main>Content` class; the main class calls it. NeoForge mods start at Minecraft 1.20.4 (was 1.20.2).

### Added
- Phase 15.A: `ummp new` creates an empty, buildable Forge, NeoForge or Fabric mod for Minecraft 1.20 and newer from bundled skeletons (ADR 0026). Loader versions come from the official sources, with a dated bundled fallback (`--offline`). `--list` shows the eras; `--json` reports the version source.
- `EditSet` can create binary files (used for the Gradle wrapper jar).
- `Skeleton build` workflow builds one mod per era, and every bundled fallback entry offline.

### Changed
- `ummp new`: online version lookup times out after 10 s; no `<out>.ummp-snapshots` folder is left beside a new mod; the fallback message says "offline" only when `--offline` was given.

### Removed
- Superseded Phase 9–14 rough drafts (`docs/drafts/`), the Phase 11.B handoff note, and a plan ledger that was tracked by mistake (`.superpowers/` is now git-ignored). All remain in git history.

### Documentation
- README: status after Phase 14, rc.2 link, documentation site, desktop and MCP install notes.

### Documentation
- Phase 14 marked COMPLETED: documentation site published on GitHub Pages; `CONTRIBUTING.md` verified from a fresh clone; community KB repository deferred.

### Added
- Phase 14.G: nightly `community-regression.yml` and `scripts/community-regression.sh` run port cases (`name | input | args | ok/refuse`), write a job summary and optionally keep a tracking issue (`UMMP_REGRESSION_ISSUE`); not a required PR check.
- Phase 14.H: documentation site. `docs/SUMMARY.md` and `book/book.toml` (mdBook), `docs.yml` builds it on pull requests and publishes to GitHub Pages from master; `core/tests/docs_book.rs` checks pages and links.
- Phase 14.E: `ummp plugins search|install` with a `plugins.toml` index (`schema = 1`): API check before download, SHA-256 pinned per release asset, archive limits, confirmation (`--yes` skips only the question), nothing executed during install. See `docs/PLUGIN_INDEX.md`, ADR 0024.
- Phase 14.F: `ummp report-issue` builds a redacted report (version, OS, command, optional report file, last 80 log lines), shows it in full and sends only after a yes (browser or `gh`); `--dry-run` prints only. ADR 0025.

### Documentation
- Phase 13 marked COMPLETED: MCP connect and demo-port smoke with the released `v1.0.0-rc.2` binary passed on Windows; install docs checked against the rc.2 assets.
- Troubleshooting: what `Unsupported class file major version` means.

### Documentation
- Phase 13: recorded the `v1.0.0-rc.2` Windows check (`update --check` reports no newer release).

## [1.0.0-rc.2] - 2026-12-01

### Fixed
- `ummp update --check` failed with HTTP 404 when only release candidates were published (`/releases/latest` ignores prereleases). It now reads the release list, skips drafts, offers prereleases only to release-candidate builds, and reports "no update" instead of an error.

### Added
- Phase 14.A: rewritten `CONTRIBUTING.md`, PR template, issue forms (bug, port request, rule contribution) and `CODE_OF_CONDUCT.md`.
- Phase 14.C: `ummp kb validate|import` for community rule files (TOML, `schema = 1`): duplicate/conflict checks, every rule needs a case that is run, import asks first (ADR 0023, `docs/COMMUNITY_RULES.md`).
- Phase 14.D: port recipes: `ummp recipe list|validate` and `ummp port --recipe <name|file>`; a recipe's rules apply to an in-memory copy of the knowledge base.
- Phase 14.B: `ummp-plugin-sdk` crate, `templates/plugin` (built and checked end to end in CI), golden protocol files shared by SDK and core (ADR 0022), rewritten `docs/PLUGIN_SDK.md`. `docs/ADAPTER_SDK.md` is now a pointer into it.

### Fixed
- `ummp recover` now marks the interrupted job `Failed` (it stayed `Running` until another command ran).
- GitHub Action installs from the committed `Cargo.lock` instead of regenerating it, so `--locked` pins dependencies again.
- Benchmarks: the port workload creates its workspace before copying, and the remap workload uses a valid synthetic class (the old one was an 11-byte stub the remapper rejects).
- `docs/CLI.md`: fixed a heading broken by a literal `\n`; documented `recover` and `plugins`.

### Fixed
- Release builds: added the `[profile.dist]` cargo-dist builds with and the generated WiX source `cli/wix/main.wxs`; `msi` is no longer `allow-dirty`, so `dist plan` in PR CI now fails when the installer source is missing or stale. Found by the first real `dist build` (PR CI only ran `dist plan`).

### Added
- Phase 13.H: English and Vietnamese user guides covering installation, porting, packs, reports, build backends, AI, recovery and troubleshooting.

### Added
- Phase 13.G: read-only `ummp update --check` and opt-in once-daily background release checks; no auto-download or telemetry.

### Added
- Phase 13.F: cargo-dist 0.34.0 release configuration for Windows x64 (ZIP/MSI), Linux x64 and macOS ARM64 CLI archives/installers; 1.0.0-rc.1 crate versioning and release workflow.

## [1.0.0-rc.1] - 2026-11-22

### Added
- First production-readiness release candidate: cross-platform CLI distribution configuration, Windows MSI/ZIP and shell/PowerShell installers, and durable crash recovery.
- Nightly fuzz harnesses for nine untrusted-input surfaces; stable CI remains independent of scheduled fuzz campaigns.

### Changed
- CLI and workspace crates move to the 1.0.0-rc.1 release candidate version.

### Added
- Phase 13.E: durable checkpoint manifests are atomically persisted before migration writes; `ummp recover <project> --session <UUID>` restores an interrupted session to its pre-transform snapshot. Recovery is rollback-only until deterministic edit-plan replay is persisted.
- Phase 13.D: nine nightly cargo-fuzz targets for class files, descriptors/YAML, Modrinth indexes, ZIP imports, Gradle logs, crash reports, plugin JSONL, REST request DTOs and MCP tool arguments. Fixture-seeded fuzz campaigns run separately from stable CI; see [docs/FUZZING.md](docs/FUZZING.md).

### Fixed
- MCP server now reports its name as `ummp` (was the library default `rmcp`) in `initialize`.

### Changed
- Desktop AI assist tab: the AI provider (Anthropic / OpenAI-compatible) can be switched on the tab itself; the choice is saved to settings before the key form changes, and a failed save keeps the previous provider.

- Phase 12.E: initial out-of-process plugin runtime, API 1 manifest and JSON Lines handshake, plugin discovery, CLI validation commands, scrubbed environment, timeout, stdout cap and returned-path validation.
- Phase 12.D: root composite GitHub Action for analyze, scan, port and build, configurable risk gating, schema-1 JSON reports, GitHub Step Summary, report artifacts, and contract tests.
- Phase 12.B: local Axum REST API, `ummp serve`, localhost binding, bearer-token authentication, allowed-root path validation, job SSE, OpenAPI contract and request-size limits. See ADR 0016 and `docs/API.md`.
- Phase 12.C: official `rmcp` stdio MCP server, eight AppServices tools, `ummp://report/{job}` resource, canonical path and write-approval gates, protocol-only stdout, and a real-process JSON-RPC integration test. See ADR 0017 and `docs/MCP.md`.
- Phase 12.0: shared interim file-backed AI credentials for desktop and CLI, environment-first provider resolution, one-time migration of legacy AI keys from the OS keyring, masked credential management in the AI screen/Settings, and `ummp ai-key set|status|delete`.
- Phase 12.A: stable CLI exit codes, shell completions, strict `ummp.toml` configuration precedence, global schema-1 JSON envelopes, AppServices routing for migration/port/build/pack/rollback, and structured results for pack and AI commands. See ADR 0015, `docs/CLI.md`, and `docs/phase/phase-12-api.md`.

### Added
- Phase 11.B–11.E: desktop workflow screens for Target, Plan/Diff, Run, Report, Build, AI approval, modpack migration and Settings; OS keyring-backed credentials, output-folder opening, bilingual labels, bounded logs and paginated pack reports. See ADR 0014 and `docs/phase/phase-11-ui.md`. Automated CI is green; Windows runtime validation remains pending.

### Added
- Phase 11.C: desktop Target, Plan/Diff, Run, and Report screens; typed Tauri command adapters;
  blocking-pool dispatch; job event progress/cancel; reviewed in-place apply and rollback;
  source JAR metadata-only analysis; open-output-folder action; unified diff line numbers and
  collapsible unchanged runs.
- Phase 11.D: Settings screen for output/KB/sandbox/provider/language; keyring-rs OS credential
  storage with set/has/delete only; GitHub token injection through GH_TOKEN for remote build
  child processes; Build screen with core risk preview and explicit local High/Medium gates.
- Phase 11.E: AI assist screen with per-file diff approval/rejection and A/R keyboard shortcuts;
  Modrinth-backed modpack workflow and paginated 50-row report; shared 300-mod golden JSON
  fixture used by Rust and TypeScript tests.
- Phase 11.F: manually dispatched Windows MSI/NSIS packaging workflow; Linux CI installs
  Secret Service build headers; npm production audit is warning-only.
- Standalone JAR analysis now returns descriptor metadata for scan-only workflows; source
  ZIPs are selectable for porting.
- ADR 0014 records the desktop application boundary, OS keyring, and workflow decisions.

### Changed
- Phase 11.A: the CLI now shares one set of helpers with the desktop app
  (`ummp_core::app::helpers` and `::snapshots`: knowledge-base opening, snapshot store,
  mod identity, risk decision, `NoIndex`). The CLI's own copies are gone; behaviour, flags
  and exit codes are unchanged (checked with a real `migrate --apply` + `rollback` round trip
  and `cli/tests/pack_cli.rs`).

### Added
- Phase 11.A (application services, ADR 0004): `ummp_core::app` facade for the desktop UI.
  Sync services (analyze, scan, targets, plan, settings) and jobs on worker threads with
  events, cancel and stale-job repair: port, in-place migrate (review flag required, rollback
  on cancel), AI assist (per-file approval over events), pack and build (risk gate).
- Phase 10 (ADR 0013): `ummp pack inspect|migrate|export` for modpacks. Reads and
  writes Modrinth `.mrpack`, CurseForge zip, Prism/MultiMC instances and plain folders;
  analyses every JAR in parallel; dependency graph (missing, duplicate, cycle, side);
  per-mod plan (keep, update, port, replace, remove, manual) with a reason for each;
  optional read-only Modrinth lookups with `--online` (cached as JSON); config migration
  applied through `MigrationEngine` with a checkpoint; `UMMP_PACK_REPORT.md`. Exit codes:
  0 done, 2 refused for a High-risk JAR, 3 done with mods left to you. Archive reads are
  bounded and path-checked.
- `docs/guides/`: detailed step-by-step guides for Phases 10–14 (workflow, environment
  quirks, APIs to reuse, milestones with test names, definition of done). They supersede
  the rough drafts in `docs/drafts/`.
- Phase 9 (ADR 0012): technology adapter SDK (`core/src/adapter/`, `docs/ADAPTER_SDK.md`)
  with 15 data-driven detection rules, native-library report, Groovy/Scala renames, Mixin
  member renames, and loader conversion (Fabric/Quilt ↔ NeoForge, Forge ↔ NeoForge,
  Fabric → Forge) with 1.21.1 build templates. `ummp port` turns a mod's source (folder or
  zip) into a ported copy plus `UMMP_REPORT.md`; `ummp adapters`; `migrate --from-loader`.
  Analyzer reads descriptors of source projects. Rough designs for Phases 10–14 in
  `docs/drafts/`. Verified on GitHub Actions: the demo Fabric mod and its NeoForge port both
  build, test and start a server.

### Changed
- `scan`: the standard Gradle wrapper JAR is one Medium finding (verify checksum) instead of
  High content findings; GitHub builds run `gradle/actions/wrapper-validation`.
- `build` (GitHub): failed stage log tails go to the job log; the artifact-less fallback uses them.
- Phase 8 (ADR 0011): `ummp scan` static malware-risk scan (class constant pools, sources,
  build scripts, nested JARs, native libraries, obfuscation); `ummp build` runs build, tests
  and a dedicated-server start on GitHub Actions (default) or locally (`--local`, new folder
  per build, scrubbed env, timeouts, process-tree kill) and prints a scored report with
  classified errors and crash info. High-risk mods are not built locally without
  `--i-accept-risk`. `docs/BACKLOG.md` lists deferred work.
- Phase 7 AI agent system (`core/src/ai/`, crate `ummp-ai-providers`, ADR 0010): Analysis,
  Migration, Debug and Review agents with JSON-schema output; search/replace proposals validated
  and applied only through `MigrationEngine` after review, approval and a checkpoint; retry,
  fallback model, token budget, cost tracking, audit log. CLI `ai-assist` and `ai-debug`.
- `MigrationEngine::apply_edit_set` (public checkpointed apply).
- Phase 6.C–6.G: build-script migration (`build_script.rs`), resources and 1.21 data pack folder
  moves (`resources.rs`, KB `pack_formats` table), Mixin migration (`mixin.rs`), class-level
  bytecode remapping (`bytecode.rs`, `ummp remap-jar`, ADR 0009), and recipe execution.
- `FileSystem::remove`; `MigrationEngine::compute_edits` now returns an `EditSet` with moves.
- Phase 6.B descriptor migration (`core/src/descriptor.rs`): retargets Minecraft and loader
  version requirements in Fabric/Quilt/Forge/NeoForge descriptors, preserving formatting.
- ADR 0008: simple names after an all-lowercase (package) qualifier are renamed.
- Phase 6.A migration engine (`core/src/migration.rs`): planner with per-version stages,
  token-aware Java/Kotlin API renamer, unified diffs, Markdown/JSON report, checkpointed apply
  with automatic restore on failure.
- CLI: `ummp migrate` (dry run by default, `--apply`, `--report`), `ummp rollback`;
  `ummp analyze` now runs the analyzer engine (`--json` for machine-readable output).
- Real checkpoint snapshots and restore (`CheckpointStore::snapshot` / `restore`), and
  `filesystem::resolve_within` path guard.
- Analyzer: Quilt (`quilt.mod.json`), NeoForge `neoforge.mods.toml`, `[[dependencies.<modId>]]`
  tables and version ranges.
- ADRs 0001-0007 in `docs/decisions/`; `docs/KNOWN_LIMITATIONS.md`.

### Fixed
- Analyzer aborted on any JAR containing a binary entry (all real mods).
- `parse_version("1.21")` returned 1.21.1.
- All knowledge-base tests failed (temp directory deleted while the DB was open).
- CI: clippy errors and rustfmt drift on `master`.

### Added
- Phase 3 core engine: project import with path validation, filesystem abstraction trait, metadata model, event bus, migration session state machine, checkpoint/rollback, SQLite-backed job persistence (`JobDb`)
- Integration tests: full pipeline import/session/checkpoint/resume, job persistence round-trip, event bus, metadata roundtrip, session-job store consistency (27 tests total)
- Phase 4 analyzer engine: adapter-based detectors behind `IAnalyzer` (`JarInspector`, `SourceScanner`, `BuildSystemDetector`, `DependencyGraphBuilder`); JAR inspection covers Fabric `fabric.mod.json`, Forge/NeoForge `mods.toml` (flat and `[[mods]]` array formats), legacy `mcmod.info`, and `META-INF/MANIFEST.MF` fallback with `Mod-ID` header; source scan detects Java/Kotlin/Scala; build system detects Gradle/Maven; Windows zip path backslash normalization; 8 unit tests + integration test over 9-fixture mod corpus

## [0.1.0] - 2026-11-18

### Added
- Initial release placeholder
