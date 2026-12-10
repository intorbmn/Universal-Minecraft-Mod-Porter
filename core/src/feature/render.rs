//! Renders every UMMP-owned file of a mod from its manifest (Phase 15.B, ADR 0027).
//!
//! Java comes from the data templates in `core/features/eras.toml` (per loader) and
//! `dialects.toml` (per Minecraft version). Resource files are JSON built here, so their
//! escaping is always right. The output is pure: same manifest, same bytes.

use super::png::solid_png;
use super::{
    resolve_ref, validate, with_defaults, Feature, FeatureError, FeatureKind, ModManifest,
};
use crate::migration::compare_versions;
use crate::skeleton::{self, ModLoader};
use serde::Deserialize;
use serde_json::{json, Value as Json};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::OnceLock;
use toml::Value;

/// A feature era: the templates for one loader from `min_mc` until the next era.
#[derive(Debug)]
pub struct FeatureEra {
    pub id: String,
    pub loader: ModLoader,
    pub min_mc: String,
    templates: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ErasFile {
    base: BTreeMap<String, BTreeMap<String, String>>,
    era: Vec<EraEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EraEntry {
    id: String,
    loader: ModLoader,
    min_mc: String,
    #[serde(default)]
    set: BTreeMap<String, String>,
}

fn at_least(mc: &str, min: &str) -> bool {
    matches!(
        compare_versions(mc, min),
        Some(Ordering::Greater | Ordering::Equal)
    )
}

/// Every feature era, in file order.
#[must_use]
pub fn feature_eras() -> &'static [FeatureEra] {
    static E: OnceLock<Vec<FeatureEra>> = OnceLock::new();
    E.get_or_init(|| {
        let file: ErasFile = toml::from_str(include_str!("../../features/eras.toml"))
            .expect("embedded features/eras.toml is valid");
        file.era
            .into_iter()
            .map(|e| {
                let mut templates = file.base[&e.loader.to_string()].clone();
                templates.extend(e.set);
                FeatureEra {
                    id: e.id,
                    loader: e.loader,
                    min_mc: e.min_mc,
                    templates,
                }
            })
            .collect()
    })
}

/// The feature era of `loader` that covers Minecraft `mc`.
pub fn feature_era(loader: ModLoader, mc: &str) -> Result<&'static FeatureEra, FeatureError> {
    feature_eras()
        .iter()
        .filter(|e| e.loader == loader && at_least(mc, &e.min_mc))
        .max_by(|a, b| compare_versions(&a.min_mc, &b.min_mc).unwrap_or(Ordering::Equal))
        .ok_or_else(|| {
            let first = feature_eras()
                .iter()
                .filter(|e| e.loader == loader)
                .map(|e| e.min_mc.as_str())
                .next()
                .unwrap_or("?");
            FeatureError::Unsupported(format!(
                "features for {loader} start at Minecraft {first}; {mc} is not supported"
            ))
        })
}

/// What changes with the Minecraft version, folded from every dialect up to `mc`.
fn dialect(mc: &str) -> BTreeMap<String, Value> {
    #[derive(Deserialize)]
    struct File {
        dialect: Vec<BTreeMap<String, Value>>,
    }
    static D: OnceLock<File> = OnceLock::new();
    let file = D.get_or_init(|| {
        toml::from_str(include_str!("../../features/dialects.toml"))
            .expect("embedded features/dialects.toml is valid")
    });
    let mut out = BTreeMap::new();
    for d in &file.dialect {
        if at_least(mc, d["min_mc"].as_str().unwrap_or_default()) {
            out.extend(d.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
    }
    out
}

type Vals = BTreeMap<&'static str, String>;

fn fill(template: &str, vals: &Vals) -> Result<String, FeatureError> {
    skeleton::render(template, vals).map_err(|e| FeatureError::Template(e.to_string()))
}

struct Ctx<'a> {
    m: &'a ModManifest,
    era: &'static FeatureEra,
    d: BTreeMap<String, Value>,
    base: Vals,
}

impl Ctx<'_> {
    fn t(&self, key: &str) -> Result<&str, FeatureError> {
        self.era
            .templates
            .get(key)
            .map(String::as_str)
            .ok_or_else(|| {
                FeatureError::Template(format!("{} has no '{key}' template", self.era.id))
            })
    }
    fn d_str(&self, key: &str) -> &str {
        self.d.get(key).and_then(Value::as_str).unwrap_or_default()
    }
    fn d_bool(&self, key: &str) -> bool {
        self.d.get(key).and_then(Value::as_bool).unwrap_or_default()
    }
    /// Values for one feature's snippets.
    fn vals(&self, id: &str) -> Result<Vals, FeatureError> {
        let mut v = self.base.clone();
        v.insert("id", id.to_string());
        v.insert("const", id.to_ascii_uppercase());
        let rl = fill(self.d_str("rl"), &v)?;
        v.insert("rl", rl);
        for k in [
            "chain",
            "block_props",
            "item_props",
            "entries",
            "icon",
            "reply",
            "permission",
            "ref",
        ] {
            v.insert(k, String::new());
        }
        let block_set_id = fill(self.t("block_set_id")?, &v)?;
        let item_set_id = fill(self.t("item_set_id")?, &v)?;
        v.insert("block_set_id", block_set_id);
        v.insert("item_set_id", item_set_id);
        Ok(v)
    }
    /// The Java expression for this mod's block or item `r` as an `Item`.
    fn item_expr(&self, r: &str) -> Result<String, FeatureError> {
        let full = resolve_ref(self.m, r).map_err(FeatureError::Template)?;
        let id = full.split_once(':').map_or(full.as_str(), |(_, p)| p);
        let key = if self.m.find(FeatureKind::Block, id).is_some() {
            "block_item_ref"
        } else {
            "item_ref"
        };
        let v = self.vals(id)?;
        fill(self.t(key)?, &v)
    }
}

fn prop<'a>(f: &'a Feature, k: &str) -> Option<&'a Value> {
    f.props.get(k)
}
fn int(f: &Feature, k: &str) -> i64 {
    prop(f, k).and_then(Value::as_integer).unwrap_or_default()
}
fn float(f: &Feature, k: &str) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    prop(f, k)
        .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
        .unwrap_or_default()
}
fn text<'a>(f: &'a Feature, k: &str) -> &'a str {
    prop(f, k).and_then(Value::as_str).unwrap_or_default()
}
fn flag(f: &Feature, k: &str) -> bool {
    prop(f, k).and_then(Value::as_bool).unwrap_or_default()
}

fn block_chain(f: &Feature) -> String {
    let mut c = format!(
        ".strength({:?}F, {:?}F)",
        float(f, "hardness"),
        float(f, "resistance")
    );
    if int(f, "light") > 0 {
        let _ = write!(c, ".lightLevel(state -> {})", int(f, "light"));
    }
    if flag(f, "requires_tool") {
        c.push_str(".requiresCorrectToolForDrops()");
    }
    c
}

fn item_chain(f: &Feature) -> String {
    let mut c = if int(f, "durability") > 0 {
        format!(".durability({})", int(f, "durability"))
    } else {
        format!(".stacksTo({})", int(f, "stack_size"))
    };
    let _ = write!(
        c,
        ".rarity(Rarity.{})",
        text(f, "rarity").to_ascii_uppercase()
    );
    if flag(f, "fire_resistant") {
        c.push_str(".fireResistant()");
    }
    c
}

const LEVEL_NAMES: [&str; 5] = [
    "",
    "COMMANDS_MODERATOR",
    "COMMANDS_GAMEMASTER",
    "COMMANDS_ADMIN",
    "COMMANDS_OWNER",
];

fn rgb(f: &Feature) -> [u8; 3] {
    let hex = text(f, "color").trim_start_matches('#');
    let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2).unwrap_or("80"), 16).unwrap_or(0x80);
    [byte(0), byte(2), byte(4)]
}

fn json_file(v: &Json) -> Vec<u8> {
    let mut s = serde_json::to_string_pretty(v).expect("json serializes");
    s.push('\n');
    s.into_bytes()
}

/// Every UMMP-owned file for this manifest, keyed by path relative to the project root.
pub fn render(m: &ModManifest) -> Result<BTreeMap<PathBuf, Vec<u8>>, FeatureError> {
    validate(m)?;
    let era = feature_era(m.loader, &m.minecraft)?;
    let d = dialect(&m.minecraft);
    let mut extra = String::new();
    for k in ["rl_import", "permission_import"] {
        // An era may override the dialect (Forge 1.16 keeps MCP class names).
        let import = era
            .templates
            .get(k)
            .map(String::as_str)
            .or_else(|| d.get(k).and_then(Value::as_str));
        if let Some(i) = import.filter(|i| !i.is_empty()) {
            let _ = writeln!(extra, "import {i};");
        }
    }
    let base: Vals = [
        ("package", m.package.clone()),
        ("main_class", m.main_class.clone()),
        ("mod_id", m.mod_id.clone()),
        ("extra_imports", extra),
    ]
    .into_iter()
    .collect();
    let cx = Ctx { m, era, d, base };
    let features: Vec<Feature> = m.features.iter().map(|f| with_defaults(m, f)).collect();
    let of = |k: FeatureKind| features.iter().filter(move |f| f.kind == k);

    let res = "src/main/resources";
    let md = &m.mod_id;
    let mut files = BTreeMap::new();
    let mut lang = serde_json::Map::new();
    lang.insert(format!("{md}.name"), json!(m.name));
    let mut fields = String::new();
    let mut commands = String::new();
    let item_defs = cx.d_bool("item_definitions");
    let model_ref = |kind: &str, id: &str| format!("{md}:{kind}/{id}");

    let mut pickaxe = Vec::new();
    for f in of(FeatureKind::Block) {
        let mut v = cx.vals(&f.id)?;
        v.insert("chain", block_chain(f));
        let props = fill(cx.t("block_props")?, &v)?;
        v.insert("block_props", props);
        fields.push_str(&fill(cx.t("block")?, &v)?);
        let name = text(f, "name");
        lang.insert(format!("block.{md}.{}", f.id), json!(name));
        lang.insert(format!("item.{md}.{}", f.id), json!(name));
        let a = format!("{res}/assets/{md}");
        files.insert(
            format!("{a}/blockstates/{}.json", f.id),
            json_file(&json!({"variants": {"": {"model": model_ref("block", &f.id)}}})),
        );
        files.insert(format!("{a}/models/block/{}.json", f.id), json_file(&json!({"parent": "minecraft:block/cube_all", "textures": {"all": model_ref("block", &f.id)}})));
        files.insert(
            format!("{a}/models/item/{}.json", f.id),
            json_file(&json!({"parent": model_ref("block", &f.id)})),
        );
        if item_defs {
            files.insert(format!("{a}/items/{}.json", f.id), json_file(&json!({"model": {"type": "minecraft:model", "model": model_ref("block", &f.id)}})));
        }
        files.insert(
            format!("{a}/textures/block/{}.png", f.id),
            solid_png(rgb(f)),
        );
        files.insert(
            format!("{res}/data/{md}/{}/blocks/{}.json", cx.d_str("loot_dir"), f.id),
            json_file(&json!({"type": "minecraft:block", "pools": [{"rolls": 1, "entries": [{"type": "minecraft:item", "name": format!("{md}:{}", f.id)}], "conditions": [{"condition": "minecraft:survives_explosion"}]}]})),
        );
        if flag(f, "requires_tool") {
            pickaxe.push(format!("{md}:{}", f.id));
        }
    }
    if !pickaxe.is_empty() {
        files.insert(
            format!(
                "{res}/data/minecraft/tags/{}/mineable/pickaxe.json",
                cx.d_str("tag_dir")
            ),
            json_file(&json!({"replace": false, "values": pickaxe})),
        );
    }

    for f in of(FeatureKind::Item) {
        let mut v = cx.vals(&f.id)?;
        v.insert("chain", item_chain(f));
        let props = fill(cx.t("item_props")?, &v)?;
        v.insert("item_props", props);
        fields.push_str(&fill(cx.t("item")?, &v)?);
        lang.insert(format!("item.{md}.{}", f.id), json!(text(f, "name")));
        let a = format!("{res}/assets/{md}");
        files.insert(format!("{a}/models/item/{}.json", f.id), json_file(&json!({"parent": "minecraft:item/generated", "textures": {"layer0": model_ref("item", &f.id)}})));
        if item_defs {
            files.insert(format!("{a}/items/{}.json", f.id), json_file(&json!({"model": {"type": "minecraft:model", "model": model_ref("item", &f.id)}})));
        }
        files.insert(format!("{a}/textures/item/{}.png", f.id), solid_png(rgb(f)));
    }

    for f in of(FeatureKind::CreativeTab) {
        let mut v = cx.vals(&f.id)?;
        let listed: Vec<String> = prop(f, "items").and_then(Value::as_array).map_or_else(
            || {
                of(FeatureKind::Block)
                    .chain(of(FeatureKind::Item))
                    .map(|x| x.id.clone())
                    .collect()
            },
            |list| {
                list.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            },
        );
        let mut entries = String::new();
        for r in &listed {
            let mut e = v.clone();
            e.insert("ref", cx.item_expr(r)?);
            entries.push_str(&fill(cx.t("tab_entry")?, &e)?);
        }
        v.insert("entries", entries);
        v.insert("icon", cx.item_expr(text(f, "icon"))?);
        fields.push_str(&fill(cx.t("tab")?, &v)?);
        lang.insert(format!("itemGroup.{md}.{}", f.id), json!(text(f, "title")));
    }

    for f in of(FeatureKind::Command) {
        let mut v = cx.vals(&f.id)?;
        let level = usize::try_from(int(f, "permission")).unwrap_or(0).min(4);
        if level > 0 {
            let mut p = v.clone();
            p.insert("level", level.to_string());
            p.insert("level_name", LEVEL_NAMES[level].to_string());
            let perm = fill(cx.d_str("permission"), &p)?;
            v.insert("permission", perm);
        }
        v.insert("reply", super::java_string(text(f, "reply")));
        commands.push_str(&fill(cx.t("command")?, &v)?);
    }

    let string_ing = cx.d_bool("string_ingredients");
    let ingredient = |r: &str| -> Result<Json, FeatureError> {
        let id = resolve_ref(m, r).map_err(FeatureError::Template)?;
        Ok(if string_ing {
            json!(id)
        } else {
            json!({"item": id})
        })
    };
    for f in of(FeatureKind::Recipe) {
        let result = resolve_ref(m, text(f, "result")).map_err(FeatureError::Template)?;
        let mut out = serde_json::Map::new();
        out.insert(cx.d_str("result_key").to_string(), json!(result));
        out.insert("count".into(), json!(int(f, "count")));
        let body = if text(f, "kind") == "shaped" {
            let mut key = serde_json::Map::new();
            for (k, r) in prop(f, "keys")
                .and_then(Value::as_table)
                .into_iter()
                .flatten()
            {
                key.insert(k.clone(), ingredient(r.as_str().unwrap_or_default())?);
            }
            let pattern: Vec<&str> = prop(f, "pattern")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            json!({"type": "minecraft:crafting_shaped", "pattern": pattern, "key": key, "result": out})
        } else {
            let ings = prop(f, "ingredients")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(&ingredient)
                .collect::<Result<Vec<_>, _>>()?;
            json!({"type": "minecraft:crafting_shapeless", "ingredients": ings, "result": out})
        };
        files.insert(
            format!("{res}/data/{md}/{}/{}.json", cx.d_str("recipe_dir"), f.id),
            json_file(&body),
        );
    }

    let mut cv = cx.base.clone();
    cv.insert("fields", fields);
    cv.insert("commands", commands);
    let content = fill(cx.t("content")?.trim_start(), &cv)?;
    files.insert(content_path(m), content.into_bytes());
    files.insert(
        format!("{res}/assets/{md}/lang/en_us.json"),
        json_file(&Json::Object(lang)),
    );
    Ok(files
        .into_iter()
        .map(|(k, v)| (PathBuf::from(k), v))
        .collect())
}

/// Slash path of the generated content class.
#[must_use]
pub fn content_path(m: &ModManifest) -> String {
    format!(
        "src/main/java/{}/{}Content.java",
        m.package.replace('.', "/"),
        m.main_class
    )
}
