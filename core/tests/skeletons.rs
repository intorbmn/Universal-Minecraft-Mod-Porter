//! Mod skeletons (Phase 15.A): every era is complete, renders without unknown
//! placeholders, keeps its 15.B anchors, and matches its reviewed golden dump.

use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use ummp_core::skeleton::{eras, render, skeleton_files, Era, SkeletonBody, PLACEHOLDERS};

fn values() -> BTreeMap<&'static str, String> {
    let v = [
        ("mod_id", "demo_widget"),
        ("mod_name", "Demo Widget"),
        ("package", "com.example.demowidget"),
        ("package_path", "com/example/demowidget"),
        ("main_class", "DemoWidget"),
        ("minecraft_version", "9.9.9"),
        ("loader_version", "0.0.0-test"),
        ("api_version", "0.0.0+test"),
        ("gradle_version", "0.0"),
        ("java_version", "0"),
        ("plugin_version", "0.0.0-plugin"),
    ];
    let map: BTreeMap<_, _> = v.iter().map(|(k, x)| (*k, (*x).to_string())).collect();
    assert_eq!(
        map.keys().copied().collect::<Vec<_>>(),
        {
            let mut keys = PLACEHOLDERS.to_vec();
            keys.sort_unstable();
            keys
        },
        "the test value map covers exactly the documented placeholders"
    );
    map
}

fn skeleton_dir(era: &Era) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("skeletons")
        .join(&era.skeleton)
}

#[test]
fn every_era_has_a_skeleton_and_manifest() {
    for era in eras() {
        let files = skeleton_files(era);
        let paths: Vec<_> = files.iter().map(|f| f.path).collect();
        assert!(
            paths.iter().any(|p| p.ends_with("{{main_class}}.java")),
            "{}: no main class in {paths:?}",
            era.id
        );
        for shared in [
            "gradlew",
            "gradlew.bat",
            "gradle/wrapper/gradle-wrapper.properties",
            "gradle/wrapper/gradle-wrapper.jar",
        ] {
            assert!(paths.contains(&shared), "{}: missing {shared}", era.id);
        }
        assert!(
            skeleton_dir(era).join("manifest.toml").is_file(),
            "{}",
            era.id
        );
    }
}

#[test]
fn wrapper_jar_is_binary_and_scripts_are_text() {
    for era in eras() {
        for f in skeleton_files(era) {
            let binary = matches!(f.body, SkeletonBody::Binary(_));
            let jar = std::path::Path::new(f.path)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("jar"));
            assert_eq!(binary, jar, "{}: {}", era.id, f.path);
        }
    }
}

#[test]
fn every_placeholder_in_every_skeleton_is_known() {
    let v = values();
    for era in eras() {
        for f in skeleton_files(era) {
            let path =
                render(f.path, &v).unwrap_or_else(|e| panic!("{}: path {}: {e}", era.id, f.path));
            assert!(!path.contains("{{"), "{}: {path}", era.id);
            if let SkeletonBody::Text(text) = f.body {
                let out =
                    render(text, &v).unwrap_or_else(|e| panic!("{}: {}: {e}", era.id, f.path));
                assert!(!out.contains("{{"), "{}: {}", era.id, f.path);
            }
        }
    }
}

#[derive(serde::Deserialize)]
struct Manifest {
    anchor: Vec<Anchor>,
}

#[derive(serde::Deserialize)]
struct Anchor {
    file: String,
    marker: String,
}

#[test]
fn anchors_listed_in_manifest_exist_in_files() {
    for era in eras() {
        let text = std::fs::read_to_string(skeleton_dir(era).join("manifest.toml")).unwrap();
        let manifest: Manifest = toml::from_str(&text).unwrap();
        assert!(!manifest.anchor.is_empty(), "{}", era.id);
        for anchor in manifest.anchor {
            let file = skeleton_files(era)
                .into_iter()
                .find(|f| f.path == anchor.file)
                .unwrap_or_else(|| panic!("{}: anchor file {} missing", era.id, anchor.file));
            let SkeletonBody::Text(body) = file.body else {
                panic!("{}: anchor file is binary", era.id)
            };
            assert!(
                body.contains(&anchor.marker),
                "{}: {}",
                era.id,
                anchor.marker
            );
        }
    }
}

fn dump(era: &Era) -> String {
    let v = values();
    let mut files: Vec<_> = skeleton_files(era)
        .into_iter()
        .map(|f| (render(f.path, &v).unwrap(), f.body))
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = String::new();
    for (path, body) in files {
        writeln!(out, "=== {path}").unwrap();
        match body {
            SkeletonBody::Text(text) => out.push_str(&render(text, &v).unwrap()),
            SkeletonBody::Binary(bytes) => {
                writeln!(out, "sha256 {:x}", Sha256::digest(bytes)).unwrap();
            }
        }
    }
    out
}

#[test]
fn rendered_tree_matches_golden() {
    let golden_dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/golden/skeletons");
    for era in eras() {
        let path = golden_dir.join(format!("{}.txt", era.id));
        let actual = dump(era);
        if std::env::var_os("UMMP_BLESS").is_some() {
            std::fs::create_dir_all(&golden_dir).unwrap();
            std::fs::write(&path, &actual).unwrap();
            continue;
        }
        let expected = std::fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("missing golden {}", path.display()));
        assert_eq!(actual, expected, "golden {} differs", era.id);
    }
}
