//! `ummp new` (Phase 15.A) through the real binary. `--offline` keeps these tests off the
//! network; the bundled table has Fabric 1.21.1 and Forge 1.20.1.

use std::path::Path;
use std::process::{Command, Output};

fn ummp(args: &[&str], data: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ummp"))
        .env("UMMP_DATA_DIR", data)
        .args(args)
        .output()
        .expect("run ummp")
}

fn new_args<'a>(out: &'a str, extra: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec![
        "new",
        "--loader",
        "fabric",
        "--mc",
        "1.21.1",
        "--mod-id",
        "demo_widget",
        "--name",
        "Demo Widget",
        "--package",
        "com.example.demowidget",
        "--out",
        out,
    ];
    args.extend_from_slice(extra);
    args
}

#[test]
fn new_offline_creates_project() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("mod");
    let output = ummp(&new_args(out.to_str().unwrap(), &["--offline"]), tmp.path());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let descriptor =
        std::fs::read_to_string(out.join("src/main/resources/fabric.mod.json")).unwrap();
    assert!(descriptor.contains("\"id\": \"demo_widget\""));
    assert!(!descriptor.contains("{{"));
    assert!(out
        .join("src/main/java/com/example/demowidget/DemoWidget.java")
        .is_file());
    // Phase 15.B: every new mod is ready for `ummp feature`.
    assert!(out.join("ummp-mod.toml").is_file());
    assert!(out
        .join("src/main/java/com/example/demowidget/DemoWidgetContent.java")
        .is_file());
    let jar = std::fs::read(out.join("gradle/wrapper/gradle-wrapper.jar")).unwrap();
    assert!(jar.starts_with(b"PK"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("bundled versions"), "{stderr}");
    // gradlew has no executable bit, so the printed command must work as written.
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("sh gradlew build"), "{stdout}");
}

#[test]
fn new_refuses_non_empty_output() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("mod");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("keep.txt"), "mine").unwrap();
    let output = ummp(&new_args(out.to_str().unwrap(), &["--offline"]), tmp.path());
    assert!(!output.status.success());
    assert_eq!(
        std::fs::read_to_string(out.join("keep.txt")).unwrap(),
        "mine"
    );
    assert_eq!(
        std::fs::read_dir(&out).unwrap().count(),
        1,
        "nothing else written"
    );
}

#[test]
fn new_refuses_invalid_spec_without_writing() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("mod");
    let mut args = new_args(out.to_str().unwrap(), &["--offline"]);
    args[6] = "Bad-Id";
    let output = ummp(&args, tmp.path());
    assert_eq!(output.status.code(), Some(5), "invalid input exit code");
    assert!(!out.exists());
}

#[test]
fn new_list_prints_eras() {
    let tmp = tempfile::tempdir().unwrap();
    let output = ummp(&["new", "--list"], tmp.path());
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    for loader in ["forge", "neoforge", "fabric"] {
        assert!(text.contains(loader), "{text}");
    }
    assert!(text.contains("1.20.5"), "{text}");
}

#[test]
fn new_json_reports_version_source() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("mod");
    let mut args = vec!["--json"];
    args.extend(new_args(out.to_str().unwrap(), &["--offline"]));
    let output = ummp(&args, tmp.path());
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let result = &value["result"];
    assert_eq!(result["version_source"], "fallback 2026-12-02");
    assert_eq!(result["loader_version"], "0.16.5");
    assert_eq!(result["java"], 21);
    assert!(result["files"].as_array().unwrap().len() >= 10);
}
