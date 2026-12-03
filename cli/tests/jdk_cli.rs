//! Phase 15.C: `ummp jdk` with fake JDK folders.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

fn fake_jdk(dir: &Path, version: &str) -> PathBuf {
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::write(
        dir.join("release"),
        format!("IMPLEMENTOR=\"Demo Vendor\"\nJAVA_VERSION=\"{version}\"\n"),
    )
    .unwrap();
    for b in ["java", "javac"] {
        std::fs::write(dir.join("bin").join(exe(b)), b"stub").unwrap();
    }
    dir.to_path_buf()
}

/// Runs ummp with no real JDK visible: empty PATH entries, no JAVA_HOME, no standard roots.
fn ummp(data: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ummp"))
        .env("UMMP_DATA_DIR", data)
        .env_remove("JAVA_HOME")
        .env("PATH", data)
        .env("HOME", data)
        .env("UMMP_JDK_ROOTS", data.join("no-roots"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn add_list_which_remove() {
    let t = tempfile::tempdir().unwrap();
    let jdk = fake_jdk(&t.path().join("jdk21"), "21.0.5");
    let o = ummp(t.path(), &["jdk", "which", "--mc", "1.21.1"]);
    assert_eq!(o.status.code(), Some(5));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("Java 21") && err.contains("adoptium.net"),
        "{err}"
    );

    let o = ummp(t.path(), &["jdk", "add", jdk.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let list = String::from_utf8_lossy(&ummp(t.path(), &["jdk", "list"]).stdout).into_owned();
    assert!(
        list.contains("21.0.5") && list.contains("Java 25") && list.contains("adoptium.net"),
        "{list}"
    );
    let which = ummp(t.path(), &["jdk", "which", "--mc", "1.21.1"]);
    assert!(String::from_utf8_lossy(&which.stdout).contains("jdk21"));

    let o = ummp(t.path(), &["--json", "jdk", "list"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["result"]["jdks"][0]["major"], 21);

    assert!(ummp(t.path(), &["jdk", "remove", jdk.to_str().unwrap()])
        .status
        .success());
    assert!(jdk.join("release").is_file(), "remove never deletes files");
    assert_eq!(
        ummp(t.path(), &["jdk", "which", "--mc", "1.21.1"])
            .status
            .code(),
        Some(5)
    );
}

#[test]
fn adding_a_non_jdk_exits_5() {
    let t = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(t.path().join("nothing")).unwrap();
    let o = ummp(
        t.path(),
        &["jdk", "add", t.path().join("nothing").to_str().unwrap()],
    );
    assert_eq!(o.status.code(), Some(5));
    assert!(String::from_utf8_lossy(&o.stderr).contains("release"));
}
