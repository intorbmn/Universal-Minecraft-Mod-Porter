//! `ummp analyze` on a project shaped like a real mod (AppleSkin): sources and resources in
//! folders declared in build.gradle, no Minecraft dependency in the descriptor, and code that
//! triggers a technology finding.

use std::process::Command;

#[test]
fn analyze_reads_a_real_mod_layout_and_prints_readable_findings() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("demo_widget");
    let w = |rel: &str, text: &str| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    w(
        "build.gradle",
        "sourceSets.main.java.srcDirs += 'java'\nsourceSets.main.resources.srcDirs += 'resources'\n",
    );
    w("gradle.properties", "minecraft_version=1.21\n");
    w(
        "resources/fabric.mod.json",
        r#"{"schemaVersion":1,"id":"demo_widget","name":"Demo Widget","version":"1.0.0","depends":{"fabricloader":"*"}}"#,
    );
    w(
        "java/com/example/demowidget/DemoOverlay.java",
        "package com.example.demowidget;\n\nimport com.mojang.blaze3d.systems.RenderSystem;\n\npublic class DemoOverlay {}\n",
    );
    let data = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ummp"))
        .env("UMMP_DATA_DIR", data.path())
        .args(["analyze", root.to_str().unwrap()])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("Demo Widget (demo_widget)"), "{stdout}");
    assert!(stdout.contains("Minecraft 1.21.0"), "{stdout}");
    assert!(stdout.contains("Java unknown"), "{stdout}");
    assert!(stdout.contains("rendering"), "{stdout}");
    assert!(
        !stdout.contains("TechFinding {") && !stdout.contains("None"),
        "debug output leaked: {stdout}"
    );
}
