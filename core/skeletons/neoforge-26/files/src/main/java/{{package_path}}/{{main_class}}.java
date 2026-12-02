package {{package}};

import net.neoforged.bus.api.IEventBus;
import net.neoforged.fml.common.Mod;

@Mod({{main_class}}.MOD_ID)
public class {{main_class}} {
    public static final String MOD_ID = "{{mod_id}}";

    public {{main_class}}(IEventBus modEventBus) {
        {{main_class}}Content.register(modEventBus);
    }
}
