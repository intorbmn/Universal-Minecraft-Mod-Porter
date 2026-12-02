//! The manual skeleton build matrix must build every era that `ummp new` can create.

const WORKFLOW: &str = include_str!("../../.github/workflows/skeleton-build.yml");
const ERAS: &str = include_str!("../../core/skeletons/eras.toml");

fn era_ids() -> Vec<&'static str> {
    ERAS.lines()
        .filter_map(|line| line.trim().strip_prefix("id = \""))
        .map(|rest| rest.trim_end_matches('"'))
        .collect()
}

#[test]
fn workflow_covers_every_era() {
    let ids = era_ids();
    assert!(ids.len() >= 9, "eras.toml parse found {ids:?}");
    for id in &ids {
        assert!(
            WORKFLOW.contains(&format!("- era: {id}\n")),
            "skeleton-build.yml has no matrix entry for era {id}"
        );
    }
    let entries = WORKFLOW.matches("- era: ").count();
    assert_eq!(
        entries,
        ids.len(),
        "matrix has eras that eras.toml does not"
    );
}

#[test]
fn workflow_is_manual_and_builds_with_gradle() {
    for fragment in [
        "workflow_dispatch",
        "actions/setup-java",
        "scripts/skeleton-build.sh",
    ] {
        assert!(WORKFLOW.contains(fragment), "missing {fragment}");
    }
}
