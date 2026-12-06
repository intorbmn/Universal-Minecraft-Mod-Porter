//! Phase 15.E: file tree, reading and saving files of a mod made by UMMP.

use std::path::{Path, PathBuf};
use ummp_core::app::{AppServices, CreateModRequest, Settings};
use ummp_core::create_mod::ModSpec;
use ummp_core::feature::sha256_hex;
use ummp_core::skeleton::ModLoader;

fn new_mod(dir: &Path) -> (AppServices, PathBuf) {
    let s = AppServices::open(Settings::new(dir.join("data"))).unwrap();
    let out = dir.join("mod");
    let lookup =
        |_: ModLoader, _: &str| Ok(("0.16.9".to_string(), Some("0.102.0+1.21.1".to_string())));
    s.create_mod(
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
    (s, out)
}

const MAIN: &str = "src/main/java/com/example/demowidget/DemoWidget.java";
const CONTENT: &str = "src/main/java/com/example/demowidget/DemoWidgetContent.java";

#[test]
fn tree_lists_files_and_marks_generated_ones() {
    let t = tempfile::tempdir().unwrap();
    let (s, root) = new_mod(t.path());
    std::fs::create_dir_all(root.join("build/libs")).unwrap();
    std::fs::write(root.join("build/libs/x.jar"), b"x").unwrap();
    std::fs::create_dir_all(root.join(".gradle")).unwrap();
    std::fs::write(root.join(".gradle/cache"), b"x").unwrap();
    let files = s.mod_files(&root).unwrap();
    let main = files.iter().find(|f| f.path == MAIN).unwrap();
    assert!(!main.generated);
    assert!(files.iter().find(|f| f.path == CONTENT).unwrap().generated);
    assert!(
        files
            .iter()
            .all(|f| !f.path.starts_with("build/") && !f.path.starts_with(".gradle/")),
        "{files:?}"
    );
    let mut sorted = files.clone();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));
    assert_eq!(files, sorted);
}

#[test]
fn save_writes_through_the_engine_and_refuses_conflicts() {
    let t = tempfile::tempdir().unwrap();
    let (s, root) = new_mod(t.path());
    let opened = s.read_mod_file(&root, MAIN).unwrap();
    let edited = opened
        .text
        .replace("public class", "// edited\npublic class");
    s.save_mod_file(&root, MAIN, &edited, &opened.sha256)
        .unwrap();
    assert_eq!(std::fs::read_to_string(root.join(MAIN)).unwrap(), edited);
    // The file changed since it was opened (old hash): refused, nothing overwritten.
    let e = s
        .save_mod_file(&root, MAIN, "class Lost {}", &opened.sha256)
        .unwrap_err()
        .to_string();
    assert!(e.contains("changed"), "{e}");
    assert_eq!(std::fs::read_to_string(root.join(MAIN)).unwrap(), edited);
    assert_eq!(
        s.read_mod_file(&root, MAIN).unwrap().sha256,
        sha256_hex(edited.as_bytes())
    );
}

#[test]
fn generated_files_and_escapes_are_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let (s, root) = new_mod(tmp.path());
    let opened = s.read_mod_file(&root, CONTENT).unwrap();
    let err = s
        .save_mod_file(&root, CONTENT, "x", &opened.sha256)
        .unwrap_err()
        .to_string();
    assert!(err.contains("feature"), "{err}");
    // Another spelling of the same path is still the generated file.
    let dotted = format!("./{CONTENT}");
    assert!(s.read_mod_file(&root, &dotted).unwrap().generated);
    assert!(s
        .save_mod_file(&root, &dotted, "x", &opened.sha256)
        .is_err());
    assert!(s.read_mod_file(&root, "../data/settings.json").is_err());
    assert!(s
        .save_mod_file(&root, "../outside.txt", "x", &sha256_hex(b""))
        .is_err());
    assert!(!tmp.path().join("outside.txt").exists());
    // ummp-mod.toml itself may be edited by hand (it is the feature list).
    let toml = s.read_mod_file(&root, "ummp-mod.toml").unwrap();
    s.save_mod_file(&root, "ummp-mod.toml", &toml.text, &toml.sha256)
        .unwrap();
}

#[test]
fn new_files_and_binary_files() {
    let t = tempfile::tempdir().unwrap();
    let (s, root) = new_mod(t.path());
    let path = "src/main/java/com/example/demowidget/DemoWidgetEvents.java";
    s.save_mod_file(&root, path, "class DemoWidgetEvents {}\n", &sha256_hex(b""))
        .unwrap();
    assert!(root.join(path).is_file());
    let e = s
        .read_mod_file(&root, "gradle/wrapper/gradle-wrapper.jar")
        .unwrap_err()
        .to_string();
    assert!(e.contains("text"), "{e}");
}
