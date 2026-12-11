//! Phase 9 `port`: source in (folder or zip) → ported source out; the input never changes.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use ummp_core::knowledge::KnowledgeBase;
use ummp_core::port::{port, PortOptions};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/loader/fabric-src")
}

fn read_tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    ummp_core::checkpoint::collect_files(root)
        .unwrap()
        .into_iter()
        .map(|r| (r.clone(), std::fs::read(root.join(&r)).unwrap()))
        .collect()
}

fn kb(dir: &Path) -> KnowledgeBase {
    KnowledgeBase::open(&dir.join("kb.db")).unwrap()
}

fn opts(input: PathBuf, output: PathBuf) -> PortOptions {
    PortOptions {
        input,
        output: Some(output),
        to: "1.21.1".into(),
        loader: Some("neoforge".into()),
        from: Some("1.21.1".into()),
        zip: false,
        min_confidence: 0.8,
        lookup: None,
    }
}

fn zip_of(root: &Path, prefix: &str, extra: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let o = zip::write::SimpleFileOptions::default();
        for (rel, data) in read_tree(root) {
            let name = format!("{prefix}{}", rel.to_string_lossy().replace('\\', "/"));
            z.start_file(name, o).unwrap();
            z.write_all(&data).unwrap();
        }
        for (name, data) in extra {
            z.start_file(*name, o).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap();
    }
    buf.into_inner()
}

const DESC: &str = "src/main/resources/META-INF/neoforge.mods.toml";

#[test]
fn port_folder_leaves_input_identical() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("in");
    for (rel, data) in read_tree(&fixture()) {
        let p = input.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, data).unwrap();
    }
    let before = read_tree(&input);
    let out = d.path().join("out");
    let r = port(&opts(input.clone(), out.clone()), &kb(d.path())).unwrap();
    assert_eq!(r.output, out);
    assert_eq!(read_tree(&input), before, "input must not change");
    assert!(out.join(DESC).exists());
    assert!(!out.join("src/main/resources/fabric.mod.json").exists());
    let report = std::fs::read_to_string(out.join("UMMP_REPORT.md")).unwrap();
    assert!(report.contains("## Technologies"), "{report}");
    assert!(report.contains("DemoEvents.java"), "{report}");
    assert!(r.zip.is_none());
}

#[test]
fn port_zip_input() {
    let d = tempfile::tempdir().unwrap();
    let zip = d.path().join("demowidget-src.zip");
    std::fs::write(&zip, zip_of(&fixture(), "demowidget-src/", &[])).unwrap();
    let out = d.path().join("out");
    port(&opts(zip, out.clone()), &kb(d.path())).unwrap();
    assert!(
        out.join(DESC).exists(),
        "{:?}",
        read_tree(&out).keys().collect::<Vec<_>>()
    );
    assert!(out
        .join("src/main/java/com/example/demo/UmmpNeoForgeEntry.java")
        .exists());
}

#[test]
fn port_rejects_zip_slip() {
    let d = tempfile::tempdir().unwrap();
    let zip = d.path().join("evil.zip");
    std::fs::write(&zip, zip_of(&fixture(), "", &[("../evil.txt", b"x")])).unwrap();
    let out = d.path().join("out");
    let err = port(&opts(zip, out.clone()), &kb(d.path())).unwrap_err();
    assert!(err.to_string().contains("evil.txt"), "{err}");
    assert!(!d.path().join("evil.txt").exists());
    assert!(!out.exists());
}

#[test]
fn port_writes_zip() {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("out");
    let mut options = opts(fixture(), out);
    options.zip = true;
    let result = port(&options, &kb(d.path())).unwrap();
    let zip_path = result.zip.expect("zip written");
    assert_eq!(zip_path, d.path().join("out.zip"));
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&zip_path).unwrap()).unwrap();
    let mut text = String::new();
    archive
        .by_name(DESC)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    assert!(text.contains("modId = \"demowidget\""));
    assert!(archive.by_name("UMMP_REPORT.md").is_ok());
}

#[test]
fn port_refuses_non_empty_output() {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("keep.txt"), "mine").unwrap();
    let err = port(&opts(fixture(), out.clone()), &kb(d.path())).unwrap_err();
    assert!(err.to_string().contains("not empty"), "{err}");
    assert_eq!(
        std::fs::read_to_string(out.join("keep.txt")).unwrap(),
        "mine"
    );
}

/// Multi-loader repositories (Clumps): porting one loader folder leaves the shared code and
/// versions behind, so the report must say the output cannot build alone.
#[test]
fn port_of_a_subproject_warns_that_it_cannot_build_alone() {
    let t = tempfile::tempdir().unwrap();
    let repo = t.path().join("repo");
    let sub = repo.join("fabric");
    for rel in ummp_core::checkpoint::collect_files(&fixture()).unwrap() {
        let dest = sub.join(&rel);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::copy(fixture().join(&rel), dest).unwrap();
    }
    std::fs::write(repo.join("settings.gradle"), "include 'common', 'fabric'\n").unwrap();
    let _ = std::fs::remove_file(sub.join("settings.gradle"));
    let r = port(&opts(sub, t.path().join("out")), &kb(t.path())).unwrap();
    assert!(
        r.report
            .warnings
            .iter()
            .any(|w| w.contains("subproject") && w.contains("cannot build")),
        "{:?}",
        r.report.warnings
    );
    // A standalone project gets no such warning.
    let alone = port(&opts(fixture(), t.path().join("out2")), &kb(t.path())).unwrap();
    assert!(!alone
        .report
        .warnings
        .iter()
        .any(|w| w.contains("subproject")));
}

/// `ummp port` looks the loader and Fabric API versions up online, like `ummp new`.
#[test]
fn port_uses_looked_up_loader_versions() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let mut o = opts(fixture(), out.clone());
    o.loader = Some("fabric".into());
    o.to = "1.21.4".into();
    o.lookup = Some(ummp_core::port::VersionLookup(std::sync::Arc::new(
        |l, mc| {
            assert_eq!((l.to_string().as_str(), mc), ("fabric", "1.21.4"));
            Ok(("0.99.1".into(), Some("0.120.0+1.21.4".into())))
        },
    )));
    port(&o, &kb(dir.path())).unwrap();
    let props = std::fs::read_to_string(out.join("gradle.properties")).unwrap();
    assert!(props.contains("loader_version=0.99.1"), "{props}");

    // A failed lookup is reported, and the port still runs.
    let out2 = dir.path().join("out2");
    let mut o2 = opts(fixture(), out2);
    o2.loader = Some("fabric".into());
    o2.to = "1.21.4".into();
    o2.lookup = Some(ummp_core::port::VersionLookup(std::sync::Arc::new(
        |_, _| Err("offline".into()),
    )));
    let r = port(&o2, &kb(dir.path())).unwrap();
    assert!(r
        .report
        .warnings
        .iter()
        .any(|w| w.contains("lookup") && w.contains("offline")));
}
