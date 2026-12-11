//! Mod skeletons per loader era (Phase 15.A, ADR 0026): the era table, the embedded
//! template files and the `{{placeholder}}` renderer used to create a new mod project.

use crate::migration::compare_versions;
use serde::Deserialize;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;
use std::sync::OnceLock;

/// The three loaders the Mod Creator supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ModLoader {
    Forge,
    #[serde(rename = "neoforge")]
    NeoForge,
    Fabric,
}

impl fmt::Display for ModLoader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Forge => "forge",
            Self::NeoForge => "neoforge",
            Self::Fabric => "fabric",
        })
    }
}

impl FromStr for ModLoader {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "forge" => Ok(Self::Forge),
            "neoforge" => Ok(Self::NeoForge),
            "fabric" => Ok(Self::Fabric),
            other => Err(format!(
                "unknown loader '{other}' (use forge, neoforge or fabric)"
            )),
        }
    }
}

/// One loader era: Minecraft versions from `min_mc` up to the next era of the same loader.
#[derive(Debug, Clone, Deserialize)]
pub struct Era {
    pub id: String,
    pub loader: ModLoader,
    pub min_mc: String,
    pub java: u32,
    pub gradle: String,
    pub plugin_version: String,
    pub skeleton: String,
    /// Java version the mod is compiled for, when older than the JDK that runs the build.
    #[serde(default)]
    pub release: Option<u32>,
    /// Last Minecraft version the era builds, when its plugin supports only some versions.
    #[serde(default)]
    pub max_mc: Option<String>,
}

impl Era {
    /// The `--release` the mod compiles for (`java` unless the era sets `release`).
    #[must_use]
    pub fn java_release(&self) -> u32 {
        self.release.unwrap_or(self.java)
    }
}

#[derive(Deserialize)]
struct EraFile {
    era: Vec<Era>,
}

const ERAS: &str = include_str!("../skeletons/eras.toml");

/// Every era, in file order.
#[must_use]
pub fn eras() -> &'static [Era] {
    static E: OnceLock<Vec<Era>> = OnceLock::new();
    E.get_or_init(|| {
        toml::from_str::<EraFile>(ERAS)
            .expect("embedded skeletons/eras.toml is valid")
            .era
    })
}

/// The era of `loader` that covers Minecraft `mc`: the one with the greatest `min_mc <= mc`.
#[must_use]
pub fn era_for(loader: ModLoader, mc: &str) -> Option<&'static Era> {
    eras()
        .iter()
        .filter(|e| e.loader == loader)
        .filter(|e| {
            matches!(
                compare_versions(mc, &e.min_mc),
                Some(Ordering::Greater | Ordering::Equal)
            ) && e.max_mc.as_deref().is_none_or(|max| {
                matches!(
                    compare_versions(mc, max),
                    Some(Ordering::Less | Ordering::Equal)
                )
            })
        })
        .max_by(|a, b| compare_versions(&a.min_mc, &b.min_mc).unwrap_or(Ordering::Equal))
}

/// Contents of one skeleton file.
#[derive(Debug, Clone, Copy)]
pub enum SkeletonBody {
    Text(&'static str),
    Binary(&'static [u8]),
}

/// A file of a skeleton, with its path relative to the new project (may hold placeholders).
#[derive(Debug, Clone, Copy)]
pub struct SkeletonFile {
    pub path: &'static str,
    pub body: SkeletonBody,
}

static FILES: &[(&str, &str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/skeleton_files.rs"));

/// Skeleton directory whose files every era shares (Gradle wrapper and scripts).
const COMMON: &str = "common";

/// Every placeholder a skeleton may use; anything else is an error when rendering.
pub const PLACEHOLDERS: &[&str] = &[
    "mod_id",
    "mod_name",
    "package",
    "package_path",
    "main_class",
    "minecraft_version",
    "loader_version",
    "api_version",
    "gradle_version",
    "java_version",
    "java_release",
    "plugin_version",
];

/// The files of `era`'s skeleton plus the shared ones. `.jar` and non-UTF-8 files are binary.
#[must_use]
pub fn skeleton_files(era: &Era) -> Vec<SkeletonFile> {
    FILES
        .iter()
        .filter(|(dir, _, _)| *dir == era.skeleton || *dir == COMMON)
        .map(|(_, path, bytes)| SkeletonFile {
            path,
            body: match std::str::from_utf8(bytes) {
                Ok(text)
                    if !std::path::Path::new(path)
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("jar")) =>
                {
                    SkeletonBody::Text(text)
                }
                _ => SkeletonBody::Binary(bytes),
            },
        })
        .collect()
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SkeletonError {
    #[error("unknown placeholder {{{{{0}}}}}")]
    UnknownPlaceholder(String),
    #[error("unclosed placeholder (missing '}}}}')")]
    Unclosed,
}

/// Replaces every `{{key}}` with `values[key]`. Unknown keys and an unclosed `{{` are errors.
pub fn render(template: &str, values: &BTreeMap<&str, String>) -> Result<String, SkeletonError> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after.find("}}").ok_or(SkeletonError::Unclosed)?;
        let key = after[..end].trim();
        let value = values
            .get(key)
            .ok_or_else(|| SkeletonError::UnknownPlaceholder(key.to_string()))?;
        out.push_str(value);
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build_script::required_java;

    fn values() -> BTreeMap<&'static str, String> {
        BTreeMap::from([("mod_id", "demo_widget".to_string())])
    }

    #[test]
    fn render_replaces_known_placeholders() {
        assert_eq!(
            render("{{mod_id}}:{{ mod_id }}", &values()).unwrap(),
            "demo_widget:demo_widget"
        );
    }

    #[test]
    fn render_rejects_unknown_placeholder() {
        assert_eq!(
            render("id={{nope}}", &values()),
            Err(SkeletonError::UnknownPlaceholder("nope".into()))
        );
    }

    #[test]
    fn render_rejects_unclosed() {
        assert_eq!(
            render("id={{mod_id", &values()),
            Err(SkeletonError::Unclosed)
        );
    }

    #[test]
    fn era_for_picks_the_range() {
        for era in eras() {
            assert_eq!(era_for(era.loader, &era.min_mc).unwrap().id, era.id);
        }
        assert_eq!(
            era_for(ModLoader::Fabric, "1.20.4").unwrap().id,
            "fabric-1.20"
        );
        // Phase 15.G: older Fabric lines build with JDK 17 and compile for their own Java.
        for (mc, id, release) in [
            ("1.16.5", "fabric-1.16", 8),
            ("1.17.1", "fabric-1.17", 16),
            ("1.19.4", "fabric-1.18", 17),
        ] {
            let era = era_for(ModLoader::Fabric, mc).unwrap();
            assert_eq!(
                (era.id.as_str(), era.java, era.java_release()),
                (id, 17, release)
            );
        }
        assert!(
            era_for(ModLoader::Fabric, "1.14.3").is_none(),
            "Mojang names start at 1.14.4"
        );
        assert_eq!(
            era_for(ModLoader::Fabric, "1.15.2").unwrap().id,
            "fabric-1.14"
        );
        assert_eq!(
            era_for(ModLoader::Fabric, "1.21.1").unwrap().id,
            "fabric-1.20.5"
        );
        assert_eq!(era_for(ModLoader::Forge, "26.3").unwrap().id, "forge-26");
        for (mc, id, release) in [("1.17.1", "forge-1.17", 16), ("1.19.4", "forge-1.18", 17)] {
            let era = era_for(ModLoader::Forge, mc).unwrap();
            assert_eq!(
                (era.id.as_str(), era.java, era.java_release()),
                (id, 17, release)
            );
        }
        let era = era_for(ModLoader::Forge, "1.16.5").unwrap();
        assert_eq!((era.id.as_str(), era.java_release()), ("forge-1.16", 8));
        assert_eq!(
            era_for(ModLoader::Forge, "1.15.2").unwrap().id,
            "forge-1.14"
        );
        assert!(era_for(ModLoader::Forge, "1.13.2").is_none());
        assert_eq!(
            era_for(ModLoader::Forge, "1.12.2").unwrap().id,
            "forge-1.12"
        );
        assert!(era_for(ModLoader::Forge, "1.12.1").is_none());
        assert!(era_for(ModLoader::Fabric, "1.11.2").is_none());
        assert!(era_for(ModLoader::NeoForge, "1.20.1").is_none());
    }

    #[test]
    fn eras_do_not_overlap_per_loader() {
        let mut seen = std::collections::HashSet::new();
        for era in eras() {
            assert!(
                seen.insert((era.loader, era.min_mc.clone())),
                "two {} eras start at {}",
                era.loader,
                era.min_mc
            );
        }
        let ids: std::collections::HashSet<_> = eras().iter().map(|e| &e.id).collect();
        assert_eq!(ids.len(), eras().len(), "era ids are unique");
    }

    #[test]
    fn era_java_matches_minecraft_requirement() {
        for era in eras() {
            assert_eq!(
                Some(era.java_release()),
                required_java(&era.min_mc),
                "{}",
                era.id
            );
            assert!(era.java >= era.java_release(), "{}", era.id);
        }
    }

    #[test]
    fn loader_names_round_trip() {
        for l in [ModLoader::Forge, ModLoader::NeoForge, ModLoader::Fabric] {
            assert_eq!(l.to_string().parse::<ModLoader>().unwrap(), l);
        }
        assert!("quilt".parse::<ModLoader>().is_err());
    }
}
