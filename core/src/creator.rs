//! Mod Creator core (Phase 15.A/15.B, ADR 0026).
//!
//! A `ModSpec` becomes the files of a new mod project. Templates are data
//! (`creator_templates.toml`); this module validates the spec, renders the files and writes them
//! through `MigrationEngine`.

use crate::checkpoint::CheckpointStore;
use crate::filesystem::resolve_within;
use crate::metadata::Loader;
use crate::migration::{EditSet, FileEdit, MigrationEngine, MigrationError, RunOptions};
use crate::project::Project;
use serde::Deserialize;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;
use thiserror::Error;
use uuid::Uuid;

const TEMPLATES: &str = include_str!("creator_templates.toml");
const SCHEMA: u32 = 1;
const KEYWORDS: &[&str] = &[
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
    "try",
    "void",
    "volatile",
    "while",
    "true",
    "false",
    "null",
    "_",
];

/// What the person chose. `loader` must be Forge, NeoForge or Fabric.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModSpec {
    pub loader: Loader,
    pub minecraft: String,
    pub mod_id: String,
    pub name: String,
    pub package: String,
    pub features: Vec<String>,
}

/// One generated file, path relative to the project root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedFile {
    pub path: PathBuf,
    pub content: String,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CreatorError {
    #[error("invalid {field}: {reason}")]
    Invalid { field: &'static str, reason: String },
    #[error("no template for {loader} {minecraft}")]
    UnsupportedVersion { loader: String, minecraft: String },
    #[error("feature '{feature}' has no template for {loader} {minecraft}")]
    UnsupportedFeature {
        feature: String,
        loader: String,
        minecraft: String,
    },
    #[error("feature '{feature}' needs feature '{needs}'")]
    MissingRequirement { feature: String, needs: String },
    #[error("two templates write the same file: {0}")]
    DuplicatePath(String),
    #[error("unsafe path in template: {0}")]
    UnsafePath(String),
    #[error("template leaves an unknown placeholder in {path}: {token}")]
    UnknownPlaceholder { path: String, token: String },
    #[error("template data is invalid: {0}")]
    BadTemplates(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TplFile {
    path: String,
    content: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Base {
    loader: String,
    minecraft: String,
    files: Vec<TplFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FeatureRow {
    id: String,
    loader: String,
    minecraft: String,
    #[serde(default)]
    requires: Vec<String>,
    #[serde(default)]
    files: Vec<TplFile>,
    #[serde(default)]
    registry: String,
    #[serde(default)]
    lang: String,
    #[serde(default)]
    tab_items: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Templates {
    schema: u32,
    #[serde(default)]
    base: Vec<Base>,
    #[serde(default)]
    feature: Vec<FeatureRow>,
}

fn parse_templates(text: &str) -> Result<Templates, CreatorError> {
    let t: Templates =
        toml::from_str(text).map_err(|e| CreatorError::BadTemplates(e.to_string()))?;
    if t.schema != SCHEMA {
        return Err(CreatorError::BadTemplates(format!(
            "schema {} is not supported (expected {SCHEMA})",
            t.schema
        )));
    }
    Ok(t)
}

fn templates() -> &'static Templates {
    static CELL: OnceLock<Templates> = OnceLock::new();
    CELL.get_or_init(|| parse_templates(TEMPLATES).expect("embedded creator templates are valid"))
}

/// The loader's id in the template file; `None` for loaders the Mod Creator does not support.
pub const fn loader_id(loader: &Loader) -> Option<&'static str> {
    match loader {
        Loader::Forge => Some("forge"),
        Loader::NeoForge => Some("neoforge"),
        Loader::Fabric => Some("fabric"),
        _ => None,
    }
}

/// Every `(loader, minecraft)` pair that has a base template.
pub fn supported_versions() -> Vec<(String, String)> {
    templates()
        .base
        .iter()
        .map(|b| (b.loader.clone(), b.minecraft.clone()))
        .collect()
}

fn matches(row_loader: &str, row_mc: &str, loader: &str, mc: &str) -> bool {
    (row_loader == "any" || row_loader == loader) && (row_mc == "any" || row_mc == mc)
}

fn invalid(field: &'static str, reason: &str) -> CreatorError {
    CreatorError::Invalid {
        field,
        reason: reason.into(),
    }
}

fn is_identifier(part: &str) -> bool {
    let mut chars = part.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !KEYWORDS.contains(&part)
}

/// Check the spec without touching the disk.
pub fn validate(spec: &ModSpec) -> Result<(), CreatorError> {
    let id = &spec.mod_id;
    let id_ok = (2..=64).contains(&id.len())
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !id_ok {
        return Err(invalid(
            "mod_id",
            "use 2-64 characters: lowercase letters, digits and _, starting with a letter",
        ));
    }
    if spec.package.is_empty() || !spec.package.split('.').all(is_identifier) {
        return Err(invalid(
            "package",
            "use dot-separated Java names such as com.example.mymod (no Java keywords)",
        ));
    }
    if spec.name.trim().is_empty() || spec.name.chars().any(char::is_control) {
        return Err(invalid("name", "enter a name without control characters"));
    }
    let Some(loader) = loader_id(&spec.loader) else {
        return Err(invalid("loader", "choose Forge, NeoForge or Fabric"));
    };
    let mc = spec.minecraft.as_str();
    let t = templates();
    if !t
        .base
        .iter()
        .any(|b| b.loader == loader && b.minecraft == mc)
    {
        return Err(CreatorError::UnsupportedVersion {
            loader: loader.into(),
            minecraft: mc.into(),
        });
    }
    for (i, feature) in spec.features.iter().enumerate() {
        if spec.features[..i].contains(feature) {
            return Err(invalid("features", &format!("'{feature}' is chosen twice")));
        }
        let rows: Vec<&FeatureRow> = t
            .feature
            .iter()
            .filter(|r| r.id == *feature && r.loader == loader && r.minecraft == mc)
            .collect();
        if rows.is_empty() {
            return Err(CreatorError::UnsupportedFeature {
                feature: feature.clone(),
                loader: loader.into(),
                minecraft: mc.into(),
            });
        }
        for needs in rows.iter().flat_map(|r| &r.requires) {
            if !spec.features.contains(needs) {
                return Err(CreatorError::MissingRequirement {
                    feature: feature.clone(),
                    needs: needs.clone(),
                });
            }
        }
    }
    Ok(())
}

fn class_name(mod_id: &str) -> String {
    mod_id
        .split('_')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}

fn fill(text: &str, spec: &ModSpec) -> String {
    text.replace("@MOD_ID@", &spec.mod_id)
        .replace("@NAME@", &spec.name)
        .replace("@PACKAGE_PATH@", &spec.package.replace('.', "/"))
        .replace("@PACKAGE@", &spec.package)
        .replace("@CLASS@", &class_name(&spec.mod_id))
}

/// A `@WORD@` or `@@WORD@@` that no placeholder or slot replaced.
fn leftover_token(text: &str) -> Option<String> {
    let mut rest = text;
    while let Some(i) = rest.find('@') {
        let tail = &rest[i..];
        let lead = tail.chars().take_while(|c| *c == '@').count();
        let name = tail[lead..]
            .chars()
            .take_while(|c| c.is_ascii_uppercase() || *c == '_')
            .count();
        let after = &tail[lead + name..];
        if name > 0 && after.starts_with('@') {
            let trail = after.chars().take_while(|c| *c == '@').count();
            return Some(tail[..lead + name + trail].to_string());
        }
        rest = &tail[lead..];
    }
    None
}

fn safe_relative(path: &str) -> bool {
    let p = Path::new(path);
    !path.is_empty()
        && !p.is_absolute()
        && p.components().all(|c| matches!(c, Component::Normal(_)))
}

/// Render every file of the project. Pure: no disk access, sorted by path.
pub fn generate(spec: &ModSpec) -> Result<Vec<GeneratedFile>, CreatorError> {
    validate(spec)?;
    let loader = loader_id(&spec.loader).unwrap_or_default();
    let mc = spec.minecraft.as_str();
    let t = templates();
    // Template-file order, not the order the user ticked the boxes: the output is the same either way.
    let rows: Vec<&FeatureRow> = t
        .feature
        .iter()
        .filter(|r| spec.features.contains(&r.id) && matches(&r.loader, &r.minecraft, loader, mc))
        .collect();
    let registry: String = rows.iter().map(|r| r.registry.as_str()).collect();
    let tab_items: String = rows.iter().map(|r| r.tab_items.as_str()).collect();
    let lang = rows
        .iter()
        .map(|r| r.lang.trim_end())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(",\n");

    let mut out: Vec<GeneratedFile> = Vec::new();
    let mut add = |path: &str, content: String| -> Result<(), CreatorError> {
        let path = fill(path, spec);
        if !safe_relative(&path) {
            return Err(CreatorError::UnsafePath(path));
        }
        if let Some(token) = leftover_token(&content) {
            return Err(CreatorError::UnknownPlaceholder { path, token });
        }
        if out.iter().any(|f| f.path == Path::new(&path)) {
            return Err(CreatorError::DuplicatePath(path));
        }
        out.push(GeneratedFile {
            path: PathBuf::from(path),
            content,
        });
        Ok(())
    };
    for base in t
        .base
        .iter()
        .filter(|b| b.loader == loader && b.minecraft == mc)
    {
        for f in &base.files {
            let content = f
                .content
                .replace("@@REGISTRY@@", &registry)
                .replace("@@TAB_ITEMS@@", &tab_items)
                .replace("@@LANG@@", &lang);
            add(&f.path, fill(&content, spec))?;
        }
    }
    for row in &rows {
        for f in &row.files {
            add(&f.path, fill(&f.content, spec))?;
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

#[derive(Debug, Error)]
pub enum CreateError {
    #[error(transparent)]
    Spec(#[from] CreatorError),
    #[error("{0} already exists and is not an empty folder")]
    TargetNotEmpty(PathBuf),
    #[error("cannot use that location: {0}")]
    Location(String),
    #[error(transparent)]
    Write(#[from] MigrationError),
}

/// Create `<parent>/<mod_id>` and write the generated project into it through the migration
/// engine, after a checkpoint (ADR 0005/0006). Nothing is written when the spec is invalid.
pub fn create_project(
    spec: &ModSpec,
    parent: &Path,
    engine: &MigrationEngine,
    store: &mut CheckpointStore,
    snapshot_root: &Path,
) -> Result<PathBuf, CreateError> {
    let files = generate(spec)?;
    let target = resolve_within(parent, Path::new(&spec.mod_id))
        .map_err(|e| CreateError::Location(e.to_string()))?;
    if target.exists() && std::fs::read_dir(&target).map_or(true, |mut d| d.next().is_some()) {
        return Err(CreateError::TargetNotEmpty(target));
    }
    std::fs::create_dir_all(&target).map_err(|e| CreateError::Location(e.to_string()))?;
    let set = EditSet {
        edits: files
            .into_iter()
            .map(|f| FileEdit {
                path: f.path,
                original: String::new(),
                updated: f.content,
                replacements: Vec::new(),
            })
            .collect(),
        ..EditSet::default()
    };
    let opts = RunOptions {
        dry_run: false,
        snapshot_root,
        session_id: Uuid::new_v4(),
    };
    engine.apply_edit_set(&set, &Project::new(target.clone()), store, &opts)?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> ModSpec {
        ModSpec {
            loader: Loader::Fabric,
            minecraft: "1.21.1".into(),
            mod_id: "demo_gadget".into(),
            name: "Demo Gadget".into(),
            package: "com.example.demogadget".into(),
            features: vec![],
        }
    }

    fn field(r: Result<(), CreatorError>) -> &'static str {
        match r {
            Err(CreatorError::Invalid { field, .. }) => field,
            other => panic!("expected an Invalid error, got {other:?}"),
        }
    }

    #[test]
    fn mod_id_must_be_lowercase_snake_and_start_with_a_letter() {
        for bad in [
            "",
            "a",
            "Demo",
            "1demo",
            "demo-gadget",
            "demo gadget",
            &"a".repeat(65),
        ] {
            let mut s = spec();
            s.mod_id = bad.into();
            assert_eq!(field(validate(&s)), "mod_id", "{bad:?}");
        }
    }

    #[test]
    fn package_must_be_java_identifiers_and_not_keywords() {
        for bad in [
            "",
            "com..example",
            "com.example.",
            "com.1abc",
            "com.class.demo",
            "Com.Example!",
        ] {
            let mut s = spec();
            s.package = bad.into();
            assert_eq!(field(validate(&s)), "package", "{bad:?}");
        }
    }

    #[test]
    fn name_must_not_be_empty_or_contain_control_characters() {
        for bad in ["", "   ", "Demo\nGadget", "Demo\u{0}"] {
            let mut s = spec();
            s.name = bad.into();
            assert_eq!(field(validate(&s)), "name", "{bad:?}");
        }
    }
}
