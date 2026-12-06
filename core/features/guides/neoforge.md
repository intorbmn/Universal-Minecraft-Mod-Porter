## NeoForge specifics

- **Descriptor:** `src/main/resources/META-INF/neoforge.mods.toml`; the main class has
  `@Mod(MOD_ID)` and its constructor receives `IEventBus modEventBus`.
- **Registration:** `DeferredRegister.Blocks BLOCKS = DeferredRegister.createBlocks(MOD_ID)`,
  `DeferredRegister.Items ITEMS = DeferredRegister.createItems(MOD_ID)`, and
  `DeferredRegister.create(Registries.CREATIVE_MODE_TAB, MOD_ID)` for tabs. Use
  `registerSimpleBlock`, `registerSimpleBlockItem` and `registerSimpleItem`; they set the
  registry ID on 1.21.2+ for you. Register each `DeferredRegister` on `modEventBus`.
- **Properties:** before 1.21.10 pass a properties object
  (`BlockBehaviour.Properties.of().strength(...)`); from 1.21.10 pass a function
  (`p -> p.strength(...)`).
- **Game events:** `NeoForge.EVENT_BUS.addListener(...)` (for example `RegisterCommandsEvent`).
- **Build:** ModDevGradle (`net.neoforged.moddev`); run `sh gradlew build`.
- **Pitfalls:** do not mix Forge (`net.minecraftforge`) imports into a NeoForge mod; use
  `DeferredBlock`/`DeferredItem` (`.get()` after registration).
