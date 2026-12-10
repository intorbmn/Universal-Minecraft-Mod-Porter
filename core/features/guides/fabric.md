## Fabric specifics

- **Descriptor:** `src/main/resources/fabric.mod.json`; the entrypoint class implements
  `ModInitializer` and does its work in `onInitialize()`.
- **Mappings:** UMMP mods use Mojang names (`BuiltInRegistries`, `Item.Properties`,
  `BlockBehaviour.Properties`); from 26.1 the game is unobfuscated and needs no mappings.
  Yarn names from older tutorials (`Registries.ITEM`, `Item.Settings`) do not compile here.
- **1.14.4-1.15.2:** `FabricBlockSettings.of(Material.STONE)...build()` (Mojang's
  `lightLevel(int)` is protected there), `.lightLevel(n)` (an int),
  commands through `CommandRegistry.INSTANCE.register(false, dispatcher -> ...)`; there is no
  `requiresCorrectToolForDrops()` or `fireResistant()`.
- **Before 1.19.3:** registries are `Registry.BLOCK` / `Registry.ITEM`, creative tabs use
  `FabricItemGroupBuilder`, block properties start with `Properties.of(Material.STONE)`.
  Before 1.19 text is `new TextComponent(...)` and commands use the v1
  `CommandRegistrationCallback` with `(dispatcher, dedicated)`. 1.16.x compiles for Java 8:
  no `var`, records or pattern matching.
- **Registration:** `Registry.register(BuiltInRegistries.BLOCK, id, new Block(props))` in
  static fields of a class that `onInitialize()` touches. From 1.21.2 properties need
  `.setId(ResourceKey.create(Registries.BLOCK, id))` (and `Registries.ITEM` for items).
- **Creative tabs:** `FabricItemGroup.builder()` before 26.1, `FabricCreativeModeTab.builder()`
  from 26.1 (Fabric API).
- **Commands:** `CommandRegistrationCallback.EVENT.register((dispatcher, registryAccess,
  environment) -> ...)` from Fabric API.
- **Build:** Fabric Loom; the Fabric API version must match the Minecraft version.
- **Pitfalls:** registering outside `onInitialize()` (or a class it loads) means nothing is
  registered; a missing `.setId` on 1.21.2+ fails at startup.
