//! Port recipes (Phase 14.D, ADR 0023): a named, shareable `recipe.toml`.
//!
//! A recipe holds migration options (`from`, `to`, `loader`, `min_confidence`) plus extra rename
//! rules and the cases that test them. The rules use the same rows as community rule files
//! ([`crate::rulefile`]).
//!
//! Not to be confused with [`crate::knowledge::Recipe`], the SQLite row the planner reads.

use crate::knowledge::KnowledgeBase;
use crate::persistence::DbError;
use crate::rulefile::{
    build_ruleset, check_schema, validate_sets, Issue, RawCompat, RawMapping, RawRows, RuleCase,
    RuleSet, ValidationReport,
};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use toml::Spanned;

const MAX_RECIPE_BYTES: u64 = 1 << 20;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRecipe {
    #[allow(dead_code)]
    schema: u32,
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    from: Option<String>,
    to: String,
    #[serde(default)]
    loader: Option<String>,
    #[serde(default)]
    min_confidence: Option<f64>,
    #[serde(default)]
    mapping: Vec<Spanned<RawMapping>>,
    #[serde(default)]
    compatibility: Vec<Spanned<RawCompat>>,
    #[serde(default)]
    case: Vec<Spanned<RuleCase>>,
}

#[derive(Debug, Clone)]
pub struct PortRecipe {
    pub file: PathBuf,
    pub name: String,
    pub description: String,
    pub from: Option<String>,
    pub to: String,
    pub loader: Option<String>,
    pub min_confidence: Option<f64>,
    pub rules: RuleSet,
}

#[derive(Debug, thiserror::Error)]
pub enum RecipeError {
    #[error("io: {0}")]
    Io(String),
    #[error("{}", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n"))]
    Invalid(Vec<Issue>),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error("{0}")]
    NotFound(String),
}

/// A recipe name is a file stem: lowercase letters, digits and `-` only, so a name can
/// never walk out of the recipes folder.
#[must_use]
pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn line_of(text: &str, offset: usize) -> usize {
    text.get(..offset).unwrap_or(text).matches('\n').count() + 1
}

/// Parses `recipe.toml` text. Row-level problems are returned together.
pub fn parse_recipe(file: &Path, text: &str) -> Result<PortRecipe, Vec<Issue>> {
    let err = |line: usize, message: String| {
        vec![Issue {
            file: file.to_path_buf(),
            line,
            message,
        }]
    };
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| {
        err(
            e.span().map_or(1, |s| line_of(text, s.start)),
            format!("invalid TOML: {}", e.message()),
        )
    })?;
    check_schema(file, &table).map_err(|i| vec![i])?;
    let raw: RawRecipe = toml::from_str(text).map_err(|e: toml::de::Error| {
        err(
            e.span().map_or(1, |s| line_of(text, s.start)),
            e.message().to_string(),
        )
    })?;
    let mut problems = Vec::new();
    if !is_valid_name(&raw.name) {
        problems.extend(err(
            1,
            format!(
                "recipe name `{}` must be 1-64 characters: lowercase letters, digits and `-`, not starting with `-`",
                raw.name
            ),
        ));
    }
    if raw.to.trim().is_empty() {
        problems.extend(err(1, "`to` must not be empty".into()));
    }
    if let Some(c) = raw.min_confidence {
        if !(0.0..=1.0).contains(&c) {
            problems.extend(err(1, format!("min_confidence {c} is outside 0.0..=1.0")));
        }
    }
    let rules = match build_ruleset(
        file,
        text,
        RawRows {
            mapping: raw.mapping,
            compatibility: raw.compatibility,
            case: raw.case,
        },
    ) {
        Ok(rules) => Some(rules),
        Err(mut issues) => {
            problems.append(&mut issues);
            None
        }
    };
    match rules {
        Some(rules) if problems.is_empty() => Ok(PortRecipe {
            file: file.to_path_buf(),
            name: raw.name,
            description: raw.description,
            from: raw.from,
            to: raw.to,
            loader: raw.loader,
            min_confidence: raw.min_confidence,
            rules,
        }),
        _ => Err(problems),
    }
}

/// Reads one recipe file (size-limited: recipes are untrusted input).
pub fn load_recipe(file: &Path) -> Result<PortRecipe, RecipeError> {
    let size = std::fs::metadata(file)
        .map_err(|e| RecipeError::Io(format!("{}: {e}", file.display())))?
        .len();
    if size > MAX_RECIPE_BYTES {
        return Err(RecipeError::Invalid(vec![Issue {
            file: file.to_path_buf(),
            line: 1,
            message: format!("file is {size} bytes; the limit is {MAX_RECIPE_BYTES}"),
        }]));
    }
    let text = std::fs::read_to_string(file)
        .map_err(|e| RecipeError::Io(format!("{}: {e}", file.display())))?;
    parse_recipe(file, &text).map_err(RecipeError::Invalid)
}

/// Checks a recipe like a rule file: duplicates, conflicts with `builtin`, covering cases,
/// and runs every case.
pub fn validate_recipe(
    recipe: &PortRecipe,
    builtin: Option<&KnowledgeBase>,
) -> Result<ValidationReport, DbError> {
    validate_sets(std::slice::from_ref(&recipe.rules), builtin)
}

/// Finds a recipe: an existing file path wins, otherwise `<recipes_dir>/<name>.toml`.
pub fn resolve_recipe(arg: &str, recipes_dir: &Path) -> Result<PathBuf, RecipeError> {
    let as_path = Path::new(arg);
    if as_path.is_file() {
        return Ok(as_path.to_path_buf());
    }
    if !is_valid_name(arg) {
        return Err(RecipeError::NotFound(format!(
            "`{arg}` is not a file and not a valid recipe name"
        )));
    }
    let candidate = recipes_dir.join(format!("{arg}.toml"));
    if candidate.is_file() {
        Ok(candidate)
    } else {
        Err(RecipeError::NotFound(format!(
            "no recipe `{arg}` in {}",
            recipes_dir.display()
        )))
    }
}

/// One line of `ummp recipe list`.
#[derive(Debug, Clone)]
pub struct RecipeSummary {
    pub name: String,
    pub description: String,
    pub to: String,
    pub loader: Option<String>,
    pub file: PathBuf,
}

/// Lists the `*.toml` files directly inside `dir`; broken files are returned as issues
/// instead of hiding the good ones. A missing folder is an empty list.
pub fn list_recipes(dir: &Path) -> Result<(Vec<RecipeSummary>, Vec<Issue>), RecipeError> {
    if !dir.is_dir() {
        return Ok((Vec::new(), Vec::new()));
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| RecipeError::Io(format!("{}: {e}", dir.display())))?
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    files.sort();
    let mut ok = Vec::new();
    let mut bad = Vec::new();
    for file in files {
        match load_recipe(&file) {
            Ok(r) => ok.push(RecipeSummary {
                name: r.name,
                description: r.description,
                to: r.to,
                loader: r.loader,
                file,
            }),
            Err(RecipeError::Invalid(mut issues)) => bad.append(&mut issues),
            Err(e) => return Err(e),
        }
    }
    Ok((ok, bad))
}

impl PortRecipe {
    /// A private copy of `base` with the recipe's rules added. `base` is never written, so
    /// a recipe cannot change the person's knowledge base file.
    pub fn overlay(&self, base: &KnowledgeBase) -> Result<KnowledgeBase, DbError> {
        let copy = base.duplicate_in_memory()?;
        for m in &self.rules.mappings {
            copy.insert_mapping(&m.value)?;
        }
        for c in &self.rules.compatibilities {
            copy.insert_compatibility(&c.value)?;
        }
        Ok(copy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::Mapping;
    use std::fs;

    const RECIPE: &str = r#"schema = 1
name = "demo-fabric-1-21-4"
description = "Demo recipe"
from = "1.21.1"
to = "1.21.4"
loader = "fabric"
min_confidence = 0.7

[[mapping]]
version = "1.21.4"
loader = "fabric"
from_api = "DemoWidget"
to_api = "DemoGadget"
confidence = 0.9

[[case]]
rule = "DemoWidget"
input = "DemoWidget w;"
expected = "DemoGadget w;"
"#;

    fn mem_kb() -> KnowledgeBase {
        KnowledgeBase::open(Path::new(":memory:")).unwrap()
    }

    #[test]
    fn parses_options_and_rules() {
        let r = parse_recipe(Path::new("r.toml"), RECIPE).unwrap();
        assert_eq!(r.name, "demo-fabric-1-21-4");
        assert_eq!(r.to, "1.21.4");
        assert_eq!(r.from.as_deref(), Some("1.21.1"));
        assert_eq!(r.loader.as_deref(), Some("fabric"));
        assert_eq!(r.min_confidence, Some(0.7));
        assert_eq!(r.rules.mappings.len(), 1);
        assert!(validate_recipe(&r, None).unwrap().is_ok());
    }

    #[test]
    fn recipe_without_a_case_fails_validation() {
        let no_case = RECIPE.split("[[case]]").next().unwrap();
        let r = parse_recipe(Path::new("r.toml"), no_case).unwrap();
        let report = validate_recipe(&r, None).unwrap();
        assert_eq!(report.errors.len(), 1);
        assert!(report.errors[0].message.contains("no [[case]]"));
    }

    #[test]
    fn schema_mismatch_and_bad_names_are_refused() {
        let issues = parse_recipe(
            Path::new("r.toml"),
            &RECIPE.replace("schema = 1", "schema = 9"),
        )
        .unwrap_err();
        assert!(issues[0].message.contains("schema 9"));
        for bad in ["../evil", "Has Caps", "-lead", ""] {
            let text = RECIPE.replace("demo-fabric-1-21-4", bad);
            let issues = parse_recipe(Path::new("r.toml"), &text).unwrap_err();
            assert!(
                issues.iter().any(|i| i.message.contains("recipe name")),
                "{bad}: {issues:?}"
            );
        }
    }

    #[test]
    fn overlay_adds_rules_without_touching_the_base_kb() {
        let base = mem_kb();
        base.insert_mapping(&Mapping {
            version: "1.21".into(),
            loader: "fabric".into(),
            from_api: "DemoOld".into(),
            to_api: "DemoNew".into(),
            kind: "rename".into(),
            source: "built-in".into(),
            confidence: 0.9,
        })
        .unwrap();
        let r = parse_recipe(Path::new("r.toml"), RECIPE).unwrap();
        let merged = r.overlay(&base).unwrap();
        assert_eq!(merged.mappings_by_loader("fabric").unwrap().len(), 2);
        assert_eq!(base.mappings_by_loader("fabric").unwrap().len(), 1);
    }

    #[test]
    fn resolve_prefers_a_file_then_a_name_in_the_recipes_folder() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("demo-fabric-1-21-4.toml"), RECIPE).unwrap();
        let by_name = resolve_recipe("demo-fabric-1-21-4", dir.path()).unwrap();
        assert!(by_name.ends_with("demo-fabric-1-21-4.toml"));
        let by_path = resolve_recipe(by_name.to_str().unwrap(), Path::new("/nonexistent")).unwrap();
        assert_eq!(by_path, by_name);
        assert!(matches!(
            resolve_recipe("missing", dir.path()),
            Err(RecipeError::NotFound(_))
        ));
        // A name with a path separator is not a name and cannot leave the folder.
        assert!(matches!(
            resolve_recipe("../x", dir.path()),
            Err(RecipeError::NotFound(_))
        ));
    }

    #[test]
    fn list_returns_good_recipes_and_reports_broken_ones() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.toml"), RECIPE).unwrap();
        fs::write(dir.path().join("b.toml"), "schema = 1\nname = \"x\"\n").unwrap();
        let (ok, bad) = list_recipes(dir.path()).unwrap();
        assert_eq!(ok.len(), 1);
        assert_eq!(ok[0].to, "1.21.4");
        assert_eq!(bad.len(), 1);
        assert!(bad[0].file.ends_with("b.toml"));
        let (none, _) = list_recipes(&dir.path().join("absent")).unwrap();
        assert!(none.is_empty());
    }
}
