# Phase 15.B — Feature templates: design

Date: 2026-12-02. Status: approved by delegation (the user chose approach A and data
templates, and asked the implementer to make the remaining calls and ask only when a test
or an undecidable choice needs them).

## Intent
A mod made with `ummp new` (15.A) gets features: **block, item, recipe, creative tab,
command**. Item properties are editable. Each feature writes the right registration code,
assets, lang entries and data files for its loader (Forge, NeoForge, Fabric) and Minecraft
version (1.20 → newest, same range as 15.A). Adding two features never breaks a file, and
removing a feature removes its code. The same core is used later by the desktop form, the MCP
tools (15.H) and AI-written features.

Goals:
- `ummp feature add|set|remove|list` on a project created by `ummp new`.
- Every feature × loader × feature era builds a jar with Gradle in CI.
- Changing or removing a feature never loses code the user wrote by hand without asking.

Non-goals (later milestones): desktop form, MCP tools, AI-written features, texture upload
and game-texture picking (15.I), versions below 1.20, features beyond the five.

Anti-goals: generated code that needs hand fixes to compile; silent overwrite of user edits;
Mojang assets or code in the repo (placeholder textures are generated, synthetic).

## Decisions

### 1. The project keeps a feature list (user, approach A)
`ummp-mod.toml` at the project root records the mod (loader, Minecraft version, mod ID,
name, package, main class) and an ordered list of features with their properties. It is
the source of truth; UMMP regenerates generated files from it.

### 2. UMMP owns whole generated files (implementer's call)
Instead of splicing code between markers inside user files, UMMP owns a fixed set of files
and rewrites each one completely on every change:
- `src/main/java/<package>/<MainClass>Content.java` — one class holding every registration
  (blocks, items, creative tabs, commands) with a `register(...)` entry point.
- `assets/<mod_id>/lang/en_us.json`.
- Per block/item resource files (blockstate, block/item models, item definitions where the
  version needs them, loot table, placeholder texture) and per recipe data files.

The main class calls `<MainClass>Content.register(...)` once; `ummp new` now writes that call,
the empty content class and `ummp-mod.toml`, so every new mod is already feature-ready.

Why: concatenating snippets into a file UMMP fully owns cannot conflict, and removal is just
regeneration without the feature. Hand edits are detected, not merged (see 4).

### 3. Features are data templates (user, approach 1)
`core/features/` mirrors `core/skeletons/`:
- `core/features/eras.toml` — feature eras per loader with `min_mc` (an era runs until the
  next one of the same loader). Feature eras are independent of skeleton eras because APIs
  move on a different schedule (for example Fabric 1.21.2 registry keys, the 1.20.5 recipe
  result format, the 1.21 `recipe/` folder, the 1.21.4 item definitions).
- `core/features/<era>/content.java` — the content class with slots
  (`// ummp:slot imports|fields|register|commands`).
- `core/features/<era>/<feature>/` — `snippets.toml` (text per slot) and resource files with
  `{{placeholders}}`; embedded by `core/build.rs` like skeletons.
- `core/features/properties.toml` — each feature's properties: name, type, bounds, default,
  and the eras that support it. Validation happens in Rust from this table before any
  rendering.

Rendering reuses `skeleton::render` (unknown placeholder and unclosed marker stay errors).
Placeholder textures are 16×16 solid-colour PNGs written by a small encoder in Rust (stored
deflate, CRC) — no new dependency, nothing copied from Minecraft.

### 4. Hand edits are detected by hash
`ummp-mod.toml` stores the SHA-256 of each generated file as last written. Before a
regeneration, a generated file whose current hash differs is a hand edit: the command stops,
names the files, and writes nothing unless `--force` is given. A missing generated file is
recreated. Files UMMP did not generate are never touched. All writes go through
`MigrationEngine` after a checkpoint (ADR 0005/0006), and paths use `resolve_within`.

### 5. Features and properties
IDs are `[a-z][a-z0-9_]{0,63}`, unique per kind. References (`namespace:path`) are checked
to point at a feature in this mod or at a `minecraft:` ID with a valid shape.

| Feature | Properties |
|---|---|
| block | `id`, `name`, `hardness` (0–50, default 1.5), `resistance` (0–3600000, default 6), `light` (0–15, default 0), `requires_tool` (bool), `color` (placeholder texture, hex). Registers a block and its block item. |
| item | `id`, `name`, `stack_size` (1–64 before 1.20.5, 1–99 from 1.20.5; default 64), `durability` (0 = none; > 0 forces stack size 1), `rarity` (common/uncommon/rare/epic), `fire_resistant` (bool), `color`. |
| recipe | `id`, `kind` (shaped/shapeless), `pattern` (1–3 rows of ≤3 chars, shaped only), `keys` (char → item ID), `ingredients` (shapeless, 1–9), `result` (item ID), `count` (1–64). |
| creative_tab | `id`, `title`, `icon` (item ID), `items` (default: every block and item of the mod, in list order). |
| command | `name` (`[a-z][a-z0-9_]*`), `permission` (0–4, default 0), `reply` (plain text, ≤ 256 chars). Replies to the caller. |

Text values (names, titles, replies) go into JSON lang files or Java string literals through
escaping functions; they never become code.

### 6. CLI
```
ummp feature list [--project DIR] [--json]
ummp feature add <kind> --id ID [--set key=value ...] [--project DIR] [--force]
ummp feature set <kind> <id> --set key=value ... [--force]
ummp feature remove <kind> <id> [--force]
```
Invalid input exits 5 and writes nothing. A recipe or tab that references a removed item
makes the removal fail with the list of dependants.

### 7. Verification
- Golden output per feature × feature era (rendered with synthetic values), and a golden
  "all five features" mod per era.
- Unit tests: property validation and bounds per era, escaping, reference checks, hash
  detection (edit → refuse, `--force` → overwrite, missing → recreate), remove restores the
  no-feature output byte for byte, PNG encoder output decodes (checked against the PNG
  signature, IHDR and CRCs).
- `Skeleton build` workflow gains a job per feature era that creates a mod with all five
  features and builds it with Gradle. That run is the acceptance evidence.

### 8. Edge rules (from the builder check; implementer's calls)
- **Mods without `ummp-mod.toml`** (made before 15.B, or by hand): `feature` commands refuse
  with exit 5 and say to recreate the mod with `ummp new`. No adoption: the main class is the
  user's file. 15.A is unreleased, so no user has such a mod yet.
- **Creative tab `items`:** absent means "every block and item of the mod" and stays live
  (new features appear, removal is never blocked by it). An explicit list is fixed and its
  entries are dependants for the removal check.
- **No renames.** `feature set` cannot change `id` or a command's `name`; rename is remove +
  add. Removal deletes the feature's generated files through `EditSet.deletes` (checkpointed).
- **`ummp-mod.toml` may be edited by hand.** It is the source of truth, not hash-checked.
  Every command loads and validates the whole file first; any invalid entry exits 5 with the
  entry and the reason, and nothing is written.
- **`--project DIR`** works on every `feature` subcommand (default: current directory).
- **Hand-edit check covers deletion too:** a generated file that would be rewritten or
  deleted and whose hash differs stops the command unless `--force`.

## Approaches considered
- **Owned whole files vs. marker regions in user files.** Markers keep everything in one
  user file but need merge logic and fail when users edit near them. Owned files: chosen.
- **Data templates vs. Rust generators vs. hybrid.** Data templates: chosen by the user;
  Rust only validates properties and assembles slots. Hybrid stays available if an era's
  property-to-code mapping cannot be expressed as snippets.

## Left to the builder
Exact feature era boundaries and API calls per loader and version are settled by the CI
build, as in 15.A. The builder records each boundary in the ADR.
