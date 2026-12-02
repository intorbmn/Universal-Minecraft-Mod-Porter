# Phase 15 — Mod Creator (planned, not started)

Requested by the user on 2026-11-27. Start only after Phases 13 and 14 are COMPLETED and the
user says so. This file records the request; it is not an approved design. Design it with
brainstorming and an ADR before any code. Step-by-step guide:
[`docs/guides/phase-15-mod-creator.md`](../guides/phase-15-mod-creator.md).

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
- **Versions:** every loader on every version it supports between Minecraft 1.7 and 26.3
  (Forge from 1.7, Fabric from 1.14, NeoForge from 1.20.1).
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

## Progress

### 15.A + 15.B — template model, generator, feature templates (in review, 2026-12-02)
Design: `docs/superpowers/specs/2026-12-02-phase15ab-mod-creator-core-design.md`; decision:
ADR 0026. Scope decided by the user: Forge, NeoForge and Fabric on 1.21.1 and 1.20.1; features
block, item, recipe, creative tab.

Done and tested (`core/tests/creator.rs`, 13 tests, plus 3 unit tests in `core/src/creator.rs`):
- Validation of mod id, package, name, loader, version, features and `requires`.
- `generate` is pure and deterministic; the feature order the user ticks does not change output.
- `create_project` writes new files through `MigrationEngine` after a checkpoint; refuses a
  non-empty folder; writes nothing for an invalid spec.
- Mutation checks (each made the named tests fail, then restored): lang slot not rendered (9
  fail), tab-items slot not rendered (2 fail), feature order follows the user (1 fail),
  non-empty check skipped (1 fail).

Not done, so this milestone is **not** COMPLETED:
- Templates exist for NeoForge 1.21.1 and Fabric 1.21.1 only. Forge 1.20.1/1.21.1, NeoForge
  1.20.1 and Fabric 1.20.1 need pinned versions from the official MDK; they are refused, not
  guessed.
- Nothing compiles the generated Java (15.D/15.G).
- Fabric has no creative-tab template (see KNOWN_LIMITATIONS).
