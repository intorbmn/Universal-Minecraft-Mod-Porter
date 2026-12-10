//! Phase 15.C: finding and choosing JDKs. Fake JDK folders: a `release` file and bin stubs.

use std::path::{Path, PathBuf};
use ummp_core::app::{AppServices, Settings};
use ummp_core::jdk::{detect, hint, inspect, majors, DetectEnv, JdkSource};

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

fn fake_jdk(dir: &Path, version: &str, vendor: &str, javac: bool) -> PathBuf {
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::write(
        dir.join("release"),
        format!("IMPLEMENTOR=\"{vendor}\"\nJAVA_VERSION=\"{version}\"\n"),
    )
    .unwrap();
    std::fs::write(dir.join("bin").join(exe("java")), b"stub").unwrap();
    if javac {
        std::fs::write(dir.join("bin").join(exe("javac")), b"stub").unwrap();
    }
    dir.to_path_buf()
}

#[test]
fn inspect_reads_major_and_vendor() {
    let t = tempfile::tempdir().unwrap();
    let j = inspect(&fake_jdk(
        &t.path().join("a"),
        "21.0.2",
        "Eclipse Adoptium",
        true,
    ))
    .unwrap();
    assert_eq!(
        (j.major, j.version.as_str(), j.vendor.as_deref()),
        (21, "21.0.2", Some("Eclipse Adoptium"))
    );
    assert_eq!(
        inspect(&fake_jdk(&t.path().join("b"), "1.8.0_392", "Azul", true))
            .unwrap()
            .major,
        8
    );
    assert_eq!(
        inspect(&fake_jdk(&t.path().join("c"), "17", "Oracle", true))
            .unwrap()
            .major,
        17
    );
}

#[test]
fn inspect_refuses_jre_and_non_jdk() {
    let t = tempfile::tempdir().unwrap();
    let jre = inspect(&fake_jdk(&t.path().join("jre"), "21.0.2", "X", false))
        .unwrap_err()
        .to_string();
    assert!(jre.contains("javac"), "{jre}");
    std::fs::create_dir_all(t.path().join("empty")).unwrap();
    let none = inspect(&t.path().join("empty")).unwrap_err().to_string();
    assert!(none.contains("release"), "{none}");
    std::fs::write(t.path().join("file"), b"x").unwrap();
    assert!(inspect(&t.path().join("file")).is_err());
    let bad = fake_jdk(&t.path().join("bad"), "banana", "X", true);
    assert!(inspect(&bad).is_err());
}

#[test]
fn detect_uses_java_home_path_and_roots_once_each() {
    let t = tempfile::tempdir().unwrap();
    let roots = t.path().join("Java");
    let home = fake_jdk(&roots.join("jdk-21"), "21.0.5", "Eclipse Adoptium", true);
    let on_path = fake_jdk(
        &t.path().join("other").join("jdk17"),
        "17.0.12",
        "Microsoft",
        true,
    );
    fake_jdk(&roots.join("jdk-25"), "25", "Oracle", true);
    fake_jdk(&roots.join("jre-8"), "1.8.0_1", "Oracle", false); // a JRE is skipped
    std::fs::create_dir_all(roots.join("not-java")).unwrap();
    let env = DetectEnv {
        java_home: Some(home),
        path_dirs: vec![on_path.join("bin")],
        roots: vec![roots],
    };
    let found = detect(&env);
    let mut majors_found: Vec<u32> = found.iter().map(|j| j.major).collect();
    majors_found.sort_unstable();
    assert_eq!(majors_found, [17, 21, 25], "{found:?}");
    let home_entry = found.iter().find(|j| j.major == 21).unwrap();
    assert_eq!(home_entry.source, JdkSource::JavaHome);
    assert_eq!(
        found.iter().find(|j| j.major == 17).unwrap().source,
        JdkSource::Path
    );
}

#[test]
fn majors_table_matches_required_java() {
    for m in majors() {
        assert_eq!(
            ummp_core::build_script::required_java(&m.from),
            Some(m.major),
            "{m:?}"
        );
    }
    assert!(majors().iter().any(|m| m.major == 25));
    let h = hint(21);
    assert!(
        h.url.contains("adoptium.net") && h.url.ends_with("version=21"),
        "{h:?}"
    );
    assert!(h.name.contains("Temurin 21"));
}

fn services(dir: &Path) -> AppServices {
    AppServices::open(Settings::new(dir.join("data"))).unwrap()
}

#[test]
fn add_remove_and_hide_only_change_the_list() {
    let t = tempfile::tempdir().unwrap();
    let s = services(t.path());
    let roots = t.path().join("Java");
    let detected = fake_jdk(&roots.join("jdk-21"), "21.0.5", "Eclipse Adoptium", true);
    let added = fake_jdk(
        &t.path().join("tools").join("jdk17"),
        "17.0.12",
        "Microsoft",
        true,
    );
    let env = DetectEnv {
        java_home: None,
        path_dirs: vec![],
        roots: vec![roots],
    };

    let err = s.jdk_add(&t.path().join("tools")).unwrap_err().to_string();
    assert!(err.contains("release"), "{err}");
    s.jdk_add(&added).unwrap();
    let list = s.jdk_list_in(&env).unwrap();
    assert_eq!(list.jdks.len(), 2);
    assert!(list
        .jdks
        .iter()
        .any(|j| j.source == JdkSource::Added && j.major == 17));
    assert!(list
        .needed
        .iter()
        .any(|n| n.major == 25 && !n.installed && n.hint.is_some()));
    assert!(list.needed.iter().any(|n| n.major == 21 && n.installed));

    s.jdk_remove(&added).unwrap();
    s.jdk_remove(&detected).unwrap();
    assert!(s.jdk_list_in(&env).unwrap().jdks.is_empty());
    assert!(
        added.join("bin").join(exe("javac")).is_file() && detected.join("release").is_file(),
        "files untouched"
    );
    // Adding a hidden detected JDK shows it again.
    s.jdk_add(&detected).unwrap();
    assert_eq!(s.jdk_list_in(&env).unwrap().jdks.len(), 1);
}

#[test]
fn jdk_for_picks_exact_major_or_explains() {
    let t = tempfile::tempdir().unwrap();
    let s = services(t.path());
    let roots = t.path().join("Java");
    fake_jdk(&roots.join("jdk-21"), "21.0.5", "Eclipse Adoptium", true);
    let env = DetectEnv {
        java_home: None,
        path_dirs: vec![],
        roots: vec![roots],
    };
    assert_eq!(s.jdk_for_in(&env, "1.21.1").unwrap().major, 21);
    let e = s.jdk_for_in(&env, "1.20.1").unwrap_err().to_string();
    assert!(e.contains("Java 17") && e.contains("adoptium.net"), "{e}");
}

#[test]
fn corrupt_list_file_is_a_clear_error() {
    let t = tempfile::tempdir().unwrap();
    let s = services(t.path());
    std::fs::write(t.path().join("data").join("jdks.json"), b"{not json").unwrap();
    let env = DetectEnv {
        java_home: None,
        path_dirs: vec![],
        roots: vec![],
    };
    let e = s.jdk_list_in(&env).unwrap_err().to_string();
    assert!(e.contains("jdks.json"), "{e}");
}

#[test]
fn build_jdk_comes_from_the_mod_manifest() {
    let t = tempfile::tempdir().unwrap();
    let s = services(t.path());
    let roots = t.path().join("Java");
    fake_jdk(&roots.join("jdk-21"), "21.0.5", "Eclipse Adoptium", true);
    let env = DetectEnv {
        java_home: None,
        path_dirs: vec![],
        roots: vec![roots],
    };
    let project = t.path().join("mod");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("ummp-mod.toml"),
        "loader = \"fabric\"\nminecraft = \"1.21.1\"\nmod_id = \"demo_widget\"\nname = \"Demo Widget\"\npackage = \"com.example.demowidget\"\nmain_class = \"DemoWidget\"\n",
    )
    .unwrap();
    assert_eq!(
        s.build_jdk_in(&env, &project, None).unwrap().unwrap().major,
        21
    );
    // Phase 15.G: a Fabric 1.16.5 mod compiles for Java 8 but Loom runs on JDK 17.
    fake_jdk(
        &t.path().join("Java").join("jdk-17"),
        "17.0.12",
        "Eclipse Adoptium",
        true,
    );
    fake_jdk(
        &t.path().join("Java").join("jdk-8"),
        "1.8.0_412",
        "Eclipse Adoptium",
        true,
    );
    let old = t.path().join("old");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(
        old.join("ummp-mod.toml"),
        "loader = \"fabric\"\nminecraft = \"1.16.5\"\nmod_id = \"demo_widget\"\nname = \"Demo Widget\"\npackage = \"com.example.demowidget\"\nmain_class = \"DemoWidget\"\n",
    )
    .unwrap();
    assert_eq!(s.build_jdk_in(&env, &old, None).unwrap().unwrap().major, 17);
    // An explicit Java version wins; a missing one explains what to install and where.
    let e = s
        .build_jdk_in(&env, &project, Some(11))
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("Java 11") && e.contains("adoptium.net") && e.contains("Settings"),
        "{e}"
    );
    // No manifest and no detected version: nothing to choose, the build tool decides.
    let plain = t.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    assert!(s.build_jdk_in(&env, &plain, None).unwrap().is_none());
}
