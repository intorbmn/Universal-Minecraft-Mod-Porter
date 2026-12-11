## Forge specifics

- **1.12.2:** built with RetroFuturaGradle and MCP `stable_39` names (`net.minecraft.block.Block`,
  `Material.ROCK`, `CreativeTabs`, `EnumRarity`). Register in `RegistryEvent.Register<Block>` /
  `<Item>` subscribers, give each object `setRegistryName` and `setTranslationKey`, register item
  models in `ModelRegistryEvent` (client only), and add commands as `CommandBase` in
  `FMLServerStartingEvent`. `setHardness`/`setResistance`/`setLightLevel` are protected: call them
  in a subclass. Resources: `lang/en_us.lang` (`tile.<mod>.<id>.name=...`), recipes in
  `assets/<mod>/recipes/`, textures in `textures/blocks/` and `textures/items/`; no data packs.
- **1.14.4-1.15.2:** `new DeferredRegister<>(ForgeRegistries.BLOCKS, MOD_ID)`, commands in
  `FMLServerStartingEvent#getCommandDispatcher()`, `.harvestTool(ToolType.PICKAXE)` instead of
  `requiresCorrectToolForDrops()`, no `fireResistant()`.
- **1.16.x:** official mappings keep MCP class names (`net.minecraft.block.Block`,
  `net.minecraft.item.ItemGroup`, `net.minecraft.util.ResourceLocation`,
  `StringTextComponent`) with Mojang method names (`strength`, `makeIcon`); compiles for Java 8.
- **Before 1.20:** creative tabs are not a registry. Up to 1.19.2 a tab is a
  `new CreativeModeTab(label) { makeIcon(); fillItemList(...) }` subclass; 1.19.3-1.19.4
  register tabs in `CreativeModeTabEvent.Register` on the mod bus. Block properties start with
  `Properties.of(Material.STONE)`; before 1.19 text is `new TextComponent(...)`; on 1.17.x
  `RegistryObject` is in `net.minecraftforge.fmllegacy`.
- **Descriptor:** `src/main/resources/META-INF/mods.toml`; the main class has `@Mod(MOD_ID)`.
- **Registration:** `DeferredRegister.create(ForgeRegistries.BLOCKS, MOD_ID)` (and `ITEMS`),
  `DeferredRegister.create(Registries.CREATIVE_MODE_TAB, MOD_ID)`; `register(...)` returns a
  `RegistryObject` (`.get()` gives the value after registration). Register the
  `DeferredRegister`s on the mod event bus.
- **Mod event bus:** before 1.20.5 `FMLJavaModLoadingContext.get().getModEventBus()`; from
  1.20.5 the mod constructor receives `FMLJavaModLoadingContext context` and uses
  `context.getModEventBus()`; from 26.1 `context.getModBusGroup()`.
- **Game events:** before 26.1 `MinecraftForge.EVENT_BUS.addListener(...)`; from 26.1 each
  event has a static `BUS` (`RegisterCommandsEvent.BUS.addListener(...)`).
- **From 1.21.2** block and item properties need their registry ID:
  `.setId(BLOCKS.key("demo_block"))`, `.setId(ITEMS.key("demo_gem"))`.
- **Pitfalls:** calling `.get()` on a `RegistryObject` during static init crashes; use it in
  suppliers (`() -> new BlockItem(BLOCK_X.get(), ...)`). Missing `.setId` on 1.21.2+ fails at
  startup, not at compile time.
