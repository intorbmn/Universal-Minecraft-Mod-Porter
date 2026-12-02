//! Phase 15.A/15.B: the Mod Creator generator and `create_project`.
//! These tests prove the output is stable, complete and valid JSON where it is JSON; they do not
//! prove the Java compiles (15.D/15.G run the real build).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use ummp_core::checkpoint::CheckpointStore;
use ummp_core::creator::{
    create_project, generate, supported_versions, CreateError, CreatorError, ModSpec,
};
use ummp_core::metadata::Loader;
use ummp_core::migration::MigrationEngine;

fn spec(loader: Loader, mc: &str, features: &[&str]) -> ModSpec {
    ModSpec {
        loader,
        minecraft: mc.into(),
        mod_id: "demo_gadget".into(),
        name: "Demo Gadget".into(),
        package: "com.example.demogadget".into(),
        features: features.iter().map(|f| (*f).to_string()).collect(),
    }
}

fn loader_of(id: &str) -> Loader {
    match id {
        "forge" => Loader::Forge,
        "neoforge" => Loader::NeoForge,
        _ => Loader::Fabric,
    }
}

fn tree(spec: &ModSpec) -> BTreeMap<String, String> {
    generate(spec)
        .unwrap()
        .into_iter()
        .map(|f| (f.path.to_string_lossy().replace('\\', "/"), f.content))
        .collect()
}

fn assert_json_files_parse(t: &BTreeMap<String, String>) {
    for (path, content) in t {
        if Path::new(path)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        {
            serde_json::from_str::<serde_json::Value>(content)
                .unwrap_or_else(|e| panic!("{path} is not valid JSON: {e}"));
        }
    }
}

#[test]
fn every_supported_version_generates_a_base_project() {
    let versions = supported_versions();
    assert!(!versions.is_empty());
    for (loader, mc) in versions {
        let t = tree(&spec(loader_of(&loader), &mc, &[]));
        assert!(t.contains_key("build.gradle"), "{loader} {mc}");
        assert!(
            t.contains_key("src/main/java/com/example/demogadget/DemoGadget.java"),
            "{loader} {mc}"
        );
        assert!(
            t.keys().all(|p| !p.starts_with('/') && !p.contains("..")),
            "{loader} {mc}"
        );
        assert_json_files_parse(&t);
    }
}

#[test]
fn generate_is_deterministic_and_ignores_feature_order() {
    let a = tree(&spec(Loader::NeoForge, "1.21.1", &["block", "item", "tab"]));
    let b = tree(&spec(Loader::NeoForge, "1.21.1", &["tab", "item", "block"]));
    assert_eq!(a, b);
}

#[test]
fn registry_and_lang_slots_collect_every_chosen_feature() {
    let t = tree(&spec(Loader::NeoForge, "1.21.1", &["block", "item", "tab"]));
    let main = &t["src/main/java/com/example/demogadget/DemoGadget.java"];
    assert!(main.contains("EXAMPLE_BLOCK"), "{main}");
    assert!(main.contains("EXAMPLE_ITEM"), "{main}");
    assert!(main.contains("EXAMPLE_TAB"), "{main}");
    assert!(
        main.contains("output.accept(EXAMPLE_BLOCK_ITEM.get())"),
        "{main}"
    );
    let lang = &t["src/main/resources/assets/demo_gadget/lang/en_us.json"];
    let v: serde_json::Value = serde_json::from_str(lang).expect("lang file is valid JSON");
    assert_eq!(v["block.demo_gadget.example_block"], "Example Block");
    assert_eq!(v["item.demo_gadget.example_item"], "Example Item");
    assert_eq!(v["itemGroup.demo_gadget"], "Demo Gadget");
}

#[test]
fn without_a_feature_its_code_and_files_are_absent() {
    let t = tree(&spec(Loader::NeoForge, "1.21.1", &["item"]));
    let main = &t["src/main/java/com/example/demogadget/DemoGadget.java"];
    assert!(main.contains("EXAMPLE_ITEM"));
    assert!(!main.contains("EXAMPLE_BLOCK"));
    assert!(!t.keys().any(|p| p.contains("blockstates")));
    let v: serde_json::Value =
        serde_json::from_str(&t["src/main/resources/assets/demo_gadget/lang/en_us.json"]).unwrap();
    assert!(v.get("block.demo_gadget.example_block").is_none());
}

#[test]
fn generated_json_is_valid_for_every_feature() {
    for (l, mc) in [(Loader::Fabric, "1.21.1"), (Loader::NeoForge, "1.21.1")] {
        assert_json_files_parse(&tree(&spec(l, mc, &["block", "item", "recipe"])));
    }
}

#[test]
fn recipe_directory_follows_the_minecraft_version_layout() {
    let t = tree(&spec(Loader::NeoForge, "1.21.1", &["item", "recipe"]));
    assert!(
        t.keys().any(|p| p.contains("/data/demo_gadget/recipe/")),
        "{:?}",
        t.keys()
    );
    assert!(!t.keys().any(|p| p.contains("/recipes/")));
}

#[test]
fn a_feature_that_needs_another_is_refused_without_it() {
    let err = generate(&spec(Loader::NeoForge, "1.21.1", &["recipe"])).unwrap_err();
    assert!(
        matches!(err, CreatorError::MissingRequirement { .. }),
        "{err:?}"
    );
}

#[test]
fn unknown_and_duplicate_features_are_refused() {
    let err = generate(&spec(Loader::NeoForge, "1.21.1", &["teleporter"])).unwrap_err();
    assert!(
        matches!(err, CreatorError::UnsupportedFeature { .. }),
        "{err:?}"
    );
    let err = generate(&spec(Loader::NeoForge, "1.21.1", &["item", "item"])).unwrap_err();
    assert!(matches!(err, CreatorError::Invalid { .. }), "{err:?}");
}

#[test]
fn a_version_without_templates_is_refused_not_guessed() {
    let err = generate(&spec(Loader::NeoForge, "1.19.2", &[])).unwrap_err();
    assert!(
        matches!(err, CreatorError::UnsupportedVersion { .. }),
        "{err:?}"
    );
}

fn run_create(
    parent: &Path,
    snaps: &Path,
    s: &ModSpec,
) -> (Result<std::path::PathBuf, CreateError>, CheckpointStore) {
    let mut store = CheckpointStore::new();
    let r = create_project(s, parent, &MigrationEngine::default(), &mut store, snaps);
    (r, store)
}

#[test]
fn create_project_writes_new_files_through_the_engine_after_a_checkpoint() {
    let parent = tempfile::tempdir().unwrap();
    let snaps = tempfile::tempdir().unwrap();
    let s = spec(Loader::NeoForge, "1.21.1", &["block", "item"]);
    let (r, store) = run_create(parent.path(), snaps.path(), &s);
    let target = r.unwrap();
    assert_eq!(target, parent.path().join("demo_gadget"));
    for (path, content) in tree(&s) {
        assert_eq!(
            fs::read_to_string(target.join(&path)).unwrap(),
            content,
            "{path}"
        );
    }
    assert!(
        store.latest().is_some(),
        "a checkpoint is taken before writing"
    );
}

#[test]
fn create_project_refuses_a_folder_that_already_has_files() {
    let parent = tempfile::tempdir().unwrap();
    let snaps = tempfile::tempdir().unwrap();
    let existing = parent.path().join("demo_gadget");
    fs::create_dir_all(&existing).unwrap();
    fs::write(existing.join("keep.txt"), "mine").unwrap();
    let s = spec(Loader::Fabric, "1.21.1", &[]);
    let (r, _) = run_create(parent.path(), snaps.path(), &s);
    assert!(matches!(r, Err(CreateError::TargetNotEmpty(_))), "{r:?}");
    assert_eq!(
        fs::read_to_string(existing.join("keep.txt")).unwrap(),
        "mine"
    );
    assert!(!existing.join("build.gradle").exists());
}

#[test]
fn create_project_accepts_an_existing_empty_folder() {
    let parent = tempfile::tempdir().unwrap();
    let snaps = tempfile::tempdir().unwrap();
    fs::create_dir_all(parent.path().join("demo_gadget")).unwrap();
    let s = spec(Loader::Fabric, "1.21.1", &[]);
    let (r, _) = run_create(parent.path(), snaps.path(), &s);
    assert!(r.is_ok(), "{r:?}");
}

#[test]
fn create_project_writes_nothing_for_an_invalid_spec() {
    let parent = tempfile::tempdir().unwrap();
    let snaps = tempfile::tempdir().unwrap();
    let mut s = spec(Loader::Fabric, "1.21.1", &[]);
    s.mod_id = "../escape".into();
    let (r, store) = run_create(parent.path(), snaps.path(), &s);
    assert!(matches!(r, Err(CreateError::Spec(_))), "{r:?}");
    assert_eq!(fs::read_dir(parent.path()).unwrap().count(), 0);
    assert!(store.latest().is_none());
}
