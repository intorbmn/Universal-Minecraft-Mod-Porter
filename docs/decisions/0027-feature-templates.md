# ADR 0027: Feature templates and owned generated files

- Status: Accepted
- Date: 2026-12-02
- Phase: 15.B

## Context
Mods made by `ummp new` (ADR 0026) need features: block, item, recipe, creative tab and
command, with editable properties, for Forge, NeoForge and Fabric from Minecraft 1.20. Adding
two features must not break a file, removing one must remove its code, and nothing the user
wrote by hand may be lost silently. The same core will back the desktop form, the MCP tools
and AI-written features.

## Decision
- **The feature list is the source of truth.** `ummp-mod.toml` at the project root holds the
  mod (loader, Minecraft version, IDs, main class), an ordered `[[feature]]` list with
  `[feature.props]`, and `[generated]`: the SHA-256 of every file UMMP wrote. Users may edit
  the features by hand; every command validates the whole file first.
- **UMMP owns whole files and rebuilds them.** `<Main>Content.java` (all registrations), the
  lang file, blockstates, models, item definitions, placeholder textures, loot tables, the
  pickaxe tag and recipes are rendered from the manifest every time. The main class calls
  `<Main>Content.register(...)` once; `ummp new` writes that call, the empty content class and
  the manifest. No code is spliced into user files.
- **Hand edits are detected, not merged.** A generated file that would be rewritten or deleted
  and whose hash differs from `[generated]` (or that UMMP never generated) stops the command,
  which names the files; `--force` replaces them. Missing generated files are recreated. All
  writes go through `MigrationEngine` after a checkpoint, with `resolve_within`.
- **Templates are data.** `core/features/eras.toml` has one `[base.<loader>]` template set and
  `[[era]]` overrides from `min_mc`; `core/features/dialects.toml` has what changes with the
  Minecraft version for every loader; `core/features/properties.toml` types and bounds every
  property and drives `--set` parsing. Property-to-code chains (`.strength`, `.stacksTo`, …) and
  resource JSON are built in Rust (Mojang names are the same in every loader; `serde_json`
  escapes). Text values become Java or JSON string literals, never code.
- **Rules.** IDs `[a-z][a-z0-9_]{0,63}`, shared by blocks and items (one item registry); no
  renames (remove + add); a recipe or an explicit tab list that uses a block or item blocks its
  removal; a tab without `items` lists the whole mod live; tab icons and items are this mod's.

### Eras as built (CI run 46875973395: 11 builds, all five features)
| Loader | Era from | Difference |
|---|---|---|
| Forge | 1.20 | `FMLJavaModLoadingContext.get()` |
| Forge | 1.20.5 | context passed to the mod constructor |
| Forge | 1.21.2 | `setId(BLOCKS.key(id))` |
| Forge | 26.1 | `getModBusGroup()`, `RegisterCommandsEvent.BUS` |
| NeoForge | 1.20.4 | `DeferredRegister.Blocks/Items`, `registerSimple*(id, Properties)` |
| NeoForge | 1.21.10 | `registerSimple*(id, p -> p…)` |
| Fabric | 1.20 | `Registry.register` with Mojang mappings |
| Fabric | 1.21.2 | `setId(ResourceKey.create(...))` |
| Fabric | 26.1 | `FabricCreativeModeTab` |

| Dialect from | Change |
|---|---|
| 1.20 | `new ResourceLocation`, `hasPermission(n)`, `recipes/`, `loot_tables/`, `tags/blocks`, result `item` |
| 1.20.5 | recipe result `id` |
| 1.21 | `ResourceLocation.fromNamespaceAndPath`, `recipe/`, `loot_table/`, `tags/block` |
| 1.21.2 | ingredients as plain strings |
| 1.21.4 | `assets/<mod>/items/` item definitions |
| 1.21.11 | `Identifier`, `permissions().hasPermission(Permissions.COMMANDS_*)` |

The NeoForge skeleton era now starts at 1.20.4 (amends ADR 0026): 1.20.2–1.20.3 lack
`DeferredRegister.Blocks`.

## Consequences
- A new Minecraft change usually means a new era override or dialect entry; the build matrix
  contract test fails until the workflow builds the new era.
- Users who want custom code write it in their own classes; generated files are not theirs to
  edit (the header says so, and the hash check enforces it).
- Placeholder textures only until 15.I (uploads, game-texture picking).
