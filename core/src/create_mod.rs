//! New mod projects from skeletons (Phase 15.A, ADR 0026): validate the user's spec and plan
//! the files as an [`EditSet`] that the migration engine writes after a checkpoint.

use crate::feature::{self, ModManifest};
use crate::migration::{BinaryFile, EditSet, FileEdit};
use crate::skeleton::{
    era_for, render, skeleton_files, Era, ModLoader, SkeletonBody, SkeletonError,
};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;

/// What the user asks for.
#[derive(Debug, Clone)]
pub struct ModSpec {
    pub loader: ModLoader,
    pub minecraft: String,
    pub mod_id: String,
    pub name: String,
    pub package: String,
}

/// Where the loader versions came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionSource {
    Online,
    Fallback { table_date: String },
}

/// Loader (and Fabric API) versions to write into the project.
#[derive(Debug, Clone)]
pub struct ResolvedVersions {
    pub loader: String,
    pub api: Option<String>,
    pub source: VersionSource,
}

#[derive(Debug, thiserror::Error)]
pub enum CreateError {
    #[error(transparent)]
    Feature(#[from] feature::FeatureError),
    #[error("invalid mod ID '{0}': use 2-64 characters, lowercase letters, digits and '_', starting with a letter")]
    InvalidModId(String),
    #[error(
        "invalid Java package '{0}': use lowercase identifiers separated by '.', not Java keywords"
    )]
    InvalidPackage(String),
    #[error("invalid mod name {0:?}: it must not be empty or contain quotes, backslashes or control characters")]
    InvalidName(String),
    #[error("{loader} is not supported for Minecraft {minecraft} (run `ummp new --list`)")]
    Unsupported {
        loader: ModLoader,
        minecraft: String,
    },
    #[error("no {what} for {loader} {minecraft}")]
    NoVersions {
        loader: ModLoader,
        minecraft: String,
        what: &'static str,
    },
    #[error("output folder {0} must be missing or empty")]
    OutputNotEmpty(PathBuf),
    #[error(transparent)]
    Skeleton(#[from] SkeletonError),
}

pub(crate) const JAVA_KEYWORDS: &[&str] = &[
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "void",
    "volatile",
    "while",
    "_",
];

pub(crate) fn valid_mod_id(id: &str) -> bool {
    let mut chars = id.chars();
    (2..=64).contains(&id.len())
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

pub(crate) fn valid_package(package: &str) -> bool {
    !package.is_empty()
        && package.split('.').all(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .is_some_and(|c| c.is_ascii_lowercase() || c == '_')
                && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                && !JAVA_KEYWORDS.contains(&part)
        })
}

pub(crate) fn valid_name(name: &str) -> bool {
    !name.trim().is_empty()
        && !name
            .chars()
            .any(|c| c == '"' || c == '\\' || c.is_control())
}

impl ModSpec {
    /// Checks every field and returns the era that covers the loader and Minecraft version.
    pub fn validate(&self) -> Result<&'static Era, CreateError> {
        if !valid_mod_id(&self.mod_id) {
            return Err(CreateError::InvalidModId(self.mod_id.clone()));
        }
        if !valid_package(&self.package) {
            return Err(CreateError::InvalidPackage(self.package.clone()));
        }
        if !valid_name(&self.name) {
            return Err(CreateError::InvalidName(self.name.clone()));
        }
        era_for(self.loader, &self.minecraft).ok_or_else(|| CreateError::Unsupported {
            loader: self.loader,
            minecraft: self.minecraft.clone(),
        })
    }
}

/// A Java class name from the mod name (PascalCase of its letters and digits), falling back
/// to the mod ID; prefixed with `Mod` when it would start with a digit.
#[must_use]
pub fn main_class_name(name: &str, mod_id: &str) -> String {
    let pascal = |text: &str| -> String {
        text.split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| {
                let mut chars = w.chars();
                chars.next().map_or_else(String::new, |first| {
                    first.to_ascii_uppercase().to_string() + chars.as_str()
                })
            })
            .collect()
    };
    let mut class = pascal(name);
    if class.is_empty() {
        class = pascal(mod_id);
    }
    if class.starts_with(|c: char| c.is_ascii_digit()) {
        class.insert_str(0, "Mod");
    }
    class
}

/// `D:\Claude\ummp-mods` on Windows, `~/ummp-mods` elsewhere (same pattern as ports).
#[must_use]
pub fn default_mod_root() -> PathBuf {
    if cfg!(windows) {
        return PathBuf::from(r"D:\Claude\ummp-mods");
    }
    std::env::var_os("HOME")
        .map_or_else(|| PathBuf::from("."), PathBuf::from)
        .join("ummp-mods")
}

/// Plans every file of the project. Pure: nothing is written.
/// True for a plain version token that is safe to write into Gradle files.
///
/// Rejects spaces, newlines and `=` from a changed or hostile source.
#[must_use]
pub fn usable_version(v: &str) -> bool {
    (1..=64).contains(&v.len())
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'_' | b'-'))
}

pub fn plan_mod(spec: &ModSpec, versions: &ResolvedVersions) -> Result<EditSet, CreateError> {
    let era = spec.validate()?;
    if !usable_version(&versions.loader)
        || versions.api.as_deref().is_some_and(|a| !usable_version(a))
    {
        return Err(CreateError::NoVersions {
            loader: spec.loader,
            minecraft: spec.minecraft.clone(),
            what: "usable loader version",
        });
    }
    let api = match (spec.loader, &versions.api) {
        (ModLoader::Fabric, None) => {
            return Err(CreateError::NoVersions {
                loader: spec.loader,
                minecraft: spec.minecraft.clone(),
                what: "Fabric API version",
            })
        }
        (_, api) => api.clone().unwrap_or_default(),
    };
    let values: BTreeMap<&str, String> = [
        ("mod_id", spec.mod_id.clone()),
        ("mod_name", spec.name.trim().to_string()),
        ("package", spec.package.clone()),
        ("package_path", spec.package.replace('.', "/")),
        ("main_class", main_class_name(&spec.name, &spec.mod_id)),
        ("minecraft_version", spec.minecraft.clone()),
        ("loader_version", versions.loader.clone()),
        ("api_version", api),
        ("gradle_version", era.gradle.clone()),
        ("java_version", era.java.to_string()),
        ("java_release", era.java_release().to_string()),
        ("plugin_version", era.plugin_version.clone()),
    ]
    .into_iter()
    .collect();

    let mut set = EditSet::default();
    for file in skeleton_files(era) {
        let path = PathBuf::from(render(file.path, &values)?);
        match file.body {
            SkeletonBody::Text(text) => set.edits.push(FileEdit {
                path,
                original: String::new(),
                updated: render(text, &values)?,
                replacements: Vec::new(),
            }),
            SkeletonBody::Binary(bytes) => set.creates.push(BinaryFile {
                path,
                bytes: bytes.to_vec(),
            }),
        }
    }

    // Every new mod is feature-ready: the manifest plus the (empty) generated files.
    let mut manifest = ModManifest {
        loader: spec.loader,
        minecraft: spec.minecraft.clone(),
        mod_id: spec.mod_id.clone(),
        name: spec.name.trim().to_string(),
        package: spec.package.clone(),
        main_class: values["main_class"].clone(),
        features: Vec::new(),
        generated: BTreeMap::new(),
    };
    for (path, bytes) in feature::render::render(&manifest)? {
        manifest
            .generated
            .insert(feature::slash_path(&path), feature::sha256_hex(&bytes));
        match String::from_utf8(bytes) {
            Ok(updated) => set.edits.push(FileEdit {
                path,
                original: String::new(),
                updated,
                replacements: Vec::new(),
            }),
            Err(e) => set.creates.push(BinaryFile {
                path,
                bytes: e.into_bytes(),
            }),
        }
    }
    set.edits.push(FileEdit {
        path: PathBuf::from(feature::MANIFEST),
        original: String::new(),
        updated: manifest.to_toml(),
        replacements: Vec::new(),
    });
    Ok(set)
}

#[derive(Deserialize)]
struct VersionTable {
    date: String,
    version: Vec<VersionRow>,
}

#[derive(Deserialize)]
struct VersionRow {
    loader: ModLoader,
    minecraft: String,
    loader_version: String,
    api_version: Option<String>,
}

const VERSIONS: &str = include_str!("../skeletons/versions.toml");

fn version_table() -> &'static VersionTable {
    static T: OnceLock<VersionTable> = OnceLock::new();
    T.get_or_init(|| toml::from_str(VERSIONS).expect("embedded skeletons/versions.toml is valid"))
}

/// Versions from the bundled table, for offline use; `None` when the table lacks the pair.
#[must_use]
pub fn fallback_versions(loader: ModLoader, minecraft: &str) -> Option<ResolvedVersions> {
    let table = version_table();
    table
        .version
        .iter()
        .find(|row| row.loader == loader && row.minecraft == minecraft)
        .map(|row| ResolvedVersions {
            loader: row.loader_version.clone(),
            api: row.api_version.clone(),
            source: VersionSource::Fallback {
                table_date: table.date.clone(),
            },
        })
}
