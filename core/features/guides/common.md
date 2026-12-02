## How to build a mod with UMMP (for coding agents)

1. **Create the project with UMMP, never from scratch.** Call `ummp_create_mod` with
   `approve=false` to preview, ask the human, then call it again with `approve=true`. The
   skeleton is verified to build for this loader and version.
2. **Add standard content with `ummp_feature`:** `block`, `item`, `recipe`, `creative_tab`,
   `command`. Preview with `approve=false`, apply with `approve=true`. `ummp_mod_templates`
   lists every property, its type, bounds and default.
3. **Write custom code in your own classes** (for example `DemoWidgetEvents.java`) and call
   them from the main class. Read and reference the generated fields (`BLOCK_DEMO_BLOCK`,
   `ITEM_DEMO_GEM`, ...) from there.
4. **Build** with `sh gradlew build` in the project folder (Windows: `gradlew.bat build`), or
   with `ummp_build`. The jar is in `build/libs/`. Fix compile errors against the API shown
   in this guide, not against older tutorials.

### Files UMMP owns — do not edit them
`ummp-mod.toml` lists them under `[generated]` with a hash: the `<Main>Content.java` class,
`assets/<mod_id>/lang/en_us.json`, the generated models, blockstates, item definitions,
textures, loot tables, recipes and the pickaxe tag. UMMP rebuilds them on every
`ummp_feature` call and refuses to overwrite hand edits unless `force=true`, which replaces
them. Extra translations go in another language file or through a feature's `name`.
You may edit `ummp-mod.toml` itself (features and their props); invalid entries are refused.

### Rules that keep a mod loading
- IDs are lowercase `[a-z][a-z0-9_]*`; a block and an item cannot share an ID.
- Every registered block or item needs a model, a texture and a lang entry; features add
  them for you. For your own registrations, copy the layout from the example below.
- Register only during the loader's registration phase (the patterns below); never create
  registry objects lazily at runtime.
- Use the Java version this guide names; a newer JDK can fail with "Unsupported class file
  major version".
- Item references are `namespace:path` (`minecraft:stick`, `demo_widget:demo_gem`).
