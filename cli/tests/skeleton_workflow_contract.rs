//! The manual skeleton build matrix must build every era that `ummp new` can create.

const WORKFLOW: &str = include_str!("../../.github/workflows/skeleton-build.yml");
const VERSIONS: &str = include_str!("../../core/skeletons/versions.toml");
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

#[test]
fn every_fallback_entry_is_built_offline() {
    let mut loader = "";
    let mut n = 0;
    for line in VERSIONS.lines().map(str::trim) {
        if let Some(l) = line.strip_prefix("loader = \"") {
            loader = l.trim_end_matches('"');
        } else if let Some(mc) = line.strip_prefix("minecraft = \"") {
            let mc = mc.trim_end_matches('"');
            let row = format!("- fallback: {loader}\n            mc: \"{mc}\"\n");
            assert!(
                WORKFLOW.contains(&row),
                "no offline build for {loader} {mc}"
            );
            n += 1;
        }
    }
    assert!(n >= 5, "parsed only {n} fallback entries");
    assert!(WORKFLOW.contains("--offline") || WORKFLOW.contains(" offline"));
}

const FEATURE_ERAS: &str = include_str!("../../core/features/eras.toml");

#[test]
fn every_feature_era_is_built() {
    let ids: Vec<&str> = FEATURE_ERAS
        .lines()
        .filter_map(|line| line.trim().strip_prefix("id = \""))
        .map(|rest| rest.trim_end_matches('"'))
        .collect();
    assert!(ids.len() >= 9, "parsed {ids:?}");
    for id in &ids {
        assert!(
            WORKFLOW.contains(&format!("- feature_era: {id}\n")),
            "no features build for era {id}"
        );
    }
    for row in WORKFLOW
        .lines()
        .filter_map(|l| l.trim().strip_prefix("- feature_era: "))
    {
        assert!(
            ids.contains(&row),
            "workflow builds unknown feature era {row}"
        );
    }
    assert!(
        WORKFLOW.contains("features"),
        "the job must run the script in features mode"
    );
}
