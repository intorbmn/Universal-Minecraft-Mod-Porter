//! `ummp kb validate|import`, `ummp recipe list|validate` and `ummp port --recipe`
//! (Phase 14.C/14.D, ADR 0023), run against the real binary.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use ummp_core::knowledge::KnowledgeBase;

const RULES: &str = r#"schema = 1

[[mapping]]
version = "1.21"
loader = "fabric"
from_api = "DemoWidget"
to_api = "DemoGadget"
confidence = 0.9

[[case]]
rule = "DemoWidget"
input = "class A { DemoWidget w; }"
expected = "class A { DemoGadget w; }"
"#;

const RECIPE: &str = r#"schema = 1
name = "demo-gadget-rename"
description = "Demo recipe"
from = "1.21.1"
to = "1.21.4"
loader = "fabric"

[[mapping]]
version = "1.21.4"
loader = "fabric"
from_api = "DemoWidgetMod"
to_api = "DemoGadgetMod"
confidence = 0.9

[[case]]
rule = "DemoWidgetMod"
input = "class DemoWidgetMod {}"
expected = "class DemoGadgetMod {}"
"#;

fn ummp(data: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ummp"))
        .env("UMMP_DATA_DIR", data)
        .env_remove("UMMP_KB")
        .stdin(Stdio::null())
        .args(args)
        .output()
        .unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn rules_dir(text: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.toml"), text).unwrap();
    dir
}

fn demo_mod() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/demo-fabric-mod")
}

#[test]
fn kb_validate_accepts_a_good_folder() {
    let data = tempfile::tempdir().unwrap();
    let rules = rules_dir(RULES);
    let out = ummp(
        data.path(),
        &["kb", "validate", rules.path().to_str().unwrap()],
    );
    assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
    assert!(stdout(&out).contains("0 error(s)"), "{}", stdout(&out));
}

#[test]
fn kb_validate_reports_file_and_line_and_exits_5() {
    let data = tempfile::tempdir().unwrap();
    let wrong = RULES.replace("class A { DemoGadget w; }", "class A { Other w; }");
    let rules = rules_dir(&wrong);
    let out = ummp(
        data.path(),
        &["kb", "validate", rules.path().to_str().unwrap()],
    );
    assert_eq!(out.status.code(), Some(5), "{}", stdout(&out));
    assert!(stdout(&out).contains("a.toml:10:"), "{}", stdout(&out));
}

#[test]
fn import_requires_confirmation() {
    let data = tempfile::tempdir().unwrap();
    let rules = rules_dir(RULES);
    let kb_path = data.path().join("kb.sqlite");
    let run = |yes: bool| {
        let mut args = vec![
            "kb",
            "import",
            rules.path().to_str().unwrap(),
            "--kb",
            kb_path.to_str().unwrap(),
        ];
        if yes {
            args.push("--yes");
        }
        ummp(data.path(), &args)
    };

    // No terminal and no --yes: nobody confirmed, so nothing may be written.
    let refused = run(false);
    assert_eq!(refused.status.code(), Some(5), "{}", stdout(&refused));
    let kb = KnowledgeBase::open(&kb_path).unwrap();
    assert!(kb.mappings_by_loader("fabric").unwrap().is_empty());
    drop(kb);

    let done = run(true);
    assert_eq!(done.status.code(), Some(0), "{}", stdout(&done));
    let kb = KnowledgeBase::open(&kb_path).unwrap();
    let rows = kb.mappings_by_loader("fabric").unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].source, "community");
}

#[test]
fn import_of_an_invalid_folder_writes_nothing_even_with_yes() {
    let data = tempfile::tempdir().unwrap();
    let rules = rules_dir(RULES.split("[[case]]").next().unwrap());
    let kb_path = data.path().join("kb.sqlite");
    let out = ummp(
        data.path(),
        &[
            "kb",
            "import",
            rules.path().to_str().unwrap(),
            "--kb",
            kb_path.to_str().unwrap(),
            "--yes",
        ],
    );
    assert_eq!(out.status.code(), Some(5), "{}", stdout(&out));
    assert!(stdout(&out).contains("Nothing was imported"));
    let kb = KnowledgeBase::open(&kb_path).unwrap();
    assert!(kb.mappings_by_loader("fabric").unwrap().is_empty());
}

#[test]
fn recipes_are_listed_validated_and_used_by_port() {
    let data = tempfile::tempdir().unwrap();
    let recipes = data.path().join("recipes");
    std::fs::create_dir_all(&recipes).unwrap();
    std::fs::write(recipes.join("demo-gadget-rename.toml"), RECIPE).unwrap();

    let list = ummp(data.path(), &["recipe", "list"]);
    assert_eq!(list.status.code(), Some(0), "{}", stdout(&list));
    assert!(
        stdout(&list).contains("demo-gadget-rename"),
        "{}",
        stdout(&list)
    );

    let check = ummp(data.path(), &["recipe", "validate", "demo-gadget-rename"]);
    assert_eq!(check.status.code(), Some(0), "{}", stdout(&check));

    // `--to`, `--from` and `--loader` all come from the recipe.
    let out_dir = data.path().join("ported");
    let port = ummp(
        data.path(),
        &[
            "port",
            demo_mod().to_str().unwrap(),
            "--offline",
            "--recipe",
            "demo-gadget-rename",
            "--output",
            out_dir.to_str().unwrap(),
        ],
    );
    assert_eq!(
        port.status.code(),
        Some(0),
        "{} {}",
        stdout(&port),
        String::from_utf8_lossy(&port.stderr)
    );
    let java =
        std::fs::read_to_string(out_dir.join("src/main/java/com/example/demo/DemoWidgetMod.java"))
            .unwrap();
    assert!(java.contains("DemoGadgetMod"), "{java}");
    // The target version came from the recipe's `to`, not from a flag.
    let props = std::fs::read_to_string(out_dir.join("gradle.properties")).unwrap();
    assert!(props.contains("minecraft_version=1.21.4"), "{props}");
}

#[test]
fn a_recipe_without_a_case_is_refused_by_validate_and_by_port() {
    let data = tempfile::tempdir().unwrap();
    let recipes = data.path().join("recipes");
    std::fs::create_dir_all(&recipes).unwrap();
    std::fs::write(
        recipes.join("demo-gadget-rename.toml"),
        RECIPE.split("[[case]]").next().unwrap(),
    )
    .unwrap();

    let check = ummp(data.path(), &["recipe", "validate", "demo-gadget-rename"]);
    assert_eq!(check.status.code(), Some(5), "{}", stdout(&check));
    assert!(stdout(&check).contains("no [[case]]"), "{}", stdout(&check));

    let out_dir = data.path().join("ported");
    let port = ummp(
        data.path(),
        &[
            "port",
            demo_mod().to_str().unwrap(),
            "--offline",
            "--recipe",
            "demo-gadget-rename",
            "--output",
            out_dir.to_str().unwrap(),
        ],
    );
    assert_eq!(port.status.code(), Some(5));
    assert!(!out_dir.exists());
}

#[test]
fn port_needs_to_or_a_recipe() {
    let data = tempfile::tempdir().unwrap();
    let out = ummp(data.path(), &["port", demo_mod().to_str().unwrap()]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--to"));
}
