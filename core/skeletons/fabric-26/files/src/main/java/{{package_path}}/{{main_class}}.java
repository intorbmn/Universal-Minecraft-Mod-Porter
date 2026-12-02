package {{package}};

import net.fabricmc.api.ModInitializer;

public class {{main_class}} implements ModInitializer {
    public static final String MOD_ID = "{{mod_id}}";

    @Override
    public void onInitialize() {
        {{main_class}}Content.register();
    }
}
