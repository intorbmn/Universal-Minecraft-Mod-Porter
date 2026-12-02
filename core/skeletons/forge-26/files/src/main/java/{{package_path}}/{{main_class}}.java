package {{package}};

import net.minecraftforge.fml.common.Mod;
import net.minecraftforge.fml.javafmlmod.FMLJavaModLoadingContext;

@Mod({{main_class}}.MOD_ID)
public class {{main_class}} {
    public static final String MOD_ID = "{{mod_id}}";

    public {{main_class}}(FMLJavaModLoadingContext context) {
        {{main_class}}Content.register(context);
    }
}
