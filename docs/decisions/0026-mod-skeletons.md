# ADR 0026: Mod skeletons as bundled data

- Status: Accepted
- Date: 2026-12-02
- Phase: 15.A

## Context
Phase 15 creates new mods. The first step is an empty project that builds for a chosen
loader and Minecraft version. The skeleton must change with loaders and versions without
code changes, must not ship Mojang or loader code, and must be written like every other
edit (ADR 0005/0006).

## Decision
- **Skeletons are files, not code.** `core/skeletons/<era>/files/` holds the project files
  with `{{placeholder}}` markers; `core/skeletons/common/files/` holds the Gradle wrapper
  shared by all eras. `core/build.rs` embeds them at build time.
- **Eras.** `core/skeletons/eras.toml` lists eras by loader with `min_mc`, Java, Gradle
  and plugin version. An era runs until the next era of the same loader. Shipped eras:
  Forge 1.20 / 1.20.5 / 26.1, NeoForge 1.20.4 (was 1.20.2; see ADR 0027) / 1.20.5 / 26.1, Fabric 1.20 / 1.20.5 / 26.1
  (Java 17 / 21 / 25). Versions 1.12–1.19 come later; 1.11 and older are out of scope.
- **Loader versions online, with a bundled fallback.** `providers::loader_versions` asks
  Fabric meta and Maven, Forge promotions (recommended, else latest) and NeoForge Maven
  (`1.X.Y` → `X.Y.*`, `26.x` → `26.x.*`, no pre-releases). If that fails or `--offline` is set,
  `core/skeletons/versions.toml` is used and the result says `fallback <date>`.
- **Binary creates.** `EditSet` gained `creates: Vec<BinaryFile>` so the wrapper jar is
  written by `MigrationEngine` after a checkpoint, with `resolve_within`.
- **Build check.** `.github/workflows/skeleton-build.yml` builds one mod per era with the
  era's JDK. It runs by hand and on PRs that touch skeletons.
- The Gradle wrapper jar is Apache-2.0 (Gradle), same licence as UMMP.

## Consequences
- New loader or Minecraft versions usually mean a new era directory and an `eras.toml`
  entry; the matrix test fails until the workflow covers it.
- The fallback table goes stale; it is dated and the CLI says when it was used.
- `gradlew` is embedded without the executable bit; docs and CI run `sh gradlew`.
