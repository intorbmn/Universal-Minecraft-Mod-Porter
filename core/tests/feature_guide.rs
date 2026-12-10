//! Phase 15.H: knowledge guides for coding agents match what CI builds.

use std::path::PathBuf;
use ummp_core::feature::guide::{example_manifest, mod_guide};
use ummp_core::feature::render::{content_path, feature_eras, render};
use ummp_core::skeleton::{era_for, ModLoader};

#[test]
fn guide_matches_rendered_example_per_era() {
    for era in feature_eras() {
        let mc = &era.min_mc;
        let guide = mod_guide(era.loader, mc).unwrap_or_else(|e| panic!("{}: {e}", era.id));
        let java = era_for(era.loader, mc).unwrap().java;
        assert!(
            guide.contains(&format!("Java {java}")),
            "{}: no Java {java}",
            era.id
        );
        let m = example_manifest(era.loader, mc);
        let files = render(&m).unwrap();
        let content = String::from_utf8(files[&PathBuf::from(content_path(&m))].clone()).unwrap();
        assert!(
            guide.contains(&content),
            "{}: example content class differs from render",
            era.id
        );
        let older = mc.starts_with("1.1") && !mc.starts_with("1.1.");
        let recipe_dir = if mc.starts_with("1.20") || older {
            "/recipes/"
        } else {
            "/recipe/"
        };
        assert!(guide.contains(recipe_dir), "{}: no {recipe_dir}", era.id);
        for loader_word in ["ummp_feature", "ummp-mod.toml", "Content"] {
            assert!(
                guide.contains(loader_word),
                "{}: missing {loader_word}",
                era.id
            );
        }
    }
}

#[test]
fn guide_is_loader_specific() {
    assert!(mod_guide(ModLoader::NeoForge, "1.21.1")
        .unwrap()
        .contains("DeferredRegister.Blocks"));
    assert!(mod_guide(ModLoader::Fabric, "1.21.1")
        .unwrap()
        .contains("fabric.mod.json"));
    assert!(mod_guide(ModLoader::Forge, "1.20.1")
        .unwrap()
        .contains("mods.toml"));
}

#[test]
fn guide_refuses_unsupported_versions() {
    let e = mod_guide(ModLoader::NeoForge, "1.20.2")
        .unwrap_err()
        .to_string();
    assert!(e.contains("1.20.4"), "{e}");
    assert!(mod_guide(ModLoader::Fabric, "1.15.2").is_err());
    // Phase 15.G: 1.16.5 is supported and states its Java 8 target.
    assert!(mod_guide(ModLoader::Fabric, "1.16.5")
        .unwrap()
        .contains("compile for **Java 8**"));
}
