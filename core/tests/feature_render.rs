//! Phase 15.B: rendering generated files from `ummp-mod.toml`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use ummp_core::feature::render::{feature_era, feature_eras, render};
use ummp_core::feature::{validate, ModManifest};
use ummp_core::skeleton::ModLoader;

fn manifest(loader: ModLoader, mc: &str, features: &str) -> ModManifest {
    let text = format!(
        "loader = \"{loader}\"\nminecraft = \"{mc}\"\nmod_id = \"demo_widget\"\nname = \"Demo Widget\"\npackage = \"com.example.demowidget\"\nmain_class = \"DemoWidget\"\n{features}"
    );
    let m: ModManifest = toml::from_str(&text).unwrap();
    validate(&m).unwrap();
    m
}

/// `ALL` without the properties `era`'s Minecraft version does not have.
fn all_for(era: &ummp_core::feature::render::FeatureEra, text: &str) -> ModManifest {
    let mut m = manifest(era.loader, &era.min_mc, text);
    for f in &mut m.features {
        f.props.retain(|k, _| era.supports(k));
    }
    m
}

const ALL: &str = r##"
[[feature]]
kind = "command"
id = "demo_hello"
[feature.props]
permission = 2
reply = "Say \"hi\" \\ to {{everyone}}\nnow é"

[[feature]]
kind = "creative_tab"
id = "demo_tab"

[[feature]]
kind = "recipe"
id = "demo_shaped"
[feature.props]
kind = "shaped"
pattern = ["XX", "XS"]
result = "demo_gem"
count = 2
[feature.props.keys]
X = "demo_block"
S = "minecraft:stick"

[[feature]]
kind = "recipe"
id = "demo_shapeless"
[feature.props]
kind = "shapeless"
ingredients = ["minecraft:dirt", "demo_gem"]
result = "demo_block"

[[feature]]
kind = "item"
id = "demo_gem"
[feature.props]
name = "Demo \"Gem\""
stack_size = 1
durability = 250
rarity = "rare"
fire_resistant = true
color = "#40a0c0"

[[feature]]
kind = "block"
id = "demo_block"
[feature.props]
hardness = 3.0
light = 7
requires_tool = true
"##;

fn dump(files: &BTreeMap<PathBuf, Vec<u8>>) -> String {
    use sha2::Digest;
    use std::fmt::Write as _;
    let mut out = String::new();
    for (path, bytes) in files {
        let p = path.to_string_lossy().replace('\\', "/");
        let png = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("png"));
        match std::str::from_utf8(bytes) {
            Ok(text) if !png => {
                let _ = writeln!(out, "=== {p}\n{text}");
            }
            _ => {
                let _ = writeln!(
                    out,
                    "=== {p} (binary sha256 {:x})",
                    sha2::Sha256::digest(bytes)
                );
            }
        }
    }
    out
}

#[test]
fn golden_all_features_per_era() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/golden/features");
    let bless = std::env::var_os("UMMP_BLESS").is_some();
    assert!(feature_eras().len() >= 9);
    for era in feature_eras() {
        let m = all_for(era, ALL);
        let got = dump(&render(&m).unwrap_or_else(|e| panic!("{}: {e}", era.id)));
        let path = dir.join(format!("{}.txt", era.id));
        if bless {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&path, &got).unwrap();
        }
        let want = std::fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("missing golden {}; run with UMMP_BLESS=1", path.display()));
        assert_eq!(got, want, "golden mismatch for {}", era.id);
    }
}

#[test]
fn hostile_text_stays_text() {
    for era in feature_eras() {
        let files = render(&all_for(era, ALL)).unwrap();
        let java = String::from_utf8(
            files[&PathBuf::from("src/main/java/com/example/demowidget/DemoWidgetContent.java")]
                .clone(),
        )
        .unwrap();
        assert!(
            java.contains(r#""Say \"hi\" \\ to {{everyone}}\nnow \u00e9""#),
            "{}:\n{java}",
            era.id
        );
        let a = "src/main/resources/assets/demo_widget/lang";
        if let Some(lang) = files.get(&PathBuf::from(format!("{a}/en_us.json"))) {
            let lang: serde_json::Value = serde_json::from_slice(lang).unwrap();
            assert_eq!(lang["item.demo_widget.demo_gem"], "Demo \"Gem\"");
        } else {
            let lang = String::from_utf8(files[&PathBuf::from(format!("{a}/en_us.lang"))].clone());
            assert!(lang
                .unwrap()
                .contains("item.demo_widget.demo_gem.name=Demo \"Gem\""));
        }
    }
}

#[test]
fn empty_manifest_renders_only_content_and_lang() {
    for era in feature_eras() {
        let files = render(&manifest(era.loader, &era.min_mc, "")).unwrap();
        let paths: Vec<String> = files
            .keys()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .collect();
        // 1.12 keeps `.lang` files (Phase 15.G).
        let ext = if era.id == "forge-1.12" {
            "lang"
        } else {
            "json"
        };
        assert_eq!(
            paths,
            [
                "src/main/java/com/example/demowidget/DemoWidgetContent.java".to_string(),
                format!("src/main/resources/assets/demo_widget/lang/en_us.{ext}"),
            ],
            "{}",
            era.id
        );
        let raw = String::from_utf8(files[&PathBuf::from(&paths[1])].clone()).unwrap();
        if ext == "lang" {
            assert!(raw.contains("demo_widget.name=Demo Widget"), "{raw}");
        } else {
            let lang: serde_json::Value = serde_json::from_str(&raw).unwrap();
            assert_eq!(lang["demo_widget.name"], "Demo Widget");
        }
    }
}

#[test]
fn no_placeholder_left() {
    let plain = ALL.replace("{{everyone}}", "everyone");
    for era in feature_eras() {
        for (path, bytes) in render(&all_for(era, &plain)).unwrap() {
            if let Ok(text) = String::from_utf8(bytes) {
                assert!(
                    !text.contains("{{"),
                    "{}: {} has a placeholder",
                    era.id,
                    path.display()
                );
            }
        }
    }
}

#[test]
fn layout_switches_by_minecraft_version() {
    let has = |mc: &str, p: &str| {
        render(&manifest(ModLoader::Fabric, mc, ALL))
            .unwrap()
            .contains_key(&PathBuf::from(p))
    };
    let text = |mc: &str, p: &str| {
        String::from_utf8(
            render(&manifest(ModLoader::Fabric, mc, ALL)).unwrap()[&PathBuf::from(p)].clone(),
        )
        .unwrap()
    };
    assert!(has(
        "1.20.4",
        "src/main/resources/data/demo_widget/recipes/demo_shaped.json"
    ));
    assert!(has(
        "1.20.4",
        "src/main/resources/data/demo_widget/loot_tables/blocks/demo_block.json"
    ));
    assert!(has(
        "1.20.4",
        "src/main/resources/data/minecraft/tags/blocks/mineable/pickaxe.json"
    ));
    assert!(text(
        "1.20.4",
        "src/main/resources/data/demo_widget/recipes/demo_shaped.json"
    )
    .contains("\"item\": \"demo_widget:demo_gem\""));
    assert!(text(
        "1.20.6",
        "src/main/resources/data/demo_widget/recipes/demo_shaped.json"
    )
    .contains("\"id\": \"demo_widget:demo_gem\""));
    assert!(has(
        "1.21.1",
        "src/main/resources/data/demo_widget/recipe/demo_shaped.json"
    ));
    assert!(has(
        "1.21.1",
        "src/main/resources/data/demo_widget/loot_table/blocks/demo_block.json"
    ));
    assert!(has(
        "1.21.1",
        "src/main/resources/data/minecraft/tags/block/mineable/pickaxe.json"
    ));
    assert!(!has(
        "1.21.1",
        "src/main/resources/assets/demo_widget/items/demo_gem.json"
    ));
    assert!(text(
        "1.21.1",
        "src/main/resources/data/demo_widget/recipe/demo_shapeless.json"
    )
    .contains("{\n      \"item\": \"minecraft:dirt\"\n    }"));
    assert!(text(
        "1.21.4",
        "src/main/resources/data/demo_widget/recipe/demo_shapeless.json"
    )
    .contains("\"minecraft:dirt\""));
    assert!(!text(
        "1.21.4",
        "src/main/resources/data/demo_widget/recipe/demo_shapeless.json"
    )
    .contains("\"item\": \"minecraft:dirt\""));
    assert!(has(
        "1.21.4",
        "src/main/resources/assets/demo_widget/items/demo_gem.json"
    ));
    assert!(has(
        "1.21.4",
        "src/main/resources/assets/demo_widget/items/demo_block.json"
    ));
}

#[test]
fn live_tab_lists_every_block_and_item() {
    let files = render(&manifest(ModLoader::NeoForge, "1.21.1", ALL)).unwrap();
    let java = String::from_utf8(
        files[&PathBuf::from("src/main/java/com/example/demowidget/DemoWidgetContent.java")]
            .clone(),
    )
    .unwrap();
    assert!(
        java.contains("output.accept(BLOCK_ITEM_DEMO_BLOCK.get());"),
        "{java}"
    );
    assert!(
        java.contains("output.accept(ITEM_DEMO_GEM.get());"),
        "{java}"
    );
}

#[test]
fn unsupported_versions_refused() {
    assert!(feature_era(ModLoader::NeoForge, "1.20.2").is_err());
    assert!(feature_era(ModLoader::Fabric, "1.14.3").is_err());
    assert_eq!(
        feature_era(ModLoader::Fabric, "1.15.2").unwrap().id,
        "fabric-1.14"
    );
    assert_eq!(
        feature_era(ModLoader::Forge, "1.15.2").unwrap().id,
        "forge-1.14"
    );
    for (mc, id) in [
        ("1.16.5", "fabric-1.16"),
        ("1.18.2", "fabric-1.16"),
        ("1.19.2", "fabric-1.19"),
        ("1.19.3", "fabric-1.19.3"),
        ("1.19.4", "fabric-1.19.4"),
    ] {
        assert_eq!(feature_era(ModLoader::Fabric, mc).unwrap().id, id, "{mc}");
    }
    for (mc, id) in [
        ("1.16.5", "forge-1.16"),
        ("1.17.1", "forge-1.17"),
        ("1.18.2", "forge-1.18"),
        ("1.19.2", "forge-1.19"),
        ("1.19.3", "forge-1.19.3"),
        ("1.19.4", "forge-1.19.4"),
    ] {
        assert_eq!(feature_era(ModLoader::Forge, mc).unwrap().id, id, "{mc}");
    }
    assert_eq!(
        feature_era(ModLoader::Forge, "1.21.4").unwrap().id,
        "forge-1.21.2"
    );
}

/// Phase 15.G: properties a Minecraft version does not have are refused by name; the rest
/// still render, with the version's own method names.
#[test]
fn properties_missing_on_old_versions_are_refused_by_name() {
    let content = |m: &ModManifest| {
        let files = render(m).unwrap();
        let (_, body) = files
            .iter()
            .find(|(p, _)| p.to_string_lossy().ends_with("Content.java"))
            .unwrap();
        String::from_utf8(body.clone()).unwrap()
    };
    let block = |props: &str| {
        format!("[[feature]]\nkind = \"block\"\nid = \"demo_block\"\n[feature.props]\n{props}\n")
    };
    let e = render(&manifest(
        ModLoader::Fabric,
        "1.15.2",
        &block("requires_tool = true"),
    ))
    .unwrap_err()
    .to_string();
    assert!(e.contains("requires_tool") && e.contains("1.15.2"), "{e}");
    let item =
        "[[feature]]\nkind = \"item\"\nid = \"demo_gem\"\n[feature.props]\nfire_resistant = true\n";
    let e = render(&manifest(ModLoader::Forge, "1.15.2", item))
        .unwrap_err()
        .to_string();
    assert!(e.contains("fire_resistant"), "{e}");

    let lit = content(&manifest(ModLoader::Fabric, "1.15.2", &block("light = 7")));
    // Mojang's lightLevel(int) is protected on 1.14-1.15; Fabric API's settings builder is not.
    assert!(
        lit.contains("FabricBlockSettings.of(Material.STONE).strength(1.5F, 6.0F).lightLevel(7)"),
        "{lit}"
    );
    // Forge 1.14-1.15 has its own harvest-tool property.
    let tool = content(&manifest(
        ModLoader::Forge,
        "1.15.2",
        &block("requires_tool = true"),
    ));
    assert!(tool.contains(".harvestTool(ToolType.PICKAXE)"), "{tool}");
    assert!(feature_era(ModLoader::Fabric, "1.15.2")
        .unwrap()
        .supports("light"));
    assert!(!feature_era(ModLoader::Fabric, "1.15.2")
        .unwrap()
        .supports("requires_tool"));
    assert!(feature_era(ModLoader::Fabric, "1.21.1")
        .unwrap()
        .supports("fire_resistant"));
}

/// Phase 15.G: Minecraft 1.12.2 has no data packs: `.lang` files, recipes under `assets/`,
/// plural texture folders, the `normal` blockstate variant, and no loot tables or tags.
#[test]
fn minecraft_1_12_uses_the_old_resource_layout() {
    let era = feature_era(ModLoader::Forge, "1.12.2").unwrap();
    assert_eq!(era.id, "forge-1.12");
    let files = render(&all_for(era, ALL)).unwrap();
    let paths: Vec<String> = files
        .keys()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .collect();
    let a = "src/main/resources/assets/demo_widget";
    for want in [
        format!("{a}/lang/en_us.lang"),
        format!("{a}/recipes/demo_shaped.json"),
        format!("{a}/textures/blocks/demo_block.png"),
        format!("{a}/textures/items/demo_gem.png"),
        format!("{a}/blockstates/demo_block.json"),
    ] {
        assert!(paths.contains(&want), "missing {want} in {paths:#?}");
    }
    assert!(
        !paths
            .iter()
            .any(|p| p.contains("/data/") || p.contains("/lang/en_us.json")),
        "no data packs or JSON lang on 1.12: {paths:#?}"
    );
    let text = |p: &str| String::from_utf8(files[&PathBuf::from(p)].clone()).unwrap();
    let lang = text(&format!("{a}/lang/en_us.lang"));
    assert!(lang.contains("tile.demo_widget.demo_block.name="), "{lang}");
    assert!(
        lang.contains("item.demo_widget.demo_gem.name=Demo \"Gem\""),
        "{lang}"
    );
    assert!(lang.contains("itemGroup.demo_widget.demo_tab="), "{lang}");
    let state: serde_json::Value =
        serde_json::from_str(&text(&format!("{a}/blockstates/demo_block.json"))).unwrap();
    assert_eq!(
        state["variants"]["normal"]["model"],
        "demo_widget:demo_block"
    );
    let java = text("src/main/java/com/example/demowidget/DemoWidgetContent.java");
    assert!(java.contains("registerServerCommand"), "{java}");
    assert!(
        java.contains("getRequiredPermissionLevel() {\n                return 2;"),
        "{java}"
    );
    assert!(java.contains("setHarvestLevel(\"pickaxe\", 0);"), "{java}");
    assert!(!era.supports("fire_resistant"));
}
