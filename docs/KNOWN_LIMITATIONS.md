# KNOWN_LIMITATIONS

Limitations of the current code, so nobody mistakes "it ran" for "it is correct".
Each entry names the module and the phase expected to address it.

## Analyzer (Phase 4)
- **Minecraft version fallback.** When a descriptor has no readable Minecraft version, the
  analyzer reports `1.20.1` instead of "unknown". `ModMetadata.minecraft` is not optional yet,
  so a missing version cannot be told apart from a real 1.20.1.
- **Source descriptor coverage.** Source projects are analyzed from the supported descriptor
  locations under `src/main/resources`; custom layouts and descriptors outside those paths
  can still be missed. Standalone JARs now produce a metadata-only analysis view and can be
  scanned, but cannot be ported or built without source.
- **Only the first mod** in a multi-mod `mods.toml` is reported.
- `tests/fixtures/generate.ps1` does not yet generate the three fixtures added in Phase 4
  gap closure (`fabric-classes`, `neoforge-b`, `quilt-a`); `generate.py` does.

## Knowledge base (Phase 5)
- **Seed data is illustrative, not authoritative.** `seed_knowledge()` contains sample rows
  (for example the synthetic `DemoWidget -> DemoGadget` rename and a "Fabric 1.12.2" row, which is really the
  separate Legacy Fabric project). It exists for tests. The CLI never seeds a user's KB.
- **Rows that fail to decode are skipped silently.** Query methods use
  `.filter_map(Result::ok)`; a corrupt row disappears instead of producing an error.
- No real mapping dataset (MCP, Yarn, Mojang, Parchment) is imported yet.

## Migration engine (Phase 6)
- **Covered:** source API renames, descriptors, `gradle.properties`/Java level, `pack.mcmeta`
  and 1.21 data pack folder renames, Mixin configs and descriptor strings, class-level
  bytecode remapping, tested KB recipes. **Not covered:** loader-to-loader migration;
  method/field renames (source and bytecode; needs member mappings); Gradle plugin and
  mappings versions (reported only); data pack *content* changes (e.g. recipe JSON schema
  changes); Kotlin string templates.
- **Built-in tables** (not in the KB): the Minecraft → Java table (`required_java`) and the
  1.21 data pack folder renames. Both are cited in code; update them there.
- **Pack formats** come only from the KB `pack_formats` table, which ships empty. Without
  rows, `pack.mcmeta` is left unchanged with a warning.
- **`remap-jar`** drops JAR signatures and does not touch reflection strings. Mixin
  injector method targets are reported, not verified.
- **Descriptors:** the loader requirement is updated only when the KB has a compatibility row
  for the exact target version; otherwise it is left as is with a warning. `ummp migrate
  --mappings` uses a KB with no compatibility rows, so it never updates loader versions.
  `loaderVersion` (the javafml language provider) and `mods.toml` → `neoforge.mods.toml`
  renames (NeoForge 1.20.5+) are reported, not changed. Escaped JSON strings are skipped.
- **No type resolution** (ADR 0007). A simple-name rule such as `DemoWidget -> DemoGadget` renames every
  standalone `DemoWidget` token, whichever class it refers to. After a dot it is renamed only
  when the qualifier is all-lowercase (ADR 0008), so `x.DemoWidget` on a lowercase variable
  is renamed too. Prefer qualified mappings.
- **Not rewritten:** string literals, comments, Kotlin string templates (`"${DemoWidget.ID}"`),
  and wildcard imports (`import com.example.*`).
- **Versions must be numeric** (`1.20.1`). Snapshots and pre-releases (`24w14a`,
  `1.21-pre1`) are rejected by the planner.
- **Recipes are listed, not executed.** The report names applicable recipes, but recipe
  steps are not interpreted yet.
- Files over 2 MiB or not valid UTF-8 are skipped with a warning.

## Checkpoints (Phase 3)
- Snapshots are full copies of the project (minus `.git`, `.gradle`, `build`, `target`,
  `out`, `run`), so disk use grows with each `migrate --apply`. Old snapshots are never
  pruned automatically.
- Symlinks inside the project are neither snapshotted nor restored.
- `restore` does not touch the skipped directories. Build output produced after a
  checkpoint survives a rollback.

## AI agents (Phase 7)
- No streaming; requests use a 10-minute HTTP timeout.
- No live API test in CI; the providers are tested against a local fake server only.
- Edits are search/replace; the model must quote text exactly once per file.
- Context is the files the rule-based migration touched, up to `context_chars`; larger
  files are skipped, not summarized.
- `ai-debug` needs a build or crash log supplied by the user (no build runner until Phase 8).
- ureq does not read `HTTPS_PROXY`.
- OpenAI-compatible servers differ in `json_schema` support; some ignore it.
- Agent memory across sessions is not implemented.

## Build & malware scan (Phase 8)
- If the network blocks GitHub artifact storage, `build` falls back to the job log: stage results only, no per-stage logs or test counts. Each build leaves a `ummp/<mod>-<time>` branch in the build repo (not deleted automatically).
- Local builds are isolated at process level only (copy, env allow-list, timeout, tree kill);
  a malicious build script still runs with your user's rights. Prefer the GitHub backend.
- The env allow-list drops proxy variables, so local builds behind a proxy may fail.
- Server check = a `Done (` line appears; client launch is not checked.
- Gradle only; JAR-only mods are scanned, not built.
- The scan is static: obfuscated or novel malware can pass, and native libraries and
  reflection give false positives. "No risk indicators" is not proof of safety.
- Full list of deferred items: `docs/BACKLOG.md`.

## Adapters and loader conversion (Phase 9)
- Loader conversion is structural: descriptor, entry bridge, build template, Mixin/AT/AW
  registration, a few package renames. Loader APIs (events, registries, networking, config)
  are listed as `assisted` with file:line, not rewritten.
- Build templates exist only for Minecraft 1.21.1 (NeoForge ModDevGradle, Fabric Loom);
  other versions and Forge targets get a `manual` finding for the build files.
- Descriptor dependency ranges without KB data are permissive (`[0,)`, `*`).
- Technology detection is pattern-based (first match per rule); rendering, shader and
  networking are detected, not migrated.
- The analyzer reads source descriptors only from `src/main/resources`.
- `scan` does not inspect `gradle/wrapper/gradle-wrapper.jar` (one Medium finding instead);
  GitHub builds validate it, local builds need `--yes`.
- Full list: `docs/BACKLOG.md`.

## Modpacks (Phase 10)
- "Supports the target" means exact Minecraft version equality plus the same loader; version
  ranges are not widened. A JAR whose descriptor cannot be read (the analyzer falls back to
  1.20.1) must not be trusted to fit a target.
- Closed JARs are never ported; only mods whose source you supply with `--sources` are.
  A ported mod is left out of the exported pack (you build it and add it yourself).
- UMMP never downloads JARs. An updated or replacement mod is written as URL + hash; folder,
  Prism and CurseForge outputs cannot hold URL-only entries and say so in the report.
- CurseForge: no API key, so entries stay unresolved and CurseForge packs only list entries
  that already had project/file ids. A Modrinth-only update cannot be written there.
- The mrpack hash check covers files bundled in the zip; listed downloads are verified by the
  launcher. Modrinth `env` is defaulted to required/required when the index omits it.
- `client-overrides/` and `server-overrides/` are merged into one overrides tree (a later
  file wins and a warning is added).
- Update versions' own required dependencies are not added; range upper bounds are
  under-reported.
- A server start is not a gameplay test, and no exported pack has been launched yet.
- Config migration knows only the rules in `pack_config_rules.toml` (synthetic sample data).

## Desktop application (Phase 11)
- The Windows installer is unsigned. Do not use it on a production machine; code signing is outside Phase 11.
- The Windows release workflow is manual (`workflow_dispatch`). It has not yet produced a verified installer in this phase.
- A real Windows install, launch, and sample-mod smoke test still requires a maintainer machine; automated UI tests do not replace this check.
- Build cancellation is cooperative between pipeline steps. A currently running Gradle or GitHub Actions build is not interrupted.
- The first implementation uses the default Tauri icons. Branding and screenshots remain follow-up work.

## Phase 12 (in progress)
- **Interim AI credential storage is plaintext.** `credentials.json` is shared by desktop and
  CLI. Unix mode 0600 and the per-user application-data directory reduce exposure, but any
  process running as the same user can read the key. This is temporary and must not be
  described as encrypted or equivalent to an OS keyring. The final storage backend remains
  a user decision (ADR 0015).
- Phase 12.D GitHub Action is implemented and smoke-tested. Phase 12.E plugin support is verified by CI #697. Plugins still run as the current OS user and are not OS-sandboxed. Plugins run as the current OS user: scrubbed environment and process-tree timeout do not provide an OS sandbox, so a malicious executable can still access files and processes permitted to that user.

- **REST API is local and single-user only.** Remote binding is an explicit opt-in and is not protected by TLS; do not expose it to untrusted networks. There are no AI routes, token-rotation command, or multi-user authorization model. Phase 12.B.
- **REST job events are bounded in-memory replay.** Events older than the server's 4096-event buffer are not replayed to late subscribers; persisted job state remains available through `GET /v1/jobs/{id}`. Phase 12.B.
- **REST path checks have a time-of-check/time-of-use gap.** A path is canonicalised and checked against `allowed_roots` before use; a local process that swaps a directory for a symlink in between could escape. The bearer token is printed once to the terminal when `ummp serve` starts.

## Production readiness (Phase 13)
- `ummp.exe` is a CLI. Double-clicking it opens a console that closes immediately, and the
  MSI installs it on `PATH` without a Start-menu entry; the desktop app is a separate
  installer. Users must run it from PowerShell.
- Binaries and installers are unsigned; SmartScreen and Gatekeeper warnings are expected.
- `ummp update --check` looks at the 30 newest releases only.
- Benchmarks use tiny synthetic fixture JARs; there is no large real-mod benchmark yet.
- Fuzzing has one completed 10-minute-per-target campaign; it shows no crash in that time,
  not the absence of bugs.
- Desktop CI runs `npm audit` without failing the job.

## Not started
Phase 13 is in progress; Phase 14 (community) has not started.


## MCP server (Phase 12.C)
- MCP is a local stdio child process, not a remote or multi-user service. A compatible client must launch it.
- The caller is responsible for obtaining human approval before invoking `ummp_port` with `approve=true` or `ummp_rollback` with `confirm=true`; stdio itself cannot prove that a human reviewed the action.
- Job reports expose the persisted job result and recent log tail only; they are not a full archival report store.
- Local builds are permitted only when the application risk check allows Low risk, but build scripts still run with the user's OS permissions. Prefer GitHub Actions.
- MCP uses the same canonical path validation as REST and therefore shares its time-of-check/time-of-use gap. No real Claude Code client smoke test has been recorded yet; see `docs/MCP.md`.

## Phase 13 production readiness (in progress)

- **13A benchmarks:** Criterion workloads exist, but no baseline timings or performance targets have been recorded. The guide requires measurements on a named machine and targets agreed before optimization claims.
- **13C security:** RustSec and cargo-deny checks pass in the integrated CI, but the full repository security review is reserved for the RC commit and has not been completed.
- **13D fuzzing:** Nine fuzz targets cover class files, descriptors/YAML, mrpack, ZIP import, Gradle logs, crash reports, plugin protocol, REST DTOs and MCP arguments. The workflow runs 10-minute campaigns; a Phase 13H push touching `fuzz/**` or `.github/workflows/fuzz.yml` triggers all nine; documentation-only pushes do not. No campaign may be called clean until its workflow run completes and artifacts are triaged. The `plugin.yml` arm tests YAML decoding only; UMMP does not migrate Spigot/Paper descriptors.
- **13E recovery:** Recovery restores the latest pre-transform checkpoint for a supplied session UUID. It is rollback-only; it does not continue/replay migration because the exact edit plan is not persisted. `AppServices::open` marks persisted `Running` jobs as interrupted. Snapshots exclude `.git`, build output and other `SKIP_DIRS`. A real process-kill smoke test remains pending.
- **13F distribution:** cargo-dist configuration and PR plan are validated. No RC tag has been published and no release artifacts have been installed by a user; Windows binaries are unsigned and may trigger SmartScreen.
- **13G update checks:** explicit and opt-in checks are implemented and stable CI passes. A live check against an actual published release and manual opt-in/throttle verification remain pending until an RC/stable release exists.
- **13H documentation:** English and Vietnamese user guides are present; local Markdown links in README and both guides resolve, and examples were cross-checked against Clap argument definitions. Running a built RC binary's `--help` and comparing installer instructions with actual platform artifacts remain pending.
- Incremental modpack migration remains unimplemented; the Phase 13B cache reuses deterministic per-JAR analysis and scan results only.
- **14.C/14.D rules and recipes:** `[[replacement]]` and `[[config_rule]]` (modpack rules) cannot be imported or put in a recipe yet; the pack engine reads them from an embedded file. `kb import` takes a folder only, not a release URL. Cases run the token renamer only (not Mixin, bytecode or descriptor changes), and a case must be in the same file as the mapping it covers. Compatibility rows have no case. A recipe supplies `to`, `from`, `loader` and `min_confidence` to the CLI; REST, MCP and the desktop app can pass `recipe` but must send `to` themselves. `ummp kb validate` proves a rule does what its author wrote, not that the author is right: review still decides.
- **14.A/14.B community docs and SDK:** `CONTRIBUTING.md` has not yet been followed from a clean clone by an independent reviewer (only the commands were run by its author). The SDK and core keep two protocol definitions that are tied together only by golden files (ADR 0022); a wire change must update both. The template plugin test builds with cargo at test time, so it needs a working toolchain and takes a few seconds longer than other integration tests. The Code of Conduct reporting route uses GitHub private advisories because no contact address has been chosen.
- **14.E plugin index:** the index is trusted by its https origin and the maintainer's review; it is not signed (backlog). The default index repository `ummp-knowledge` does not exist until the maintainer creates it, so the default `plugins search` fails with a clear message. Plugins are not sandboxed. `plugins install` never updates or removes an installed plugin. The `Component::Normal` re-check in unpacking is redundant with `enclosed_name` (equivalent mutant, kept as defence in depth).
- **14.G community regression:** the nightly workflow only ports cases (`ok` = exit 0, `refuse` = exit 1–5); it does not build the ported sources on GitHub runners or compare file contents, because the GitHub build backend needs a sandbox repository and credentials. It has never run on a schedule yet (a new workflow runs only from the default branch), and the community cases folder does not exist until `ummp-knowledge` is created.
- **14.H documentation site:** the book config and workflow were written without a local `mdbook build` (a downloaded `mdbook` binary was not run here); `core/tests/docs_book.rs` checks the table of contents and the links between pages, and CI builds the book. External links are not checked, Mermaid diagrams show as code blocks (no `mdbook-mermaid`), and Pages must be enabled once by the maintainer (Settings → Pages → GitHub Actions). Pages outside `docs/SUMMARY.md` (phase files, guides, drafts) are not published.
- **14.F issue reporting:** the report takes files the person names, not a session id, and redaction is pattern-based (read the preview). Browser mode is limited to a 7,000-character URL; longer reports need `--gh`, which needs an authenticated GitHub CLI.

## Mod Creator (Phase 15.A)
- `ummp new` makes an empty mod only: no blocks, items, recipes, creative tabs or commands yet (15.B onwards). No UI or MCP tool for it yet.
- Forge 1.12.2 and 1.14.4+, Fabric 1.14.4+, NeoForge 1.20.4+. Minecraft 1.13.x and 1.14–1.14.3 are not supported (no official mappings or maintained build plugin); 1.11 and older are out of scope. Building a 1.12.2 mod needs JDK 25 (RetroFuturaGradle); the mod itself compiles for Java 8. Building 1.14–1.19 mods needs JDK 17 even though the mod compiles for Java 8/16; Forge 1.14–1.17 builds also download the old JDK on first use.
- On 1.12.2–1.15.2 items cannot be fire resistant, and Fabric blocks on 1.14.4–1.15.2 have no "requires tool"; setting those properties is refused. 1.12.2 blocks drop themselves (no loot tables) and `requires tool` means a pickaxe of any level.
- Loader versions are looked up online (10 s timeout). The bundled fallback table (`core/skeletons/versions.toml`) is dated, can be stale and covers fewer Minecraft versions; the CLI says when and why it was used. Every entry is built offline by the `Skeleton build` workflow.
- The skeleton build check uses one Minecraft version per era; other patch versions in the same era are not built in CI.
- `gradlew` is written without the executable bit. Run `sh gradlew build` (or `gradlew.bat build` on Windows).
- UMMP does not install a JDK. Install the Java version `ummp new` prints.
- NeoForge publishes no stable build for Minecraft 26.1 itself; `ummp new --loader neoforge --mc 26.1` refuses and asks for a version with a build (for example 26.1.2).

## Mod Creator features (Phase 15.B)
- Five features only (block, item, recipe, creative tab, command), each with the properties listed in `docs/CLI.md`. No food, tools, armour, block entities or custom behaviour yet.
- Textures are generated single-colour placeholders until 15.I.
- Generated files (`<Main>Content.java`, lang, models, recipes, loot tables, the pickaxe tag) belong to UMMP: edits there are refused unless `--force`, which replaces them. Put your own code in your own classes.
- IDs cannot be renamed (remove and add). Creative tabs show only this mod's blocks and items.
- Mods made before 15.B (no `ummp-mod.toml`) are not adopted; recreate them with `ummp new`.
- NeoForge starts at Minecraft 1.20.4. CI builds one or two Minecraft versions per feature era. Before 1.20 every generated block uses `Material.STONE`.
- Commands reply with fixed text; arguments and logic are not generated.
- No desktop form or MCP tools for features yet (CLI only).
- Changing `loader` or `minecraft` in `ummp-mod.toml` by hand regenerates the feature files for the new version but leaves `build.gradle` and the loader descriptor as they were; create a new mod with `ummp new` instead.

## Mod creation from Claude Code and Codex (Phase 15.H)
- Tested over MCP stdio in CI; creating and building a mod from the real Claude Code and Codex clients is a manual check.
- Guides cover the five UMMP features and loader-wide rules; for other APIs the agent relies on its own knowledge and the compile errors.
- The create preview lists files with the bundled versions; the real loader version is looked up when `approve=true`.
- Building goes through the agent's own `sh gradlew build` or `ummp_build` (GitHub by default; local only for Low risk).
- `approve=true` / `force=true` are sent by the agent; the human gate is the MCP client's permission prompt. An approved call must carry the preview's `plan_token` and is refused if the plan changed, but an agent can still preview and approve without asking.

## JDK manager (Phase 15.C)
- A JDK is recognised by its `release` file and `bin/javac`; a JDK without `release` must be added by a folder that has one.
- An added folder that later stops being a JDK is skipped silently in the list.
- The Windows installer step is a message in the NSIS installer only; the MSI shows nothing (use Settings > Java).
- Detection does not search every drive; JDKs outside `JAVA_HOME`, `PATH` and the standard folders must be added or found through `UMMP_JDK_ROOTS`.

## Build in the app (Phase 15.D)
- GitHub builds do not use the local JDK list (the runner installs its own Java).
- The jar list comes from `build/libs` of the build copy; jars written elsewhere by a custom Gradle setup are not listed.

## Mod Creator screen (Phase 15.E)
- The editor is a plain text area: no syntax highlighting, completion or Java error markers; compile errors show in the build.
- Text files up to 1 MiB only; binary files (textures) are listed but cannot be opened. Projects with more than 5000 source files are refused.
- Every save makes a checkpoint.
- Features can be added and removed in the screen; changing a property of an existing feature still needs `ummp feature set` or remove and add.

## Features written by AI (Phase 15.F)
- AI can create files only under `src/main/java` (`.java`) and `src/main/resources` (text files); it cannot change build files, add libraries, generated files or textures.
- AI-written code is not compiled before you approve it; build the mod to find errors.
- Results depend on the model; the version guide is sent with every request, but the code can still be wrong.

## Real mod layouts (tested on AppleSkin and Clumps)
- Resource folders are read from `build.gradle` only when declared on one line (`sourceSets.main.resources.srcDirs += 'x'`, `resources { srcDir 'x' }`); other forms need `src/main/resources`.
- Multi-loader repositories (`common/` + `fabric/` + `forge/`) are not ported as a whole: one loader folder can be ported, and its output cannot build until the shared code is merged in.
- Loader conversion replaces build files only for Minecraft 1.21.1 (the bundled templates); other versions get a "convert build.gradle by hand" note.
- Fabric loader/API and Yarn versions and `pack_format` for the target come from the knowledge base; when it has none, the report says to update them by hand.
- Large API redesigns (1.20.5 custom payload networking, NeoForge event changes) are reported for `ai-assist` or manual work, not rewritten.
- Ports across the 1.13 update (1.12 -> 1.13+) and downgrades are refused. Fabric <-> (Neo)Forge conversions leave most event and API code for review (AppleSkin: 12 of ~20 Java files).
- Loader conversion builds use the `ummp new` skeletons (Mojang mappings) where no MDK template exists; a version unknown online, in the KB and in the bundled table is written as `UNSET` for the user to set. The desktop app, server and modpack ports do not look versions up online (ADR 0033).

