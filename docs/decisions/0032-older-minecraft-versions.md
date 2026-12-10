# ADR 0032: Older Minecraft versions in the Mod Creator

- Status: Accepted
- Date: 2026-12-11
- Phase: 15.G

## Context
Skeleton and feature eras started at Minecraft 1.20. The goal is every version the three
loaders can mod, down to 1.12.x (1.11 and older out of scope). The current build plugins
(Loom 1.6, ForgeGradle 6) still build these versions but must run on JDK 17, while the mod
must compile for the version's own Java (8 for 1.16.x, 16 for 1.17.x).

## Decision
- An era has `java` (the JDK that runs Gradle, picked by the JDK manager for builds) and an
  optional `release` (the Java the mod compiles for, `{{java_release}}`). The invariant test
  now checks `release` against the Minecraft version's Java.
- One `fabric-legacy` and one `forge-legacy` skeleton serve 1.16-1.19.4 through `release`.
- Feature eras per API break: Fabric 1.16 (v1 commands, `TextComponent`, `Registry.BLOCK`,
  `FabricItemGroupBuilder`), 1.19, 1.19.3, 1.19.4; Forge 1.16 (MCP class names with Mojang
  members), 1.17 (`fmllegacy.RegistryObject`), 1.18, 1.19, 1.19.3, 1.19.4 (tabs via
  `CreativeModeTabEvent.Register`). A feature era may override the dialect's
  `ResourceLocation` import.
- Fabric API builds tagged with the minor line (`+1.16`) are found for patch versions.
- Every new era is built with Gradle by the `Skeleton build` workflow (skeleton and all five
  features).

- Part 4 (1.14.4-1.15.2): block and item property chains are era templates; an empty
  template means the version lacks the property and setting it is refused by name
  (`FeatureEra::supports`). Fabric there uses `FabricBlockSettings` (Mojang's
  `lightLevel(int)` is protected) and the v0 command registry; Forge uses
  `new DeferredRegister<>`, `FMLServerStartingEvent` and `harvestTool`.

- Part 5 (Forge 1.12.2): RetroFuturaGradle 2.0.3 (the maintained plugin; ForgeGradle 2.3
  needs download hosts that are gone), MCP `stable_39`, Gradle run on JDK 25, Java 8 toolchain
  via Foojay. The renderer's `legacy_assets` dialect writes the 1.12 layout (`.lang`, recipes in
  `assets/`, plural texture folders, `normal` blockstate variant, no loot tables or tags).
  Eras may set `max_mc`.

## Not covered
- Minecraft 1.13.x and 1.14-1.14.3: short-lived versions without official mappings or a
  maintained build plugin; not worth a third set of MCP templates.
- 1.11 and older: out of scope (phase plan).

## Consequences
- Building an old mod needs JDK 17 on the user's computer. Forge 1.16/1.17 also need the old
  Java for ForgeGradle's MCP steps; the skeleton's Foojay toolchain resolver downloads it
  on the first build (network needed).
- Generated code on 1.16-1.19 uses `Material.STONE` for every block.
