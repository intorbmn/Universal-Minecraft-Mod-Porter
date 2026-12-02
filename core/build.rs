//! Embeds every file under `skeletons/<era>/files/` (Phase 15.A, ADR 0026) so adding or
//! editing a skeleton needs no Rust change.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let root = manifest.join("skeletons");
    println!("cargo:rerun-if-changed={}", root.display());

    let mut table = String::from("&[\n");
    let mut eras: Vec<PathBuf> = std::fs::read_dir(&root)
        .map(|it| {
            it.flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect()
        })
        .unwrap_or_default();
    eras.sort();
    for era in eras {
        let name = era.file_name().unwrap().to_string_lossy().into_owned();
        let files_dir = era.join("files");
        let mut files = Vec::new();
        walk(&files_dir, &mut files);
        files.sort();
        for file in files {
            println!("cargo:rerun-if-changed={}", file.display());
            let rel = file
                .strip_prefix(&files_dir)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            writeln!(
                table,
                "    ({name:?}, {rel:?}, include_bytes!({:?}) as &[u8]),",
                file.display().to_string()
            )
            .unwrap();
        }
    }
    table.push(']');
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets it"));
    std::fs::write(out.join("skeleton_files.rs"), table).expect("write generated table");
}
