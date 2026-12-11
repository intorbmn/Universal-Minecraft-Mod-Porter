package {{package}};

import net.minecraftforge.fml.common.Mod;
import net.minecraftforge.fml.common.event.FMLServerStartingEvent;

@Mod(modid = {{main_class}}.MOD_ID, name = "{{mod_name}}", version = "0.1.0", acceptedMinecraftVersions = "[1.12.2]")
public class {{main_class}} {
    public static final String MOD_ID = "{{mod_id}}";

    public {{main_class}}() {
        {{main_class}}Content.register();
    }

    @Mod.EventHandler
    public void serverStarting(FMLServerStartingEvent event) {
        {{main_class}}Content.registerCommands(event);
    }
}
