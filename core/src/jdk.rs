//! Finding JDKs and choosing one for a Minecraft version (Phase 15.C, ADR 0029).
//!
//! Detection only reads folders: no process is started, nothing is downloaded, installed or
//! deleted. A folder counts as a JDK when it has a `release` file with `JAVA_VERSION` and
//! both `bin/java` and `bin/javac` (Gradle needs a JDK, not a JRE).

use serde::Serialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum JdkError {
    #[error("{0} is not a folder")]
    NotAFolder(PathBuf),
    #[error("{0} has no `release` file with JAVA_VERSION; choose the JDK's top folder (the one that contains bin and release)")]
    NoRelease(PathBuf),
    #[error("{0} has no bin/javac: it is a JRE, but building mods needs a JDK")]
    NotAJdk(PathBuf),
    #[error("{path}: cannot read Java version '{version}'")]
    BadVersion { path: PathBuf, version: String },
}

/// Where a JDK was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JdkSource {
    JavaHome,
    Path,
    Standard,
    Added,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Jdk {
    pub path: PathBuf,
    pub version: String,
    pub major: u32,
    pub vendor: Option<String>,
    pub source: JdkSource,
}

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

fn release_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == key).then(|| v.trim().trim_matches('"').to_string())
    })
}

/// `21.0.2` → 21, `1.8.0_392` → 8, `17` → 17.
fn major_of(version: &str) -> Option<u32> {
    let mut parts = version.split(['.', '_', '-', '+']);
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 {
        parts.next()?.parse().ok()
    } else {
        Some(first)
    }
}

/// Reads a JDK folder. The source is `Added`; detection overwrites it.
pub fn inspect(path: &Path) -> Result<Jdk, JdkError> {
    if !path.is_dir() {
        return Err(JdkError::NotAFolder(path.to_path_buf()));
    }
    let release = std::fs::read_to_string(path.join("release")).ok();
    let version = release
        .as_deref()
        .and_then(|r| release_value(r, "JAVA_VERSION"))
        .ok_or_else(|| JdkError::NoRelease(path.to_path_buf()))?;
    if !path.join("bin").join(exe("java")).is_file()
        || !path.join("bin").join(exe("javac")).is_file()
    {
        return Err(JdkError::NotAJdk(path.to_path_buf()));
    }
    let major = major_of(&version).ok_or_else(|| JdkError::BadVersion {
        path: path.to_path_buf(),
        version: version.clone(),
    })?;
    Ok(Jdk {
        path: path.to_path_buf(),
        version,
        major,
        vendor: release
            .as_deref()
            .and_then(|r| release_value(r, "IMPLEMENTOR")),
        source: JdkSource::Added,
    })
}

/// Where to look; [`DetectEnv::system`] reads the real environment, tests use fake folders.
#[derive(Debug, Clone, Default)]
pub struct DetectEnv {
    pub java_home: Option<PathBuf>,
    /// Folders from `PATH`; a `java` in one of them points at `<jdk>/bin`.
    pub path_dirs: Vec<PathBuf>,
    /// Folders whose children are JDK folders (for example `C:\Program Files\Java`).
    pub roots: Vec<PathBuf>,
}

impl DetectEnv {
    /// `JAVA_HOME`, `PATH` and the standard install folders of this OS. `UMMP_JDK_ROOTS` (a
    /// path list) replaces the standard folders, for unusual install locations.
    #[must_use]
    pub fn system() -> Self {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);
        let mut roots: Vec<PathBuf> = Vec::new();
        if cfg!(windows) {
            for var in ["ProgramFiles", "ProgramFiles(x86)"] {
                if let Some(pf) = std::env::var_os(var).map(PathBuf::from) {
                    for vendor in [
                        "Java",
                        "Eclipse Adoptium",
                        "Microsoft",
                        "Zulu",
                        "Amazon Corretto",
                        "BellSoft",
                        "Semeru",
                    ] {
                        roots.push(pf.join(vendor));
                    }
                }
            }
        } else if cfg!(target_os = "macos") {
            roots.push(PathBuf::from("/Library/Java/JavaVirtualMachines"));
        } else {
            roots.push(PathBuf::from("/usr/lib/jvm"));
        }
        if let Some(h) = home {
            roots.push(h.join(".jdks"));
        }
        if let Some(custom) = std::env::var_os("UMMP_JDK_ROOTS") {
            roots = std::env::split_paths(&custom).collect();
        }
        Self {
            java_home: std::env::var_os("JAVA_HOME").map(PathBuf::from),
            path_dirs: std::env::var_os("PATH")
                .map(|p| std::env::split_paths(&p).collect())
                .unwrap_or_default(),
            roots,
        }
    }
}

/// The JDK folder for a candidate: itself, or `Contents/Home` inside a macOS bundle.
fn jdk_dir(candidate: &Path) -> PathBuf {
    let mac = candidate.join("Contents").join("Home");
    if mac.join("release").is_file() {
        mac
    } else {
        candidate.to_path_buf()
    }
}

/// Every JDK found, once each (by canonical folder), in source order.
#[must_use]
pub fn detect(env: &DetectEnv) -> Vec<Jdk> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let mut take = |dir: PathBuf, source: JdkSource| {
        let dir = jdk_dir(&dir);
        let key = std::fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
        if seen.contains(&key) {
            return;
        }
        if let Ok(mut j) = inspect(&dir) {
            seen.insert(key);
            j.source = source;
            out.push(j);
        }
    };
    if let Some(h) = &env.java_home {
        take(h.clone(), JdkSource::JavaHome);
    }
    for d in &env.path_dirs {
        let java = d.join(exe("java"));
        if java.is_file() {
            // Follow a symlinked java (for example /usr/bin/java) to its JDK.
            let real = std::fs::canonicalize(&java).unwrap_or(java);
            if let Some(jdk) = real.parent().and_then(Path::parent) {
                take(jdk.to_path_buf(), JdkSource::Path);
            }
        }
    }
    for root in &env.roots {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        let mut dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        for d in dirs {
            take(d, JdkSource::Standard);
        }
    }
    out
}

/// A Java major and the first Minecraft version that needs it.
#[derive(Debug, Clone, Serialize)]
pub struct JavaMajor {
    pub major: u32,
    pub from: String,
    /// Human-readable range, for example `1.20.5 – 1.21.x`.
    pub minecraft: &'static str,
}

/// Java majors used by modded Minecraft, oldest first (matches `required_java`).
#[must_use]
pub fn majors() -> Vec<JavaMajor> {
    [
        (8, "1.12", "1.12 – 1.16.5"),
        (16, "1.17", "1.17.x"),
        (17, "1.18", "1.18 – 1.20.4"),
        (21, "1.20.5", "1.20.5 – 1.21.x"),
        (25, "26.1", "26.1 and newer"),
    ]
    .into_iter()
    .map(|(major, from, minecraft)| JavaMajor {
        major,
        from: from.to_string(),
        minecraft,
    })
    .collect()
}

/// What to install for a missing major: UMMP only links, it never downloads.
#[derive(Debug, Clone, Serialize)]
pub struct JdkHint {
    pub vendor: String,
    pub name: String,
    pub url: String,
}

#[must_use]
pub fn hint(major: u32) -> JdkHint {
    JdkHint {
        vendor: "Eclipse Adoptium".into(),
        name: format!("Eclipse Temurin {major} (JDK)"),
        url: format!("https://adoptium.net/temurin/releases/?version={major}"),
    }
}
