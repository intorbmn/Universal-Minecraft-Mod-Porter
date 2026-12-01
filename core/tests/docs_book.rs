//! The documentation book (Phase 14.H): `docs/SUMMARY.md` lists real pages, every decision record
//! is listed, and every relative link between pages resolves to a page that is in the book.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn docs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("docs")
}

/// Link targets of the form `](target)`, anchors and queries removed, external links skipped.
fn local_links(markdown: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_fence = false;
    for line in markdown.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
        }
        if in_fence {
            continue;
        }
        let mut rest = line;
        while let Some(i) = rest.find("](") {
            rest = &rest[i + 2..];
            let Some(end) = rest.find(')') else { break };
            let target = rest[..end].split(['#', '?']).next().unwrap_or("").trim();
            if !target.is_empty() && !target.contains("://") && !target.starts_with("mailto:") {
                out.push(target.to_string());
            }
            rest = &rest[end..];
        }
    }
    out
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            std::path::Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            std::path::Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

fn listed_pages() -> BTreeSet<PathBuf> {
    let summary = std::fs::read_to_string(docs().join("SUMMARY.md")).unwrap();
    local_links(&summary)
        .into_iter()
        .map(|l| normalize(Path::new(&l)))
        .collect()
}

#[test]
fn every_page_in_the_summary_exists() {
    for page in listed_pages() {
        assert!(
            docs().join(&page).is_file(),
            "SUMMARY.md lists a missing page: {}",
            page.display()
        );
    }
}

#[test]
fn every_decision_record_is_listed() {
    let listed = listed_pages();
    for entry in std::fs::read_dir(docs().join("decisions")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if Path::new(&name).extension().is_some_and(|e| e == "md") {
            let rel = Path::new("decisions").join(&name);
            assert!(
                listed.contains(&rel),
                "decisions/{name} is not in docs/SUMMARY.md"
            );
        }
    }
}

#[test]
fn links_between_pages_resolve_to_pages_in_the_book() {
    let listed = listed_pages();
    let mut broken = Vec::new();
    for page in &listed {
        let text = std::fs::read_to_string(docs().join(page)).unwrap();
        let dir = page.parent().unwrap_or_else(|| Path::new(""));
        for link in local_links(&text) {
            if Path::new(&link).extension().is_none_or(|e| e != "md") {
                continue;
            }
            let target = normalize(&dir.join(&link));
            if target.starts_with("..") || !listed.contains(&target) {
                broken.push(format!("{} -> {}", page.display(), link));
            }
        }
    }
    assert!(
        broken.is_empty(),
        "links that would break in the book:\n{}",
        broken.join("\n")
    );
}
