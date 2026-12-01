//! `scripts/community-regression.sh` (Phase 14.G) against the real binary and the fixture sources.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

struct Run {
    code: i32,
    summary: String,
    failures: String,
}

fn run(name: &str, cases: &str) -> Run {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("regression-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let cases_file = dir.join("cases.txt");
    std::fs::write(&cases_file, cases).unwrap();
    let out = Command::new("bash")
        .arg(root().join("scripts/community-regression.sh"))
        .arg(env!("CARGO_BIN_EXE_ummp"))
        .arg(&cases_file)
        .arg(root().join("tests/fixtures"))
        .arg(dir.join("summary.md"))
        .arg(dir.join("failures.txt"))
        .output()
        .unwrap();
    Run {
        code: out.status.code().unwrap(),
        summary: std::fs::read_to_string(dir.join("summary.md")).unwrap(),
        failures: std::fs::read_to_string(dir.join("failures.txt")).unwrap(),
    }
}

#[test]
fn the_shipped_fixture_cases_all_match() {
    let cases =
        std::fs::read_to_string(root().join("tests/fixtures/regression/cases.txt")).unwrap();
    let r = run("shipped", &cases);
    assert_eq!(r.code, 0, "{}", r.summary);
    assert!(
        r.summary.contains("0 case(s) changed outcome."),
        "{}",
        r.summary
    );
    assert!(r.failures.is_empty());
}

#[test]
fn a_case_whose_outcome_changed_is_reported_and_fails_the_run() {
    // The downgrade is refused, so expecting "ok" must be flagged; the good case must not be.
    let cases = "good | demo-fabric-mod | --to 1.21.4 | ok\n\
                 changed | demo-fabric-mod | --to 1.20.1 | ok\n";
    let r = run("changed", cases);
    assert_eq!(r.code, 1, "{}", r.summary);
    assert_eq!(r.failures.trim(), "changed");
    assert!(
        r.summary.contains("| good | ok | pass | 0 |"),
        "{}",
        r.summary
    );
    assert!(
        r.summary.contains("| changed | ok | FAIL | 1 |"),
        "{}",
        r.summary
    );
}

#[test]
fn a_case_expected_to_be_refused_but_that_succeeds_is_flagged() {
    let r = run(
        "unexpected-ok",
        "was-refused | demo-fabric-mod | --to 1.21.4 | refuse\n",
    );
    assert_eq!(r.code, 1, "{}", r.summary);
    assert_eq!(r.failures.trim(), "was-refused");
}
