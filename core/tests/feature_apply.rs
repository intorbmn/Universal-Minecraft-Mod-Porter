//! Phase 15.B: adding, changing and removing features on a real project.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use ummp_core::app::snapshots::default_snapshots;
use ummp_core::app::{AppServices, CreateModRequest, FeatureChange, FeatureRequest, Settings};
use ummp_core::create_mod::ModSpec;
use ummp_core::feature::{Feature, FeatureKind};
use ummp_core::skeleton::ModLoader;

fn new_mod(dir: &Path) -> (AppServices, PathBuf) {
    let services = AppServices::open(Settings::new(dir.join("data"))).unwrap();
    let out = dir.join("mod");
    let lookup =
        |_: ModLoader, _: &str| Ok(("0.16.9".to_string(), Some("0.102.0+1.21.1".to_string())));
    services
        .create_mod(
            CreateModRequest {
                spec: ModSpec {
                    loader: ModLoader::Fabric,
                    minecraft: "1.21.1".into(),
                    mod_id: "demo_widget".into(),
                    name: "Demo Widget".into(),
                    package: "com.example.demowidget".into(),
                },
                output: Some(out.clone()),
                offline: false,
                dry_run: false,
            },
            &lookup,
        )
        .unwrap();
    (services, out)
}

fn feature(kind: FeatureKind, id: &str, props: &str) -> Feature {
    Feature {
        kind,
        id: id.into(),
        props: toml::from_str(props).unwrap(),
    }
}

fn add(s: &AppServices, root: &Path, f: Feature, force: bool) -> Result<(), String> {
    s.feature_apply(FeatureRequest {
        project: root.into(),
        change: FeatureChange::Add(f),
        force,
        dry_run: false,
    })
    .map(|_| ())
    .map_err(|e| e.to_string())
}

fn remove(
    s: &AppServices,
    root: &Path,
    kind: FeatureKind,
    id: &str,
    force: bool,
) -> Result<(), String> {
    s.feature_apply(FeatureRequest {
        project: root.into(),
        change: FeatureChange::Remove {
            kind,
            id: id.into(),
        },
        force,
        dry_run: false,
    })
    .map(|_| ())
    .map_err(|e| e.to_string())
}

fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, root, out);
            } else {
                out.insert(
                    p.strip_prefix(root).unwrap().to_path_buf(),
                    std::fs::read(&p).unwrap(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

const CONTENT: &str = "src/main/java/com/example/demowidget/DemoWidgetContent.java";
const GEM_TEXTURE: &str = "src/main/resources/assets/demo_widget/textures/item/demo_gem.png";
const GEM_MODEL: &str = "src/main/resources/assets/demo_widget/models/item/demo_gem.json";

#[test]
fn add_then_remove_is_byte_identical() {
    let dir = tempfile::tempdir().unwrap();
    let (s, root) = new_mod(dir.path());
    let before = tree(&root);
    add(
        &s,
        &root,
        feature(FeatureKind::Item, "demo_gem", "rarity = \"epic\""),
        false,
    )
    .unwrap();
    assert!(root.join(GEM_TEXTURE).is_file());
    assert!(std::fs::read_to_string(root.join(CONTENT))
        .unwrap()
        .contains("ITEM_DEMO_GEM"));
    remove(&s, &root, FeatureKind::Item, "demo_gem", false).unwrap();
    assert_eq!(tree(&root), before);
    assert!(
        !default_snapshots(&root).exists(),
        "no snapshot folder left beside the mod"
    );
}

#[test]
fn hand_edit_refused_then_forced() {
    let dir = tempfile::tempdir().unwrap();
    let (s, root) = new_mod(dir.path());
    add(&s, &root, feature(FeatureKind::Item, "demo_gem", ""), false).unwrap();
    let edited = std::fs::read_to_string(root.join(CONTENT)).unwrap() + "// my change\n";
    std::fs::write(root.join(CONTENT), &edited).unwrap();
    let before = tree(&root);
    let err = add(
        &s,
        &root,
        feature(FeatureKind::Block, "demo_block", ""),
        false,
    )
    .unwrap_err();
    assert!(
        err.contains("DemoWidgetContent.java") && err.contains("--force"),
        "{err}"
    );
    assert_eq!(tree(&root), before, "nothing written");
    add(
        &s,
        &root,
        feature(FeatureKind::Block, "demo_block", ""),
        true,
    )
    .unwrap();
    assert!(!std::fs::read_to_string(root.join(CONTENT))
        .unwrap()
        .contains("// my change"));
}

#[test]
fn hand_edit_on_deleted_file_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (s, root) = new_mod(dir.path());
    add(&s, &root, feature(FeatureKind::Item, "demo_gem", ""), false).unwrap();
    std::fs::write(
        root.join(GEM_MODEL),
        "{\"parent\": \"minecraft:item/handheld\"}\n",
    )
    .unwrap();
    let err = remove(&s, &root, FeatureKind::Item, "demo_gem", false).unwrap_err();
    assert!(err.contains("demo_gem.json"), "{err}");
    assert!(root.join(GEM_MODEL).is_file());
    remove(&s, &root, FeatureKind::Item, "demo_gem", true).unwrap();
    assert!(!root.join(GEM_MODEL).exists());
}

#[test]
fn missing_generated_file_recreated() {
    let dir = tempfile::tempdir().unwrap();
    let (s, root) = new_mod(dir.path());
    add(&s, &root, feature(FeatureKind::Item, "demo_gem", ""), false).unwrap();
    std::fs::remove_file(root.join(GEM_TEXTURE)).unwrap();
    s.feature_apply(FeatureRequest {
        project: root.clone(),
        change: FeatureChange::Set {
            kind: FeatureKind::Item,
            id: "demo_gem".into(),
            props: toml::from_str("rarity = \"rare\"").unwrap(),
            unset: Vec::new(),
        },
        force: false,
        dry_run: false,
    })
    .unwrap();
    assert!(root.join(GEM_TEXTURE).is_file());
    assert!(std::fs::read_to_string(root.join(CONTENT))
        .unwrap()
        .contains("Rarity.RARE"));
}

#[test]
fn remove_with_dependants_refused_nothing_written() {
    let dir = tempfile::tempdir().unwrap();
    let (s, root) = new_mod(dir.path());
    add(&s, &root, feature(FeatureKind::Item, "demo_gem", ""), false).unwrap();
    add(
        &s,
        &root,
        feature(
            FeatureKind::Recipe,
            "gem_from_dirt",
            "kind = \"shapeless\"\ningredients = [\"minecraft:dirt\"]\nresult = \"demo_gem\"",
        ),
        false,
    )
    .unwrap();
    let before = tree(&root);
    let err = remove(&s, &root, FeatureKind::Item, "demo_gem", true).unwrap_err();
    assert!(err.contains("recipe gem_from_dirt"), "{err}");
    assert_eq!(tree(&root), before);
}

#[test]
fn set_cannot_change_id_and_unknown_feature_fails() {
    let dir = tempfile::tempdir().unwrap();
    let (s, root) = new_mod(dir.path());
    add(&s, &root, feature(FeatureKind::Item, "demo_gem", ""), false).unwrap();
    let set = |id: &str, props: &str| {
        s.feature_apply(FeatureRequest {
            project: root.clone(),
            change: FeatureChange::Set {
                kind: FeatureKind::Item,
                id: id.into(),
                props: toml::from_str(props).unwrap(),
                unset: Vec::new(),
            },
            force: false,
            dry_run: false,
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
    };
    assert!(set("demo_gem", "id = \"other\"")
        .unwrap_err()
        .contains("id"));
    assert!(set("missing", "rarity = \"rare\"")
        .unwrap_err()
        .contains("missing"));
    assert!(
        add(&s, &root, feature(FeatureKind::Item, "demo_gem", ""), false)
            .unwrap_err()
            .contains("demo_gem")
    );
}

#[test]
fn invalid_manifest_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (s, root) = new_mod(dir.path());
    add(
        &s,
        &root,
        feature(FeatureKind::Block, "demo_block", ""),
        false,
    )
    .unwrap();
    let m = root.join("ummp-mod.toml");
    let text = std::fs::read_to_string(&m).unwrap().replace(
        "id = \"demo_block\"",
        "id = \"demo_block\"\n\n[feature.props]\nlight = 99",
    );
    std::fs::write(&m, text).unwrap();
    let before = tree(&root);
    let err = add(&s, &root, feature(FeatureKind::Item, "demo_gem", ""), false).unwrap_err();
    assert!(err.contains("demo_block") && err.contains("light"), "{err}");
    assert_eq!(tree(&root), before);
    assert!(s.feature_list(&root).is_err());
}

#[test]
fn user_files_never_touched() {
    let dir = tempfile::tempdir().unwrap();
    let (s, root) = new_mod(dir.path());
    let mine = root.join("src/main/java/com/example/demowidget/Mine.java");
    std::fs::write(&mine, "class Mine {}\n").unwrap();
    // A user file sitting where a generated file would go is not overwritten silently.
    std::fs::create_dir_all(root.join(GEM_TEXTURE).parent().unwrap()).unwrap();
    std::fs::write(root.join(GEM_TEXTURE), b"my art").unwrap();
    let err = add(&s, &root, feature(FeatureKind::Item, "demo_gem", ""), false).unwrap_err();
    assert!(err.contains("demo_gem.png"), "{err}");
    assert_eq!(std::fs::read(root.join(GEM_TEXTURE)).unwrap(), b"my art");
    add(
        &s,
        &root,
        feature(FeatureKind::Block, "demo_block", ""),
        false,
    )
    .unwrap();
    remove(&s, &root, FeatureKind::Block, "demo_block", false).unwrap();
    assert_eq!(std::fs::read_to_string(&mine).unwrap(), "class Mine {}\n");
}

#[test]
fn list_shows_features_with_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let (s, root) = new_mod(dir.path());
    add(&s, &root, feature(FeatureKind::Item, "demo_gem", ""), false).unwrap();
    let view = s.feature_list(&root).unwrap();
    assert_eq!(view.features.len(), 1);
    assert_eq!(view.features[0].props["stack_size"].as_integer(), Some(64));
}

#[test]
fn not_a_feature_mod_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let s = AppServices::open(Settings::new(dir.path().join("data"))).unwrap();
    let err = add(
        &s,
        dir.path(),
        feature(FeatureKind::Item, "demo_gem", ""),
        false,
    )
    .unwrap_err();
    assert!(err.contains("ummp new"), "{err}");
}

#[test]
fn dry_run_writes_nothing_and_lists_files() {
    let dir = tempfile::tempdir().unwrap();
    let (s, root) = new_mod(dir.path());
    let before = tree(&root);
    let view = s
        .feature_apply(FeatureRequest {
            project: root.clone(),
            change: FeatureChange::Add(feature(FeatureKind::Item, "demo_gem", "")),
            force: false,
            dry_run: true,
        })
        .unwrap();
    assert_eq!(tree(&root), before, "dry run wrote files");
    assert!(
        view.written
            .iter()
            .any(|p| p.ends_with("textures/item/demo_gem.png")),
        "{:?}",
        view.written
    );
    assert!(
        view.features.iter().any(|f| f.id == "demo_gem"),
        "preview shows the new list"
    );
}

#[test]
fn create_preview_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let s = AppServices::open(Settings::new(dir.path().join("data"))).unwrap();
    let out = dir.path().join("preview");
    let never = |_: ModLoader, _: &str| -> Result<(String, Option<String>), String> {
        panic!("preview must not look versions up")
    };
    let view = s
        .create_mod(
            CreateModRequest {
                spec: ModSpec {
                    loader: ModLoader::Forge,
                    minecraft: "26.1".into(),
                    mod_id: "demo_widget".into(),
                    name: "Demo Widget".into(),
                    package: "com.example.demowidget".into(),
                },
                output: Some(out.clone()),
                offline: false,
                dry_run: true,
            },
            &never,
        )
        .unwrap();
    assert!(!out.exists());
    assert!(
        view.files.iter().any(|f| f == "ummp-mod.toml"),
        "{:?}",
        view.files
    );
    assert_eq!(view.java, 25);
    // Forge 26.1 has no bundled version: the preview says it is unknown, not a fake value.
    assert_eq!(view.loader_version, None);
    assert_eq!(view.plan_token.len(), 64);
}

#[test]
fn templates_view_lists_eras_and_properties() {
    let dir = tempfile::tempdir().unwrap();
    let s = AppServices::open(Settings::new(dir.path().join("data"))).unwrap();
    let v = serde_json::to_value(s.mod_templates()).unwrap();
    assert!(v["skeletons"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["id"] == "fabric-26" && e["java"] == 25));
    assert!(v["feature_eras"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["id"] == "neoforge-1.20.4"));
    assert_eq!(v["features"]["item"]["stack_size"]["max"], 64.0);
    assert_eq!(v["features"]["item"]["rarity"]["values"][3], "epic");
}

#[test]
fn props_from_json_types_and_errors() {
    use ummp_core::feature::props_from_json;
    let ok = props_from_json(FeatureKind::Recipe, &serde_json::json!({"kind": "shaped", "pattern": ["XX"], "keys": {"X": "minecraft:dirt"}, "count": 2})).unwrap();
    assert_eq!(ok["count"].as_integer(), Some(2));
    assert!(ok["keys"].is_table());
    let e = props_from_json(FeatureKind::Item, &serde_json::json!({"rarity": null}))
        .unwrap_err()
        .to_string();
    assert!(e.contains("rarity"), "{e}");
    assert!(props_from_json(FeatureKind::Item, &serde_json::json!(["not", "an object"])).is_err());
}

#[test]
fn set_can_unset_a_property() {
    let dir = tempfile::tempdir().unwrap();
    let (s, root) = new_mod(dir.path());
    add(
        &s,
        &root,
        feature(FeatureKind::Item, "demo_gem", "rarity = \"epic\""),
        false,
    )
    .unwrap();
    s.feature_apply(FeatureRequest {
        project: root.clone(),
        change: FeatureChange::Set {
            kind: FeatureKind::Item,
            id: "demo_gem".into(),
            props: BTreeMap::new(),
            unset: vec!["rarity".into()],
        },
        force: false,
        dry_run: false,
    })
    .unwrap();
    let view = s.feature_list(&root).unwrap();
    assert_eq!(
        view.features[0].props["rarity"].as_str(),
        Some("common"),
        "back to the default"
    );
    assert!(!std::fs::read_to_string(root.join("ummp-mod.toml"))
        .unwrap()
        .contains("epic"));
}

#[test]
fn plan_token_is_stable_and_changes_with_the_plan() {
    let dir = tempfile::tempdir().unwrap();
    let (s, root) = new_mod(dir.path());
    let preview = |s: &AppServices| {
        s.feature_apply(FeatureRequest {
            project: root.clone(),
            change: FeatureChange::Add(feature(FeatureKind::Item, "demo_gem", "")),
            force: false,
            dry_run: true,
        })
        .unwrap()
        .plan_token
    };
    let a = preview(&s);
    assert_eq!(a.len(), 64);
    assert_eq!(a, preview(&s), "same state, same plan");
    add(
        &s,
        &root,
        feature(FeatureKind::Block, "demo_block", ""),
        false,
    )
    .unwrap();
    assert_ne!(a, preview(&s), "different state, different plan");
}
