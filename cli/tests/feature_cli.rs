//! Phase 15.B: `ummp feature` on a mod made by `ummp new --offline`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn ummp(args: &[&str], data: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ummp"))
        .env("UMMP_DATA_DIR", data)
        .args(args)
        .output()
        .expect("run ummp")
}

fn new_mod(tmp: &Path) -> PathBuf {
    let out = tmp.join("mod");
    let o = ummp(
        &[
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
            out.to_str().unwrap(),
            "--offline",
        ],
        tmp,
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    out
}

fn feature(tmp: &Path, project: &Path, args: &[&str]) -> Output {
    let mut all = vec!["feature"];
    all.extend_from_slice(args);
    all.extend_from_slice(&["--project", project.to_str().unwrap()]);
    ummp(&all, tmp)
}

fn ok(o: &Output) -> String {
    assert!(
        o.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn fails_with_5(o: &Output) -> String {
    assert_eq!(
        o.status.code(),
        Some(5),
        "stdout: {}",
        String::from_utf8_lossy(&o.stdout)
    );
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn add_list_remove_roundtrip() {
    let tmp = tempfile::tempdir().unwrap();
    let p = new_mod(tmp.path());
    ok(&feature(
        tmp.path(),
        &p,
        &[
            "add",
            "item",
            "demo_gem",
            "--set",
            "rarity=epic",
            "--set",
            "stack_size=16",
        ],
    ));
    ok(&feature(
        tmp.path(),
        &p,
        &[
            "add",
            "recipe",
            "gem_recipe",
            "--set",
            "kind=shaped",
            "--set",
            "pattern=XX,XX",
            "--set",
            "keys=X=minecraft:dirt",
            "--set",
            "result=demo_gem",
            "--set",
            "count=2",
        ],
    ));
    let list = ok(&feature(tmp.path(), &p, &["list"]));
    assert!(
        list.contains("item demo_gem")
            && list.contains("rarity=\"epic\"")
            && list.contains("recipe gem_recipe"),
        "{list}"
    );
    let recipe = std::fs::read_to_string(
        p.join("src/main/resources/data/demo_widget/recipe/gem_recipe.json"),
    )
    .unwrap();
    assert!(
        recipe.contains("\"XX\"") && recipe.contains("minecraft:dirt"),
        "{recipe}"
    );
    let err = fails_with_5(&feature(tmp.path(), &p, &["remove", "item", "demo_gem"]));
    assert!(err.contains("recipe gem_recipe"), "{err}");
    ok(&feature(
        tmp.path(),
        &p,
        &["remove", "recipe", "gem_recipe"],
    ));
    ok(&feature(
        tmp.path(),
        &p,
        &["set", "item", "demo_gem", "--set", "fire_resistant=true"],
    ));
    ok(&feature(tmp.path(), &p, &["remove", "item", "demo_gem"]));
    assert!(!ok(&feature(tmp.path(), &p, &["list"])).contains("demo_gem"));
}

#[test]
fn bad_value_exits_5_and_writes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let p = new_mod(tmp.path());
    let manifest = std::fs::read(p.join("ummp-mod.toml")).unwrap();
    let err = fails_with_5(&feature(
        tmp.path(),
        &p,
        &["add", "block", "demo_block", "--set", "light=99"],
    ));
    assert!(err.contains("light"), "{err}");
    let err = fails_with_5(&feature(tmp.path(), &p, &["add", "gadget", "demo_x"]));
    assert!(err.contains("gadget"), "{err}");
    let err = fails_with_5(&feature(
        tmp.path(),
        &p,
        &["add", "item", "demo_x", "--set", "novalue"],
    ));
    assert!(err.contains("key=value"), "{err}");
    assert_eq!(std::fs::read(p.join("ummp-mod.toml")).unwrap(), manifest);
    assert!(!p
        .join("src/main/resources/assets/demo_widget/textures/block/demo_block.png")
        .exists());
}

#[test]
fn hand_edit_exits_with_files_named() {
    let tmp = tempfile::tempdir().unwrap();
    let p = new_mod(tmp.path());
    ok(&feature(tmp.path(), &p, &["add", "item", "demo_gem"]));
    let content = p.join("src/main/java/com/example/demowidget/DemoWidgetContent.java");
    std::fs::write(
        &content,
        std::fs::read_to_string(&content).unwrap() + "// mine\n",
    )
    .unwrap();
    let err = fails_with_5(&feature(tmp.path(), &p, &["add", "block", "demo_block"]));
    assert!(
        err.contains("DemoWidgetContent.java") && err.contains("--force"),
        "{err}"
    );
    ok(&feature(
        tmp.path(),
        &p,
        &["add", "block", "demo_block", "--force"],
    ));
}

#[test]
fn json_list_output() {
    let tmp = tempfile::tempdir().unwrap();
    let p = new_mod(tmp.path());
    ok(&feature(tmp.path(), &p, &["add", "item", "demo_gem"]));
    let o = ummp(
        &[
            "--json",
            "feature",
            "list",
            "--project",
            p.to_str().unwrap(),
        ],
        tmp.path(),
    );
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let f = &v["result"]["features"][0];
    assert_eq!(f["kind"], "item");
    assert_eq!(f["id"], "demo_gem");
    assert_eq!(f["props"]["stack_size"], 64);
}
