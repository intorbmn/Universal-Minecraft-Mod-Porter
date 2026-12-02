//! New mod projects (Phase 15.A): spec validation and the planned file set.

use ummp_core::create_mod::{
    fallback_versions, main_class_name, plan_mod, CreateError, ModSpec, ResolvedVersions,
    VersionSource,
};
use ummp_core::skeleton::{era_for, skeleton_files, ModLoader};

fn spec(loader: ModLoader, mc: &str) -> ModSpec {
    ModSpec {
        loader,
        minecraft: mc.into(),
        mod_id: "demo_widget".into(),
        name: "Demo Widget".into(),
        package: "com.example.demowidget".into(),
    }
}

fn online(loader: &str, api: Option<&str>) -> ResolvedVersions {
    ResolvedVersions {
        loader: loader.into(),
        api: api.map(str::to_string),
        source: VersionSource::Online,
    }
}

#[test]
fn valid_spec_passes() {
    let era = spec(ModLoader::Fabric, "1.21.1").validate().unwrap();
    assert_eq!(era.id, "fabric-1.20.5");
}

#[test]
fn mod_id_rules() {
    for bad in [
        "Demo",
        "1demo",
        "a",
        "demo-widget",
        "demo widget",
        &"a".repeat(65),
    ] {
        let mut s = spec(ModLoader::Forge, "1.20.1");
        s.mod_id = bad.to_string();
        assert!(
            matches!(s.validate(), Err(CreateError::InvalidModId(_))),
            "{bad} accepted"
        );
    }
    let mut ok = spec(ModLoader::Forge, "1.20.1");
    ok.mod_id = format!("d{}", "a".repeat(63));
    assert!(ok.validate().is_ok());
}

#[test]
fn package_rules_and_java_keywords() {
    for bad in [
        "com.example.class",
        "Com.example",
        "com..example",
        "com.example.",
        "1com",
        "",
    ] {
        let mut s = spec(ModLoader::NeoForge, "1.21.1");
        s.package = bad.to_string();
        assert!(
            matches!(s.validate(), Err(CreateError::InvalidPackage(_))),
            "{bad:?} accepted"
        );
    }
}

#[test]
fn name_rules() {
    for bad in ["", "   ", "Say \"hi\"", "back\\slash", "line\nbreak"] {
        let mut s = spec(ModLoader::Fabric, "1.20.1");
        s.name = bad.to_string();
        assert!(
            matches!(s.validate(), Err(CreateError::InvalidName(_))),
            "{bad:?} accepted"
        );
    }
}

#[test]
fn unsupported_versions_refused() {
    for (loader, mc) in [
        (ModLoader::Forge, "1.19.4"),
        (ModLoader::Fabric, "1.11.2"),
        (ModLoader::NeoForge, "1.20.1"),
        (ModLoader::Fabric, "not-a-version"),
    ] {
        assert!(
            matches!(
                spec(loader, mc).validate(),
                Err(CreateError::Unsupported { .. })
            ),
            "{loader} {mc} accepted"
        );
    }
}

#[test]
fn main_class_name_is_a_java_class() {
    assert_eq!(main_class_name("Demo Widget", "demo_widget"), "DemoWidget");
    assert_eq!(
        main_class_name("demo-widget 2", "demo_widget"),
        "DemoWidget2"
    );
    assert_eq!(main_class_name("2 Fast", "fast"), "Mod2Fast");
    assert_eq!(main_class_name("!!!", "demo_widget"), "DemoWidget");
}

#[test]
fn plan_contains_every_skeleton_file_and_no_placeholders() {
    let s = spec(ModLoader::Fabric, "1.21.1");
    let set = plan_mod(&s, &online("0.16.9", Some("0.102.0+1.21.1"))).unwrap();
    let era = era_for(ModLoader::Fabric, "1.21.1").unwrap();
    assert_eq!(
        set.edits.len() + set.creates.len(),
        // + content class, lang file and ummp-mod.toml (Phase 15.B)
        skeleton_files(era).len() + 3
    );
    let main = set
        .edits
        .iter()
        .find(|e| e.path.ends_with("com/example/demowidget/DemoWidget.java"))
        .expect("main class at the package path");
    assert!(main.updated.contains("class DemoWidget"));
    for e in &set.edits {
        assert!(!e.updated.contains("{{"), "{}", e.path.display());
        assert!(e.original.is_empty());
    }
    let props = set
        .edits
        .iter()
        .find(|e| e.path.ends_with("gradle.properties"))
        .unwrap();
    assert!(props.updated.contains("fabric_version=0.102.0+1.21.1"));
    assert!(props.updated.contains("loader_version=0.16.9"));
    assert!(set
        .creates
        .iter()
        .any(|c| c.path.ends_with("gradle-wrapper.jar") && c.bytes.starts_with(b"PK")));
}

#[test]
fn fabric_without_api_version_is_refused() {
    let err = plan_mod(&spec(ModLoader::Fabric, "1.21.1"), &online("0.16.9", None)).unwrap_err();
    assert!(matches!(err, CreateError::NoVersions { .. }), "{err}");
}

#[test]
fn fallback_reports_table_date() {
    let v = fallback_versions(ModLoader::Forge, "1.20.1").unwrap();
    assert_eq!(v.loader, "47.3.0");
    assert!(
        matches!(v.source, VersionSource::Fallback { ref table_date } if table_date == "2026-12-02")
    );
    assert!(fallback_versions(ModLoader::Forge, "26.3").is_none());
}

#[test]
fn unusable_version_strings_are_refused() {
    let s = spec(ModLoader::Forge, "1.20.1");
    for bad in ["", "1.0\norg.gradle.jvmargs=-Xmx1g", "47.3.0 "] {
        assert!(
            plan_mod(&s, &online(bad, None)).is_err(),
            "accepted {bad:?}"
        );
    }
    let f = spec(ModLoader::Fabric, "1.21.1");
    assert!(plan_mod(&f, &online("0.16.5", Some(""))).is_err());
    assert!(plan_mod(&f, &online("0.16.5", Some("0.102.0+1.21.1"))).is_ok());
}

#[test]
fn new_mod_has_manifest_and_content_class() {
    use sha2::Digest;
    use std::collections::BTreeSet;
    for (loader, mc, api) in [
        (ModLoader::Forge, "1.20.1", None),
        (ModLoader::Forge, "1.21.1", None),
        (ModLoader::Forge, "26.1", None),
        (ModLoader::NeoForge, "1.20.4", None),
        (ModLoader::NeoForge, "1.21.1", None),
        (ModLoader::Fabric, "1.21.1", Some("0.102.0+1.21.1")),
        (ModLoader::Fabric, "26.1", Some("0.145.1+26.1")),
    ] {
        let set = plan_mod(&spec(loader, mc), &online("1.0.0", api)).unwrap();
        let text = |p: &str| {
            set.edits
                .iter()
                .find(|e| e.path.to_string_lossy().replace('\\', "/") == p)
                .map_or_else(|| panic!("{loader} {mc}: no {p}"), |e| e.updated.clone())
        };
        let manifest: ummp_core::feature::ModManifest =
            toml::from_str(&text("ummp-mod.toml")).unwrap();
        assert!(manifest.features.is_empty());
        assert_eq!(manifest.main_class, "DemoWidget");
        let content = "src/main/java/com/example/demowidget/DemoWidgetContent.java";
        let lang = "src/main/resources/assets/demo_widget/lang/en_us.json";
        assert_eq!(
            manifest.generated.keys().collect::<Vec<_>>(),
            [content, lang],
            "{loader} {mc}"
        );
        for (path, hash) in &manifest.generated {
            assert_eq!(
                &format!("{:x}", sha2::Sha256::digest(text(path).as_bytes())),
                hash
            );
        }
        let main = text("src/main/java/com/example/demowidget/DemoWidget.java");
        assert!(
            main.contains("DemoWidgetContent.register("),
            "{loader} {mc}:\n{main}"
        );
        assert!(!main.contains("ummp:registrations"));
        let paths: Vec<_> = set
            .edits
            .iter()
            .map(|e| e.path.clone())
            .chain(set.creates.iter().map(|c| c.path.clone()))
            .collect();
        assert_eq!(
            paths.len(),
            paths.iter().collect::<BTreeSet<_>>().len(),
            "duplicate paths"
        );
    }
}
