//! Plugin index (Phase 14.E, ADR 0024): find a plugin in a `plugins.toml`, check the
//! downloaded archive against the index, and install it into the plugins folder.
//!
//! Nothing here runs a plugin and nothing here downloads: the caller fetches the bytes. The
//! install is two steps (`prepare_install` reads and validates, `PreparedInstall::apply`
//! writes) so the CLI can show the manifest and ask before any file is written.

use crate::filesystem::resolve_within;
use crate::plugins::{PluginKind, PluginManifest, PLUGIN_API, PLUGIN_MANIFEST};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

pub const INDEX_SCHEMA: i64 = 1;
/// Largest archive and largest unpacked size accepted; a plugin is a few small files.
pub const MAX_ARCHIVE_BYTES: usize = 64 * 1024 * 1024;
const MAX_UNPACKED_BYTES: u64 = 256 * 1024 * 1024;
const MAX_FILES: usize = 2000;

#[derive(Debug, thiserror::Error)]
pub enum IndexError {
    #[error("plugin index: {0}")]
    Parse(String),
    #[error("plugin index schema {found} is not supported (expected {INDEX_SCHEMA})")]
    Schema { found: i64 },
    #[error("plugin index entry `{name}`: {message}")]
    Entry { name: String, message: String },
    #[error("no plugin named `{0}` in the index")]
    NotFound(String),
    #[error("sha256 mismatch for `{name}`: the index says {expected}, the download is {actual}")]
    HashMismatch {
        name: String,
        expected: String,
        actual: String,
    },
    #[error("plugin `{name}` needs plugin API {found}; this UMMP supports API {supported}")]
    Api {
        name: String,
        found: u32,
        supported: u32,
    },
    #[error("plugin archive: {0}")]
    Archive(String),
    #[error("plugin `{0}` is already installed; remove its folder first")]
    Exists(String),
    #[error("plugin install I/O: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexEntry {
    pub name: String,
    pub version: String,
    /// Where the plugin's source lives, for the user to read before trusting it.
    pub repo: String,
    /// The release asset (a `.zip` with `ummp-plugin.toml` at its root).
    pub url: String,
    pub sha256: String,
    pub ummp_api: u32,
    #[serde(default)]
    pub description: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawIndex {
    schema: i64,
    #[serde(default)]
    plugin: Vec<IndexEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginIndex {
    pub plugins: Vec<IndexEntry>,
}

/// Only https is fetched, except plain http to this machine (a local test server).
#[must_use]
pub fn url_allowed(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    url.strip_prefix("http://").is_some_and(|rest| {
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
        let name = if host.starts_with('[') {
            host.split(']').next().map_or("", |h| &h[1..])
        } else {
            host.split(':').next().unwrap_or("")
        };
        matches!(name, "127.0.0.1" | "localhost" | "::1")
    })
}

fn bad(name: &str, message: impl Into<String>) -> IndexError {
    IndexError::Entry {
        name: name.to_string(),
        message: message.into(),
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// Parse and check a `plugins.toml`. Unknown keys, duplicate names, malformed hashes and
/// URLs that are not https are errors, not warnings: the index is what the user trusts.
pub fn parse_index(text: &str) -> Result<PluginIndex, IndexError> {
    let raw: RawIndex = toml::from_str(text).map_err(|e| IndexError::Parse(e.to_string()))?;
    if raw.schema != INDEX_SCHEMA {
        return Err(IndexError::Schema { found: raw.schema });
    }
    let mut seen = std::collections::HashSet::new();
    for p in &raw.plugin {
        if !valid_name(&p.name) {
            return Err(bad(
                &p.name,
                "name must be 1-64 characters of a-z, 0-9, - or _",
            ));
        }
        if !seen.insert(p.name.clone()) {
            return Err(bad(&p.name, "listed twice"));
        }
        if p.sha256.len() != 64 || !p.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(bad(&p.name, "sha256 must be 64 hex characters"));
        }
        if !url_allowed(&p.url) {
            return Err(bad(&p.name, "url must be https"));
        }
        if p.version.trim().is_empty() || p.repo.trim().is_empty() {
            return Err(bad(&p.name, "version and repo are required"));
        }
    }
    Ok(PluginIndex {
        plugins: raw.plugin,
    })
}

impl PluginIndex {
    /// Entries whose name or description contains `query` (case-insensitive); all when empty.
    #[must_use]
    pub fn search(&self, query: &str) -> Vec<&IndexEntry> {
        let q = query.trim().to_lowercase();
        self.plugins
            .iter()
            .filter(|p| {
                q.is_empty()
                    || p.name.to_lowercase().contains(&q)
                    || p.description.to_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn find(&self, name: &str) -> Result<&IndexEntry, IndexError> {
        self.plugins
            .iter()
            .find(|p| p.name == name)
            .ok_or_else(|| IndexError::NotFound(name.to_string()))
    }
}

impl IndexEntry {
    /// Refuse a plugin built for another plugin API before anything is downloaded.
    pub fn check_api(&self) -> Result<(), IndexError> {
        if self.ummp_api == PLUGIN_API {
            Ok(())
        } else {
            Err(IndexError::Api {
                name: self.name.clone(),
                found: self.ummp_api,
                supported: PLUGIN_API,
            })
        }
    }
}

/// A checked archive, ready to be written. Holds the files in memory (the archive is capped).
#[derive(Debug)]
pub struct PreparedInstall {
    pub name: String,
    pub version: String,
    pub kind: PluginKind,
    pub command: Vec<String>,
    files: Vec<(PathBuf, Vec<u8>, Option<u32>)>,
}

impl PreparedInstall {
    #[must_use]
    pub const fn file_count(&self) -> usize {
        self.files.len()
    }

    #[must_use]
    pub fn total_bytes(&self) -> usize {
        self.files.iter().map(|(_, c, _)| c.len()).sum()
    }

    /// Write the plugin to `<plugins_root>/<name>`. Refuses an existing folder. The files are
    /// written to a scratch folder first, so a failure leaves nothing half-installed.
    pub fn apply(&self, plugins_root: &Path) -> Result<PathBuf, IndexError> {
        let dest = plugins_root.join(&self.name);
        if dest.exists() {
            return Err(IndexError::Exists(self.name.clone()));
        }
        std::fs::create_dir_all(plugins_root)?;
        let scratch = tempfile::Builder::new()
            .prefix(".ummp-install-")
            .tempdir_in(plugins_root)?;
        for (rel, content, mode) in &self.files {
            let target = resolve_within(scratch.path(), rel)
                .map_err(|e| IndexError::Archive(format!("{}: {e}", rel.display())))?;
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&target, content)?;
            #[cfg(unix)]
            if let Some(mode) = mode {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&target, std::fs::Permissions::from_mode(mode & 0o777))?;
            }
            #[cfg(not(unix))]
            let _ = mode;
        }
        std::fs::rename(scratch.keep(), &dest)?;
        Ok(dest)
    }
}

/// Lowercase hex SHA-256, the form `plugins.toml` lists.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    Sha256::digest(bytes)
        .iter()
        .fold(String::with_capacity(64), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

fn is_symlink(mode: Option<u32>) -> bool {
    mode.is_some_and(|m| m & 0o170_000 == 0o120_000)
}

/// Check a downloaded archive against its index entry and read it.
///
/// Order matters: the API and the hash are checked first, so an archive that is not the one the
/// index names is never opened. Nothing is written and nothing is executed.
pub fn prepare_install(entry: &IndexEntry, archive: &[u8]) -> Result<PreparedInstall, IndexError> {
    entry.check_api()?;
    if archive.len() > MAX_ARCHIVE_BYTES {
        return Err(IndexError::Archive(format!(
            "archive is larger than {MAX_ARCHIVE_BYTES} bytes"
        )));
    }
    let actual = sha256_hex(archive);
    if !actual.eq_ignore_ascii_case(&entry.sha256) {
        return Err(IndexError::HashMismatch {
            name: entry.name.clone(),
            expected: entry.sha256.to_lowercase(),
            actual,
        });
    }
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(archive))
        .map_err(|e| IndexError::Archive(e.to_string()))?;
    if zip.len() > MAX_FILES {
        return Err(IndexError::Archive(format!(
            "more than {MAX_FILES} entries"
        )));
    }
    let mut files = Vec::new();
    let mut unpacked = 0u64;
    for i in 0..zip.len() {
        let mut f = zip
            .by_index(i)
            .map_err(|e| IndexError::Archive(e.to_string()))?;
        let raw_name = f.name().map_or_else(
            |_| "<invalid name>".to_string(),
            std::borrow::Cow::into_owned,
        );
        let rel = f
            .enclosed_name()
            .ok_or_else(|| IndexError::Archive(format!("unsafe path `{raw_name}`")))?;
        if f.is_dir() {
            continue;
        }
        if is_symlink(f.unix_mode()) {
            return Err(IndexError::Archive(format!("`{raw_name}` is a symlink")));
        }
        if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
            return Err(IndexError::Archive(format!("unsafe path `{raw_name}`")));
        }
        unpacked += f.size();
        if unpacked > MAX_UNPACKED_BYTES {
            return Err(IndexError::Archive("unpacked size is too large".into()));
        }
        let mode = f.unix_mode();
        let mut content = Vec::new();
        f.by_ref()
            .take(MAX_UNPACKED_BYTES + 1)
            .read_to_end(&mut content)?;
        files.push((rel, content, mode));
    }
    let manifest_bytes = files
        .iter()
        .find(|(p, _, _)| p == Path::new(PLUGIN_MANIFEST))
        .map(|(_, c, _)| c.clone())
        .ok_or_else(|| IndexError::Archive(format!("{PLUGIN_MANIFEST} is missing at the root")))?;
    let manifest: PluginManifest = toml::from_str(
        std::str::from_utf8(&manifest_bytes)
            .map_err(|_| IndexError::Archive(format!("{PLUGIN_MANIFEST} is not UTF-8")))?,
    )
    .map_err(|e| IndexError::Archive(format!("{PLUGIN_MANIFEST}: {e}")))?;
    if manifest.name != entry.name || manifest.version != entry.version {
        return Err(IndexError::Archive(format!(
            "the archive holds {} {} but the index lists {} {}",
            manifest.name, manifest.version, entry.name, entry.version
        )));
    }
    if manifest.ummp_api != PLUGIN_API {
        return Err(IndexError::Api {
            name: manifest.name,
            found: manifest.ummp_api,
            supported: PLUGIN_API,
        });
    }
    let program = manifest
        .command
        .first()
        .map(|c| c.trim_start_matches("./").to_string())
        .filter(|c| !c.is_empty())
        .ok_or_else(|| IndexError::Archive("manifest has no command".into()))?;
    if !files.iter().any(|(p, _, _)| p == Path::new(&program)) {
        return Err(IndexError::Archive(format!(
            "the command `{program}` is not in the archive"
        )));
    }
    Ok(PreparedInstall {
        name: manifest.name,
        version: manifest.version,
        kind: manifest.kind,
        command: manifest.command,
        files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn manifest(name: &str, version: &str, api: u32) -> String {
        format!(
            "name = \"{name}\"\nversion = \"{version}\"\nkind = \"adapter\"\ncommand = [\"./run.sh\"]\nummp_api = {api}\n"
        )
    }

    fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut w = zip::ZipWriter::new(std::io::Cursor::new(&mut out));
            let opts = zip::write::SimpleFileOptions::default().unix_permissions(0o755);
            for (name, body) in files {
                w.start_file(*name, opts).unwrap();
                w.write_all(body.as_bytes()).unwrap();
            }
            w.finish().unwrap();
        }
        out
    }

    fn good_zip() -> Vec<u8> {
        zip_of(&[
            (PLUGIN_MANIFEST, &manifest("demo-renamer", "0.1.0", 1)),
            ("run.sh", "#!/bin/sh\n"),
        ])
    }

    fn entry_for(bytes: &[u8]) -> IndexEntry {
        IndexEntry {
            name: "demo-renamer".into(),
            version: "0.1.0".into(),
            repo: "https://example.invalid/demo".into(),
            url: "https://example.invalid/demo.zip".into(),
            sha256: sha256_hex(bytes),
            ummp_api: 1,
            description: "Renames DemoWidget to DemoGadget".into(),
        }
    }

    const INDEX: &str = r#"
schema = 1
[[plugin]]
name = "demo-renamer"
version = "0.1.0"
repo = "https://example.invalid/demo"
url = "https://example.invalid/demo.zip"
sha256 = "0000000000000000000000000000000000000000000000000000000000000000"
ummp_api = 1
description = "Renames DemoWidget"
"#;

    #[test]
    fn index_parses_and_searches() {
        let idx = parse_index(INDEX).unwrap();
        assert_eq!(idx.search("gadget").len(), 0);
        assert_eq!(idx.search("WIDGET").len(), 1);
        assert_eq!(idx.search("").len(), 1);
        assert!(idx.find("demo-renamer").is_ok());
        assert!(matches!(idx.find("nope"), Err(IndexError::NotFound(_))));
    }

    #[test]
    fn index_rejects_bad_schema_duplicates_hashes_and_urls() {
        assert!(matches!(
            parse_index("schema = 2"),
            Err(IndexError::Schema { found: 2 })
        ));
        let dup = format!("{INDEX}{}", INDEX.replace("schema = 1", ""));
        assert!(parse_index(&dup).is_err());
        assert!(parse_index(&INDEX.replace("0000000000", "zz")).is_err());
        let plain_http =
            INDEX.replace("https://example.invalid/demo.zip", "http://evil.test/a.zip");
        assert!(parse_index(&plain_http).is_err());
        assert!(parse_index(&INDEX.replace("ummp_api = 1", "ummp_api = 1\nextra = 1")).is_err());
        assert!(url_allowed("http://127.0.0.1:8080/x"));
        assert!(url_allowed("http://localhost/x"));
        assert!(!url_allowed("http://127.0.0.1.evil.test/x"));
        assert!(!url_allowed("http://evil.test/x"));
    }

    // ★ A download that is not the file the index names is refused before it is opened.
    #[test]
    fn hash_mismatch_is_refused() {
        let good = good_zip();
        let entry = entry_for(&good);
        let tampered = zip_of(&[
            (PLUGIN_MANIFEST, &manifest("demo-renamer", "0.1.0", 1)),
            ("run.sh", "#!/bin/sh\necho changed\n"),
        ]);
        match prepare_install(&entry, &tampered) {
            Err(IndexError::HashMismatch {
                expected, actual, ..
            }) => {
                assert_eq!(expected, entry.sha256);
                assert_ne!(expected, actual);
            }
            other => panic!("expected a hash mismatch, got {other:?}"),
        }
        assert!(prepare_install(&entry, &good).is_ok());
    }

    // ★ A plugin built for another plugin API is refused, even with a matching hash.
    #[test]
    fn incompatible_api_is_refused() {
        let zip = zip_of(&[
            (PLUGIN_MANIFEST, &manifest("demo-renamer", "0.1.0", 2)),
            ("run.sh", ""),
        ]);
        let mut entry = entry_for(&zip);
        assert!(matches!(
            prepare_install(&entry, &zip),
            Err(IndexError::Api { found: 2, .. })
        ));
        // The index's own claim is checked too, before a download.
        entry.ummp_api = 2;
        assert!(matches!(entry.check_api(), Err(IndexError::Api { .. })));
    }

    #[test]
    fn archive_must_match_the_index_entry() {
        let zip = zip_of(&[
            (PLUGIN_MANIFEST, &manifest("other-plugin", "0.1.0", 1)),
            ("run.sh", ""),
        ]);
        let entry = entry_for(&zip);
        assert!(matches!(
            prepare_install(&entry, &zip),
            Err(IndexError::Archive(m)) if m.contains("other-plugin")
        ));
        let no_command = zip_of(&[(PLUGIN_MANIFEST, &manifest("demo-renamer", "0.1.0", 1))]);
        assert!(prepare_install(&entry_for(&no_command), &no_command).is_err());
    }

    #[test]
    fn archive_paths_cannot_escape() {
        let zip = zip_of(&[
            (PLUGIN_MANIFEST, &manifest("demo-renamer", "0.1.0", 1)),
            ("run.sh", ""),
            ("../evil.txt", "x"),
        ]);
        assert!(matches!(
            prepare_install(&entry_for(&zip), &zip),
            Err(IndexError::Archive(m)) if m.contains("unsafe")
        ));
    }

    #[test]
    fn apply_writes_the_plugin_once_and_keeps_the_exec_bit() {
        let zip = good_zip();
        let prepared = prepare_install(&entry_for(&zip), &zip).unwrap();
        assert_eq!(prepared.file_count(), 2);
        let root = tempfile::tempdir().unwrap();
        let dest = prepared.apply(root.path()).unwrap();
        assert!(dest.join(PLUGIN_MANIFEST).is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dest.join("run.sh"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o100, 0o100);
        }
        assert!(matches!(
            prepared.apply(root.path()),
            Err(IndexError::Exists(_))
        ));
        // No scratch folder is left behind.
        let leftovers: Vec<_> = std::fs::read_dir(root.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(leftovers, vec!["demo-renamer".to_string()]);
    }
}
