package {{package}};

import net.minecraftforge.fml.common.Mod;

@Mod({{main_class}}.MOD_ID)
public class {{main_class}} {
    public static final String MOD_ID = "{{mod_id}}";

    public {{main_class}}() {
        {{main_class}}Content.register();
    }
}
