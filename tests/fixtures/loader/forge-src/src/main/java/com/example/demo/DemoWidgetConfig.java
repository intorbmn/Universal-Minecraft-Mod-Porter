package com.example.demo;

import net.minecraftforge.api.distmarker.Dist;
import net.minecraftforge.api.distmarker.OnlyIn;
import net.minecraftforge.common.ForgeConfigSpec;
import net.minecraftforge.eventbus.api.Cancelable;
import net.minecraftforge.eventbus.api.Event;
import net.minecraftforge.fml.ModLoadingContext;
import net.minecraftforge.fml.config.ModConfig;
import net.minecraftforge.fml.event.lifecycle.FMLClientSetupEvent;
import net.minecraftforge.fml.event.lifecycle.FMLCommonSetupEvent;
import net.minecraftforge.fml.loading.FMLEnvironment;
import net.minecraftforge.fml.loading.FMLPaths;

public class DemoWidgetConfig {
    public static final ForgeConfigSpec SPEC = new ForgeConfigSpec.Builder().build();

    public static void register() {
        ModLoadingContext.get().registerConfig(ModConfig.Type.CLIENT, SPEC);
        if (FMLEnvironment.dist == Dist.CLIENT) {
            FMLPaths.CONFIGDIR.get();
        }
    }

    @OnlyIn(Dist.CLIENT)
    static void clientSetup(FMLClientSetupEvent event) {}

    static void commonSetup(FMLCommonSetupEvent event) {}

    @Cancelable
    public static class DemoGadgetEvent extends Event {}
}
