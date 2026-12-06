//! Phase 15.B feature templates: the `ummp-mod.toml` manifest, validation and rendering
//! (ADR 0027). The manifest is the source of truth; generated files are rebuilt from it.

pub mod guide;
pub mod png;
pub mod render;

use crate::migration::compare_versions;
use crate::skeleton::ModLoader;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use toml::Value;

/// File name of the manifest at the project root.
pub const MANIFEST: &str = "ummp-mod.toml";

#[derive(Debug, thiserror::Error)]
pub enum FeatureError {
    #[error("{0} has no {MANIFEST}; feature commands work on mods made by `ummp new` (recreate the mod with it)")]
    NotAFeatureMod(PathBuf),
    #[error("{MANIFEST} is not valid: {0}")]
    Parse(String),
    #[error("{feature}: {reason}")]
    Invalid { feature: String, reason: String },
    #[error("{feature} is used by {}; remove those first", .by.join(", "))]
    Dependants { feature: String, by: Vec<String> },
    #[error("generated files were edited by hand: {}; use --force to overwrite them", .0.join(", "))]
    HandEdited(Vec<String>),
    #[error("{0}")]
    Unsupported(String),
    #[error("feature template error: {0}")]
    Template(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureKind {
    Block,
    Item,
    Recipe,
    CreativeTab,
    Command,
}

impl FeatureKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Block => "block",
            Self::Item => "item",
            Self::Recipe => "recipe",
            Self::CreativeTab => "creative_tab",
            Self::Command => "command",
        }
    }
}

impl fmt::Display for FeatureKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for FeatureKind {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        Value::String(s.to_string()).try_into().map_err(|_| {
            format!("unknown feature '{s}' (use block, item, recipe, creative_tab or command)")
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feature {
    pub kind: FeatureKind,
    pub id: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub props: BTreeMap<String, Value>,
}

impl Feature {
    /// `kind id`, as used in messages.
    #[must_use]
    pub fn label(&self) -> String {
        format!("{} {}", self.kind, self.id)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModManifest {
    pub loader: ModLoader,
    pub minecraft: String,
    pub mod_id: String,
    pub name: String,
    pub package: String,
    pub main_class: String,
    #[serde(default, rename = "feature", skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<Feature>,
    /// Generated file (slash path) → SHA-256 hex as last written by UMMP.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub generated: BTreeMap<String, String>,
}

impl ModManifest {
    pub fn load(root: &Path) -> Result<Self, FeatureError> {
        let path = root.join(MANIFEST);
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(FeatureError::NotAFeatureMod(root.to_path_buf()))
            }
            Err(e) => return Err(e.into()),
        };
        let mut m: Self = toml::from_str(&text).map_err(|e| FeatureError::Parse(e.to_string()))?;
        // A manifest written on Windows by another tool may use backslashes.
        m.generated = m
            .generated
            .into_iter()
            .map(|(k, v)| (k.replace('\\', "/"), v))
            .collect();
        Ok(m)
    }

    #[must_use]
    pub fn to_toml(&self) -> String {
        let body = toml::to_string_pretty(self).expect("manifest serializes");
        format!("# Managed by UMMP (`ummp feature`). You may edit features by hand; generated files are rebuilt from this list.\n{body}")
    }

    #[must_use]
    pub fn find(&self, kind: FeatureKind, id: &str) -> Option<&Feature> {
        self.features.iter().find(|f| f.kind == kind && f.id == id)
    }
}

// ---- property table ----

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PropSpec {
    #[serde(rename = "type")]
    ty: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    max_from: Vec<(String, f64)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_len: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    values: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    default: Option<Value>,
    #[serde(default)]
    required: bool,
}

type PropTable = BTreeMap<FeatureKind, BTreeMap<String, PropSpec>>;

fn props_table() -> &'static PropTable {
    static T: OnceLock<PropTable> = OnceLock::new();
    T.get_or_init(|| {
        toml::from_str(include_str!("../../features/properties.toml"))
            .expect("embedded features/properties.toml is valid")
    })
}

fn at_least(mc: &str, version: &str) -> bool {
    matches!(
        compare_versions(mc, version),
        Some(Ordering::Greater | Ordering::Equal)
    )
}

fn valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    id.len() <= 64
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn valid_vanilla_path(path: &str) -> bool {
    !path.is_empty()
        && path.chars().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '/' | '.' | '-')
        })
}

/// Normalizes an item reference: bare IDs mean this mod. Returns `namespace:path`.
pub(crate) fn resolve_ref(m: &ModManifest, r: &str) -> Result<String, String> {
    let (ns, path) = r.split_once(':').unwrap_or((m.mod_id.as_str(), r));
    if ns == m.mod_id {
        let exists =
            m.find(FeatureKind::Item, path).is_some() || m.find(FeatureKind::Block, path).is_some();
        return if exists {
            Ok(format!("{ns}:{path}"))
        } else {
            Err(format!("'{r}' is not a block or item of this mod"))
        };
    }
    if ns == "minecraft" && valid_vanilla_path(path) {
        Ok(format!("{ns}:{path}"))
    } else {
        Err(format!(
            "'{r}' is not a valid item ID (use minecraft:<id> or an item of this mod)"
        ))
    }
}

fn type_name(v: &Value) -> &'static str {
    v.type_str()
}

fn check_value(m: &ModManifest, spec: &PropSpec, v: &Value) -> Result<(), String> {
    let bounds = |x: f64| -> Result<(), String> {
        let max = spec
            .max_from
            .iter()
            .filter(|(from, _)| at_least(&m.minecraft, from))
            .map(|(_, max)| *max)
            .next_back()
            .or(spec.max);
        if spec.min.is_some_and(|min| x < min) || max.is_some_and(|max| x > max) {
            return Err(format!(
                "{x} is out of range ({}..={} for Minecraft {})",
                spec.min.unwrap_or(f64::MIN),
                max.unwrap_or(f64::MAX),
                m.minecraft
            ));
        }
        Ok(())
    };
    let strings = |v: &Value| -> Result<Vec<String>, String> {
        v.as_array()
            .ok_or_else(|| format!("expected a list, got {}", type_name(v)))?
            .iter()
            .map(|x| {
                x.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| "expected text in the list".to_string())
            })
            .collect()
    };
    match spec.ty.as_str() {
        "int" => {
            let x = v
                .as_integer()
                .ok_or_else(|| format!("expected a whole number, got {}", type_name(v)))?;
            #[allow(clippy::cast_precision_loss)]
            bounds(x as f64)
        }
        "float" => {
            #[allow(clippy::cast_precision_loss)]
            let x = v
                .as_float()
                .or_else(|| v.as_integer().map(|i| i as f64))
                .ok_or_else(|| format!("expected a number, got {}", type_name(v)))?;
            bounds(x)
        }
        "bool" => v
            .as_bool()
            .map(|_| ())
            .ok_or_else(|| format!("expected true or false, got {}", type_name(v))),
        "text" => {
            let s = v
                .as_str()
                .ok_or_else(|| format!("expected text, got {}", type_name(v)))?;
            let max = spec.max_len.unwrap_or(256);
            if s.trim().is_empty() || s.chars().count() > max {
                return Err(format!("text must be 1..={max} characters"));
            }
            Ok(())
        }
        "color" => {
            let s = v
                .as_str()
                .ok_or_else(|| format!("expected a colour like #a0b1c2, got {}", type_name(v)))?;
            let hex = s.strip_prefix('#').unwrap_or_default();
            if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
                Ok(())
            } else {
                Err(format!("'{s}' is not a colour like #a0b1c2"))
            }
        }
        "enum" => {
            let s = v.as_str().ok_or_else(|| {
                format!(
                    "expected one of {}, got {}",
                    spec.values.join(", "),
                    type_name(v)
                )
            })?;
            if spec.values.iter().any(|x| x == s) {
                Ok(())
            } else {
                Err(format!("'{s}' is not one of {}", spec.values.join(", ")))
            }
        }
        "ref" => resolve_ref(m, v.as_str().ok_or("expected an item ID")?).map(|_| ()),
        "ref_list" => strings(v)?
            .iter()
            .try_for_each(|r| resolve_ref(m, r).map(|_| ())),
        "text_list" => strings(v).map(|_| ()),
        "ref_map" => {
            let t = v
                .as_table()
                .ok_or_else(|| format!("expected a table, got {}", type_name(v)))?;
            for (k, r) in t {
                if k.chars().count() != 1 || k == " " {
                    return Err(format!("key '{k}' must be one character, not a space"));
                }
                resolve_ref(m, r.as_str().ok_or("expected an item ID")?)?;
            }
            Ok(())
        }
        other => unreachable!("properties.toml has unknown type {other}"),
    }
}

/// Title-cases an ID: `ruby_block` → `Ruby Block`.
#[must_use]
pub fn display_name(id: &str) -> String {
    id.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map_or_else(String::new, |f| {
                f.to_ascii_uppercase().to_string() + c.as_str()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The feature with every default filled in (table defaults, display names, tab icon).
#[must_use]
pub fn with_defaults(m: &ModManifest, f: &Feature) -> Feature {
    let mut out = f.clone();
    if let Some(specs) = props_table().get(&f.kind) {
        for (name, spec) in specs {
            if let Some(d) = &spec.default {
                out.props.entry(name.clone()).or_insert_with(|| d.clone());
            }
        }
    }
    let name_key = match f.kind {
        FeatureKind::Block | FeatureKind::Item => Some("name"),
        FeatureKind::CreativeTab => Some("title"),
        _ => None,
    };
    if let Some(k) = name_key {
        out.props
            .entry(k.into())
            .or_insert_with(|| Value::String(display_name(&f.id)));
    }
    if f.kind == FeatureKind::CreativeTab && !out.props.contains_key("icon") {
        if let Some(first) = m
            .features
            .iter()
            .find(|x| matches!(x.kind, FeatureKind::Block | FeatureKind::Item))
        {
            out.props
                .insert("icon".into(), Value::String(first.id.clone()));
        }
    }
    out
}

fn invalid(f: &Feature, reason: impl Into<String>) -> FeatureError {
    FeatureError::Invalid {
        feature: f.label(),
        reason: reason.into(),
    }
}

fn validate_feature(m: &ModManifest, f: &Feature) -> Result<(), FeatureError> {
    if !valid_id(&f.id) {
        return Err(invalid(
            f,
            "ID must be 1-64 characters: lowercase letters, digits and '_', starting with a letter",
        ));
    }
    let specs = &props_table()[&f.kind];
    for name in f.props.keys() {
        if !specs.contains_key(name) {
            return Err(invalid(
                f,
                format!(
                    "unknown property '{name}' (known: {})",
                    specs.keys().cloned().collect::<Vec<_>>().join(", ")
                ),
            ));
        }
    }
    let full = with_defaults(m, f);
    for (name, spec) in specs {
        match full.props.get(name) {
            Some(v) => check_value(m, spec, v).map_err(|e| invalid(f, format!("{name}: {e}")))?,
            None if spec.required => return Err(invalid(f, format!("{name} is required"))),
            None => {}
        }
    }
    let int = |k: &str| full.props.get(k).and_then(Value::as_integer).unwrap_or(0);
    match f.kind {
        FeatureKind::Item if int("durability") > 0 && int("stack_size") != 1 => {
            Err(invalid(f, "durability > 0 needs stack_size = 1"))
        }
        FeatureKind::Recipe => validate_recipe(f, &full),
        FeatureKind::CreativeTab => validate_tab(m, f, &full),
        _ => Ok(()),
    }
}

/// A mod's tab shows the mod's own blocks and items.
fn validate_tab(m: &ModManifest, f: &Feature, full: &Feature) -> Result<(), FeatureError> {
    let Some(icon) = full.props.get("icon").and_then(Value::as_str) else {
        return Err(invalid(
            f,
            "icon is required when the mod has no block or item",
        ));
    };
    let prefix = format!("{}:", m.mod_id);
    let own = |r: &str| resolve_ref(m, r).is_ok_and(|x| x.starts_with(&prefix));
    if !own(icon) {
        return Err(invalid(
            f,
            format!("icon: '{icon}' must be a block or item of this mod"),
        ));
    }
    let items = full
        .props
        .get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    if let Some(bad) = items.filter_map(Value::as_str).find(|r| !own(r)) {
        return Err(invalid(
            f,
            format!("items: '{bad}' must be a block or item of this mod"),
        ));
    }
    Ok(())
}

fn validate_recipe(f: &Feature, full: &Feature) -> Result<(), FeatureError> {
    let shaped = full.props.get("kind").and_then(Value::as_str) == Some("shaped");
    let has = |k: &str| full.props.contains_key(k);
    if shaped {
        if has("ingredients") || !has("pattern") || !has("keys") {
            return Err(invalid(
                f,
                "a shaped recipe needs pattern and keys, not ingredients",
            ));
        }
        let rows: Vec<&str> = full.props["pattern"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let width = rows.first().map_or(0, |r| r.chars().count());
        if rows.is_empty()
            || rows.len() > 3
            || width == 0
            || width > 3
            || rows.iter().any(|r| r.chars().count() != width)
        {
            return Err(invalid(
                f,
                "pattern must be 1-3 rows of the same width (1-3)",
            ));
        }
        let keys = full.props["keys"].as_table().expect("checked by type");
        let used: std::collections::BTreeSet<String> = rows
            .iter()
            .flat_map(|r| r.chars())
            .filter(|c| *c != ' ')
            .map(String::from)
            .collect();
        if let Some(missing) = used.iter().find(|c| !keys.contains_key(*c)) {
            return Err(invalid(
                f,
                format!("pattern uses '{missing}' but keys has no entry for it"),
            ));
        }
        if let Some(unused) = keys.keys().find(|k| !used.contains(*k)) {
            return Err(invalid(
                f,
                format!("key '{unused}' is not used in the pattern"),
            ));
        }
    } else {
        let n = full
            .props
            .get("ingredients")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        if has("pattern") || has("keys") || !(1..=9).contains(&n) {
            return Err(invalid(
                f,
                "a shapeless recipe needs 1-9 ingredients and no pattern or keys",
            ));
        }
    }
    Ok(())
}

fn valid_java_identifier(s: &str) -> bool {
    let mut c = s.chars();
    c.next()
        .is_some_and(|f| f.is_ascii_alphabetic() || f == '_')
        && c.all(|x| x.is_ascii_alphanumeric() || x == '_')
        && !crate::create_mod::JAVA_KEYWORDS.contains(&s)
}

/// The project fields flow into Java source and paths, and the manifest may be hand-edited
/// or come from someone else's repository: check them like `ummp new` does.
fn validate_project(m: &ModManifest) -> Result<(), FeatureError> {
    use crate::create_mod::{valid_mod_id, valid_name, valid_package};
    let bad = |field: &str, why: &str| FeatureError::Parse(format!("{field}: {why}"));
    if !valid_mod_id(&m.mod_id) {
        return Err(bad(
            "mod_id",
            "use 2-64 lowercase letters, digits and '_', starting with a letter",
        ));
    }
    if !valid_package(&m.package) {
        return Err(bad(
            "package",
            "use lowercase Java package segments like com.example.mymod",
        ));
    }
    if !valid_java_identifier(&m.main_class) {
        return Err(bad("main_class", "must be one Java class name"));
    }
    if !valid_name(&m.name) {
        return Err(bad(
            "name",
            "must be non-empty text without quotes, backslashes or control characters",
        ));
    }
    Ok(())
}

/// Validates the project fields and every feature of the manifest; the first problem is returned.
pub fn validate(m: &ModManifest) -> Result<(), FeatureError> {
    validate_project(m)?;
    let mut seen = std::collections::BTreeSet::new();
    for f in &m.features {
        // Blocks and items share the item registry (a block registers its block item).
        let slot = if f.kind == FeatureKind::Block {
            FeatureKind::Item
        } else {
            f.kind
        };
        if !seen.insert((slot, f.id.as_str())) {
            return Err(invalid(
                f,
                "uses an ID that another feature of the same registry already has",
            ));
        }
        validate_feature(m, f)?;
    }
    Ok(())
}

/// Features that reference `kind id` (recipes, explicit creative tab lists).
#[must_use]
pub fn dependants(m: &ModManifest, kind: FeatureKind, id: &str) -> Vec<String> {
    if !matches!(kind, FeatureKind::Block | FeatureKind::Item) {
        return Vec::new();
    }
    let target = format!("{}:{id}", m.mod_id);
    let refers = |v: &Value| -> bool {
        let is = |s: &str| resolve_ref(m, s).is_ok_and(|r| r == target) || s == target || s == id;
        match v {
            Value::String(s) => is(s),
            Value::Array(a) => a.iter().filter_map(Value::as_str).any(is),
            Value::Table(t) => t.values().filter_map(Value::as_str).any(is),
            _ => false,
        }
    };
    m.features
        .iter()
        .filter(|f| match f.kind {
            FeatureKind::Recipe => ["keys", "ingredients", "result"]
                .iter()
                .any(|k| f.props.get(*k).is_some_and(refers)),
            // A tab without `items` lists the whole mod live, so it never blocks a removal.
            FeatureKind::CreativeTab => ["items", "icon"]
                .iter()
                .any(|k| f.props.get(*k).is_some_and(refers)),
            _ => false,
        })
        .map(Feature::label)
        .collect()
}

/// A Java string literal with quotes; everything outside printable ASCII is `\uXXXX`.
#[must_use]
pub fn java_string(s: &str) -> String {
    let mut out = String::from("\"");
    for unit in s.encode_utf16() {
        match unit {
            0x22 => out.push_str("\\\""),
            0x5C => out.push_str("\\\\"),
            0x0A => out.push_str("\\n"),
            0x0D => out.push_str("\\r"),
            0x09 => out.push_str("\\t"),
            // Java decodes \uXXXX before parsing, so control characters must use octal escapes.
            0x00..=0x1F | 0x7F => {
                let _ = write!(out, "\\{unit:03o}");
            }
            0x20..=0x7E => out.push(char::from(u8::try_from(unit).expect("ascii"))),
            _ => {
                let _ = write!(out, "\\u{unit:04x}");
            }
        }
    }
    out.push('"');
    out
}

/// A JSON string literal with quotes.
#[must_use]
pub fn json_string(s: &str) -> String {
    serde_json::to_string(s).expect("strings serialize")
}

/// SHA-256 of `bytes` as lowercase hex, the form stored in `generated`.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    format!("{:x}", sha2::Sha256::digest(bytes))
}

/// Slash form of a relative path, as used for `generated` keys.
#[must_use]
pub fn slash_path(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// Plans the writes that bring `root` from `old` to `new`.
///
/// Changed and missing generated files are (re)written, files no longer generated are
/// deleted, and the manifest is rewritten with the new hashes. A file that would be rewritten or deleted and no longer matches the
/// hash UMMP recorded (or that UMMP never generated) is a hand edit: refused unless `force`.
pub fn plan_regeneration(
    root: &Path,
    old: &ModManifest,
    mut new: ModManifest,
    force: bool,
) -> Result<crate::migration::EditSet, FeatureError> {
    use crate::migration::{BinaryFile, EditSet, FileEdit};
    let rendered = render::render(&new)?;
    let read = |rel: &str| -> Result<Option<Vec<u8>>, FeatureError> {
        let abs = crate::filesystem::resolve_within(root, Path::new(rel))
            .map_err(|e| FeatureError::Unsupported(e.to_string()))?;
        match std::fs::read(abs) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    };
    let edited = |rel: &str, disk: &[u8]| old.generated.get(rel) != Some(&sha256_hex(disk));

    let mut set = EditSet::default();
    let mut hand = Vec::new();
    new.generated.clear();
    for (path, bytes) in rendered {
        let rel = slash_path(&path);
        new.generated.insert(rel.clone(), sha256_hex(&bytes));
        let disk = read(&rel)?;
        if disk.as_deref() == Some(bytes.as_slice()) {
            continue;
        }
        if let Some(d) = &disk {
            if edited(&rel, d) {
                hand.push(rel.clone());
            }
        }
        match String::from_utf8(bytes) {
            Ok(updated) => set.edits.push(FileEdit {
                path,
                original: disk
                    .map(|d| String::from_utf8_lossy(&d).into_owned())
                    .unwrap_or_default(),
                updated,
                replacements: Vec::new(),
            }),
            Err(e) => set.creates.push(BinaryFile {
                path,
                bytes: e.into_bytes(),
            }),
        }
    }
    for rel in old
        .generated
        .keys()
        .filter(|k| !new.generated.contains_key(*k))
    {
        if let Some(d) = read(rel)? {
            if edited(rel, &d) {
                hand.push(rel.clone());
            }
            set.deletes.push(PathBuf::from(rel));
        }
    }
    if !hand.is_empty() && !force {
        hand.sort();
        return Err(FeatureError::HandEdited(hand));
    }
    let manifest = new.to_toml();
    let current = read(MANIFEST)?
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    if current != manifest {
        set.edits.push(FileEdit {
            path: PathBuf::from(MANIFEST),
            original: current,
            updated: manifest,
            replacements: Vec::new(),
        });
    }
    Ok(set)
}

/// Parses `key=value` pairs for a feature kind, typed by `properties.toml`.
///
/// Numbers and booleans follow their declared type, lists comma-separated (`pattern=XX,XX`), and key maps as
/// `X=minecraft:dirt;S=minecraft:stick`. Unknown keys stay text so validation can name them.
pub fn parse_set(
    kind: FeatureKind,
    pairs: &[String],
) -> Result<BTreeMap<String, Value>, FeatureError> {
    let specs = &props_table()[&kind];
    let bad = |reason: String| FeatureError::Invalid {
        feature: kind.to_string(),
        reason,
    };
    let mut out = BTreeMap::new();
    for pair in pairs {
        let (key, raw) = pair
            .split_once('=')
            .filter(|(k, _)| !k.trim().is_empty())
            .ok_or_else(|| bad(format!("'{pair}' is not key=value")))?;
        let (key, raw) = (key.trim(), raw.trim());
        let ty = specs.get(key).map_or("text", |s| s.ty.as_str());
        let list = || {
            Value::Array(
                raw.split(',')
                    .map(|x| Value::String(x.trim().to_string()))
                    .filter(|v| v.as_str() != Some(""))
                    .collect(),
            )
        };
        let value = match ty {
            "int" => Value::Integer(
                raw.parse()
                    .map_err(|_| bad(format!("{key}: '{raw}' is not a whole number")))?,
            ),
            "float" => Value::Float(
                raw.parse()
                    .map_err(|_| bad(format!("{key}: '{raw}' is not a number")))?,
            ),
            "bool" => Value::Boolean(
                raw.parse()
                    .map_err(|_| bad(format!("{key}: '{raw}' is not true or false")))?,
            ),
            "text_list" | "ref_list" => list(),
            "ref_map" => {
                let mut t = toml::map::Map::new();
                for entry in raw.split(';').map(str::trim).filter(|e| !e.is_empty()) {
                    let (k, r) = entry
                        .split_once('=')
                        .ok_or_else(|| bad(format!("{key}: '{entry}' is not CHAR=item")))?;
                    t.insert(k.trim().to_string(), Value::String(r.trim().to_string()));
                }
                Value::Table(t)
            }
            _ => Value::String(raw.to_string()),
        };
        out.insert(key.to_string(), value);
    }
    Ok(out)
}

/// Every feature kind's properties (type, bounds, default), as JSON for tools and UIs.
#[must_use]
pub fn property_specs() -> serde_json::Value {
    serde_json::to_value(props_table()).expect("property table serializes")
}

/// Converts a JSON object of properties (from MCP or a UI) into manifest values.
pub fn props_from_json(
    kind: FeatureKind,
    v: &serde_json::Value,
) -> Result<BTreeMap<String, Value>, FeatureError> {
    let bad = |reason: String| FeatureError::Invalid {
        feature: kind.to_string(),
        reason,
    };
    let obj = v
        .as_object()
        .ok_or_else(|| bad("props must be a JSON object".into()))?;
    obj.iter()
        .map(|(k, x)| {
            Value::try_from(x)
                .map(|t| (k.clone(), t))
                .map_err(|_| bad(format!("{k}: null or unsupported value")))
        })
        .collect()
}

/// A short hash of an edit plan (paths and new contents), so a caller can check that what it
/// applies is what it previewed.
#[must_use]
pub fn plan_token(set: &crate::migration::EditSet, salt: &str) -> String {
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    h.update(salt.as_bytes());
    let mut parts: Vec<(String, &[u8], u8)> = Vec::new();
    for e in &set.edits {
        parts.push((slash_path(&e.path), e.updated.as_bytes(), 0));
    }
    for c in &set.creates {
        parts.push((slash_path(&c.path), &c.bytes, 1));
    }
    for d in &set.deletes {
        parts.push((slash_path(d), &[], 2));
    }
    parts.sort();
    for (p, bytes, kind) in parts {
        h.update([kind]);
        h.update(p.as_bytes());
        h.update([0]);
        h.update(sha2::Sha256::digest(bytes));
    }
    format!("{:x}", h.finalize())
}
