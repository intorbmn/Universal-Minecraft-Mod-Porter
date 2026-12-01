//! Community rule files (Phase 14.C, ADR 0023).
//!
//! A rule file is TOML with `schema = 1`, `[[mapping]]` rows (the same fields as
//! [`Mapping`]), `[[compatibility]]` rows and `[[case]]` rows. Every mapping must be covered
//! by a case in the same file, and the case is *run* with the real token renamer, so a rule
//! that does not do what its author says fails validation with `file:line`.

use crate::knowledge::{Compatibility, KnowledgeBase, Mapping};
use crate::migration::{RenameRule, SourceTransformer, TokenRenameTransformer};
use crate::persistence::DbError;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use toml::Spanned;

/// The only schema this version reads.
pub const SCHEMA: u32 = 1;
/// Untrusted input limits: one rule file, and the number of files in a directory.
const MAX_FILE_BYTES: u64 = 1 << 20;
const MAX_FILES: usize = 10_000;
/// Names that belong to the real game. Allowed in community data, warned about so that
/// the author knows they must not be copied into this repository's tests.
const REAL_API_PREFIXES: [&str; 2] = ["net.minecraft.", "com.mojang."];

/// A problem with a file, reported as `file:line: message`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub file: PathBuf,
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file.display(), self.line, self.message)
    }
}

/// A parsed row and the line it starts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located<T> {
    pub line: usize,
    pub value: T,
}

/// A test for one rule: `input` must become `expected`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleCase {
    /// `from_api` of the mapping this case covers.
    pub rule: String,
    /// Narrow the case to one row when the same `from_api` appears in several versions.
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub loader: Option<String>,
    pub input: String,
    pub expected: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawMapping {
    version: String,
    loader: String,
    from_api: String,
    to_api: String,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    confidence: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawCompat {
    minecraft_version: String,
    loader: String,
    loader_version: String,
    status: String,
    #[serde(default)]
    notes: Option<String>,
}

/// The three row lists shared by rule files and recipes.
#[derive(Debug, Default)]
pub(crate) struct RawRows {
    pub mapping: Vec<Spanned<RawMapping>>,
    pub compatibility: Vec<Spanned<RawCompat>>,
    pub case: Vec<Spanned<RuleCase>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    #[allow(dead_code)]
    schema: u32,
    #[serde(default)]
    mapping: Vec<Spanned<RawMapping>>,
    #[serde(default)]
    compatibility: Vec<Spanned<RawCompat>>,
    #[serde(default)]
    case: Vec<Spanned<RuleCase>>,
}

#[derive(Debug, Clone, Default)]
pub struct RuleSet {
    pub file: PathBuf,
    pub mappings: Vec<Located<Mapping>>,
    pub compatibilities: Vec<Located<Compatibility>>,
    pub cases: Vec<Located<RuleCase>>,
}

#[derive(Debug, Clone, Default)]
pub struct ValidationReport {
    pub files: usize,
    pub mappings: usize,
    pub compatibilities: usize,
    pub cases: usize,
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

impl ValidationReport {
    #[must_use]
    pub const fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RuleFileError {
    #[error("io: {0}")]
    Io(String),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error("{} problem(s) found; nothing was imported", .0.errors.len())]
    Rejected(ValidationReport),
}

/// What an import would add. Building it writes nothing.
#[derive(Debug, Clone, Default)]
pub struct ImportPlan {
    pub files: usize,
    pub mappings: Vec<Mapping>,
    pub compatibilities: Vec<Compatibility>,
    pub warnings: Vec<Issue>,
}

impl ImportPlan {
    /// Writes the planned rows into `kb`.
    pub fn apply(&self, kb: &KnowledgeBase) -> Result<(), DbError> {
        for m in &self.mappings {
            kb.insert_mapping(m)?;
        }
        for c in &self.compatibilities {
            kb.insert_compatibility(c)?;
        }
        Ok(())
    }
}

fn line_of(text: &str, offset: usize) -> usize {
    text.get(..offset).unwrap_or(text).matches('\n').count() + 1
}

fn issue(file: &Path, line: usize, message: impl Into<String>) -> Issue {
    Issue {
        file: file.to_path_buf(),
        line,
        message: message.into(),
    }
}

/// Reads and checks the `schema` key before any other shape is looked at, so a file from a
/// newer UMMP gets a clear message rather than a confusing field error.
pub(crate) fn check_schema(file: &Path, table: &toml::Table) -> Result<(), Issue> {
    match table.get("schema") {
        None => Err(issue(
            file,
            1,
            format!("missing `schema` key (this UMMP reads schema {SCHEMA})"),
        )),
        Some(toml::Value::Integer(n)) if *n == i64::from(SCHEMA) => Ok(()),
        Some(toml::Value::Integer(n)) => Err(issue(
            file,
            1,
            format!("unsupported schema {n}: this UMMP reads schema {SCHEMA}"),
        )),
        Some(_) => Err(issue(file, 1, "`schema` must be an integer")),
    }
}

/// Turns raw rows into a [`RuleSet`], checking each row on its own.
pub(crate) fn build_ruleset(file: &Path, text: &str, rows: RawRows) -> Result<RuleSet, Vec<Issue>> {
    let mut set = RuleSet {
        file: file.to_path_buf(),
        ..RuleSet::default()
    };
    let mut errors = Vec::new();
    for m in rows.mapping {
        let line = line_of(text, m.span().start);
        let m = m.into_inner();
        let confidence = m.confidence.unwrap_or(0.8);
        if !(0.0..=1.0).contains(&confidence) {
            errors.push(issue(
                file,
                line,
                format!("confidence {confidence} is outside 0.0..=1.0"),
            ));
            continue;
        }
        if m.from_api.trim().is_empty() || m.to_api.trim().is_empty() {
            errors.push(issue(
                file,
                line,
                "`from_api` and `to_api` must not be empty",
            ));
            continue;
        }
        set.mappings.push(Located {
            line,
            value: Mapping {
                version: m.version,
                loader: m.loader,
                from_api: m.from_api,
                to_api: m.to_api,
                kind: m.kind.unwrap_or_else(|| "rename".into()),
                source: m.source.unwrap_or_else(|| "community".into()),
                confidence,
            },
        });
    }
    for c in rows.compatibility {
        let line = line_of(text, c.span().start);
        let c = c.into_inner();
        if c.status.trim().is_empty() {
            errors.push(issue(file, line, "`status` must not be empty"));
            continue;
        }
        set.compatibilities.push(Located {
            line,
            value: Compatibility {
                minecraft_version: c.minecraft_version,
                loader: c.loader,
                loader_version: c.loader_version,
                status: c.status,
                notes: c.notes,
            },
        });
    }
    for c in rows.case {
        let line = line_of(text, c.span().start);
        set.cases.push(Located {
            line,
            value: c.into_inner(),
        });
    }
    if errors.is_empty() {
        Ok(set)
    } else {
        Err(errors)
    }
}

/// Parses one rule file.
pub fn parse_ruleset(file: &Path, text: &str) -> Result<RuleSet, Vec<Issue>> {
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| {
        vec![issue(
            file,
            e.span().map_or(1, |s| line_of(text, s.start)),
            format!("invalid TOML: {}", e.message()),
        )]
    })?;
    check_schema(file, &table).map_err(|i| vec![i])?;
    let raw: RawFile = toml::from_str(text).map_err(|e: toml::de::Error| {
        vec![issue(
            file,
            e.span().map_or(1, |s| line_of(text, s.start)),
            e.message().to_string(),
        )]
    })?;
    build_ruleset(
        file,
        text,
        RawRows {
            mapping: raw.mapping,
            compatibility: raw.compatibility,
            case: raw.case,
        },
    )
}

fn has_real_name(s: &str) -> bool {
    REAL_API_PREFIXES.iter().any(|p| s.contains(p))
}

/// Runs one case against one mapping with the real renamer.
fn run_case(m: &Mapping, case: &RuleCase) -> Result<(), String> {
    let rule = RenameRule {
        from: m.from_api.clone(),
        to: m.to_api.clone(),
        kind: m.kind.clone(),
        confidence: m.confidence,
        version: m.version.clone(),
    };
    let (out, _) = TokenRenameTransformer.transform(&case.input, std::slice::from_ref(&rule));
    if out == case.expected {
        Ok(())
    } else {
        Err(format!(
            "case for rule `{}` ({} {}) failed: expected {:?}, got {:?}",
            m.from_api, m.loader, m.version, case.expected, out
        ))
    }
}

fn case_matches(case: &RuleCase, m: &Mapping) -> bool {
    case.rule == m.from_api
        && case.version.as_ref().is_none_or(|v| *v == m.version)
        && case.loader.as_ref().is_none_or(|l| *l == m.loader)
}

type MappingKey = (String, String, String, String);

/// Cross-file checks: duplicates, conflicts (also against `builtin`), case coverage and
/// running every case.
pub fn validate_sets(
    sets: &[RuleSet],
    builtin: Option<&KnowledgeBase>,
) -> Result<ValidationReport, DbError> {
    let mut report = ValidationReport {
        files: sets.len(),
        ..ValidationReport::default()
    };
    let mut seen: BTreeMap<MappingKey, (String, PathBuf, usize)> = BTreeMap::new();
    let mut seen_compat: BTreeMap<(String, String, String), (String, PathBuf, usize)> =
        BTreeMap::new();

    let mut builtin_maps: Vec<Mapping> = Vec::new();
    let mut builtin_compat: Vec<Compatibility> = Vec::new();
    if let Some(kb) = builtin {
        let mut loaders: Vec<&str> = sets
            .iter()
            .flat_map(|s| {
                s.mappings
                    .iter()
                    .map(|m| m.value.loader.as_str())
                    .chain(s.compatibilities.iter().map(|c| c.value.loader.as_str()))
            })
            .collect();
        loaders.sort_unstable();
        loaders.dedup();
        for loader in loaders {
            builtin_maps.extend(kb.mappings_by_loader(loader)?);
            builtin_compat.extend(kb.compatibilities_by_loader(loader)?);
        }
    }

    for set in sets {
        report.mappings += set.mappings.len();
        report.compatibilities += set.compatibilities.len();
        report.cases += set.cases.len();

        for m in &set.mappings {
            let v = &m.value;
            let key = (
                v.version.clone(),
                v.loader.clone(),
                v.from_api.clone(),
                v.kind.clone(),
            );
            if let Some((to, file, line)) = seen.get(&key) {
                let msg = if *to == v.to_api {
                    format!("duplicate of the rule at {}:{line}", file.display())
                } else {
                    format!(
                        "conflicts with the rule at {}:{line}: `{}` maps to `{to}` there and `{}` here",
                        file.display(),
                        v.from_api,
                        v.to_api
                    )
                };
                report.errors.push(issue(&set.file, m.line, msg));
            } else {
                seen.insert(key, (v.to_api.clone(), set.file.clone(), m.line));
            }
            for b in builtin_maps.iter().filter(|b| {
                b.version == v.version
                    && b.loader == v.loader
                    && b.from_api == v.from_api
                    && b.kind == v.kind
            }) {
                let msg = if b.to_api == v.to_api {
                    "already in the built-in knowledge base".to_string()
                } else {
                    format!(
                        "conflicts with a built-in rule: `{}` maps to `{}` there and `{}` here",
                        v.from_api, b.to_api, v.to_api
                    )
                };
                report.errors.push(issue(&set.file, m.line, msg));
            }
            if !set.cases.iter().any(|c| case_matches(&c.value, v)) {
                report.errors.push(issue(
                    &set.file,
                    m.line,
                    format!(
                        "no [[case]] covers rule `{}` ({} {}); add one with rule = \"{}\"",
                        v.from_api, v.loader, v.version, v.from_api
                    ),
                ));
            }
        }

        for c in &set.compatibilities {
            let v = &c.value;
            let key = (
                v.minecraft_version.clone(),
                v.loader.clone(),
                v.loader_version.clone(),
            );
            if let Some((status, file, line)) = seen_compat.get(&key) {
                let msg = if *status == v.status {
                    format!("duplicate of the row at {}:{line}", file.display())
                } else {
                    format!(
                        "conflicts with the row at {}:{line}: status `{status}` there, `{}` here",
                        file.display(),
                        v.status
                    )
                };
                report.errors.push(issue(&set.file, c.line, msg));
            } else {
                seen_compat.insert(key, (v.status.clone(), set.file.clone(), c.line));
            }
            for b in builtin_compat.iter().filter(|b| {
                b.minecraft_version == v.minecraft_version
                    && b.loader == v.loader
                    && b.loader_version == v.loader_version
            }) {
                let msg = if b.status == v.status {
                    "already in the built-in knowledge base".to_string()
                } else {
                    format!(
                        "conflicts with a built-in row: status `{}` there, `{}` here",
                        b.status, v.status
                    )
                };
                report.errors.push(issue(&set.file, c.line, msg));
            }
        }

        for c in &set.cases {
            let matched: Vec<&Mapping> = set
                .mappings
                .iter()
                .map(|m| &m.value)
                .filter(|m| case_matches(&c.value, m))
                .collect();
            if matched.is_empty() {
                report.errors.push(issue(
                    &set.file,
                    c.line,
                    format!(
                        "case names rule `{}` but no [[mapping]] in this file matches it",
                        c.value.rule
                    ),
                ));
                continue;
            }
            for m in matched {
                if let Err(msg) = run_case(m, &c.value) {
                    report.errors.push(issue(&set.file, c.line, msg));
                }
            }
            if has_real_name(&c.value.input) || has_real_name(&c.value.expected) {
                report.warnings.push(issue(
                    &set.file,
                    c.line,
                    "case uses a real-looking Minecraft name: fine for community data, but do not copy it into this repository's tests",
                ));
            }
        }
    }
    Ok(report)
}

/// Every `*.toml` under `dir`, sorted. Symlinks are skipped, so a rule directory cannot
/// point the reader at files outside itself.
fn collect_files(dir: &Path) -> Result<Vec<PathBuf>, RuleFileError> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let entries = std::fs::read_dir(&d)
            .map_err(|e| RuleFileError::Io(format!("{}: {e}", d.display())))?;
        for entry in entries {
            let entry = entry.map_err(|e| RuleFileError::Io(e.to_string()))?;
            let kind = entry
                .file_type()
                .map_err(|e| RuleFileError::Io(e.to_string()))?;
            let path = entry.path();
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "toml") {
                out.push(path);
                if out.len() > MAX_FILES {
                    return Err(RuleFileError::Io(format!(
                        "more than {MAX_FILES} rule files under {}",
                        dir.display()
                    )));
                }
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Reads and parses the rule files under `dir`; files that fail to parse become errors.
fn load_sets(dir: &Path) -> Result<(Vec<RuleSet>, Vec<Issue>, usize), RuleFileError> {
    let files = collect_files(dir)?;
    let total = files.len();
    let mut sets = Vec::new();
    let mut errors = Vec::new();
    for file in files {
        let size = std::fs::metadata(&file)
            .map_err(|e| RuleFileError::Io(format!("{}: {e}", file.display())))?
            .len();
        if size > MAX_FILE_BYTES {
            errors.push(issue(
                &file,
                1,
                format!("file is {size} bytes; the limit is {MAX_FILE_BYTES}"),
            ));
            continue;
        }
        let text = std::fs::read_to_string(&file)
            .map_err(|e| RuleFileError::Io(format!("{}: {e}", file.display())))?;
        match parse_ruleset(&file, &text) {
            Ok(set) => sets.push(set),
            Err(mut issues) => errors.append(&mut issues),
        }
    }
    Ok((sets, errors, total))
}

/// Validates every `*.toml` file under `dir` (symlinks are skipped).
pub fn validate_dir(
    dir: &Path,
    builtin: Option<&KnowledgeBase>,
) -> Result<ValidationReport, RuleFileError> {
    let (sets, mut errors, total) = load_sets(dir)?;
    let mut report = validate_sets(&sets, builtin)?;
    report.files = total;
    errors.append(&mut report.errors);
    report.errors = errors;
    Ok(report)
}

/// Validates `dir` and, only when it has no errors, lists what an import would add.
pub fn plan_import(dir: &Path, kb: &KnowledgeBase) -> Result<ImportPlan, RuleFileError> {
    let (sets, mut errors, total) = load_sets(dir)?;
    let mut report = validate_sets(&sets, Some(kb))?;
    report.files = total;
    errors.append(&mut report.errors);
    report.errors = errors;
    if !report.is_ok() {
        return Err(RuleFileError::Rejected(report));
    }
    let mut plan = ImportPlan {
        files: total,
        warnings: report.warnings,
        ..ImportPlan::default()
    };
    for set in sets {
        plan.mappings
            .extend(set.mappings.into_iter().map(|m| m.value));
        plan.compatibilities
            .extend(set.compatibilities.into_iter().map(|c| c.value));
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    const GOOD: &str = r#"schema = 1

[[mapping]]
version = "1.21"
loader = "fabric"
from_api = "DemoWidget"
to_api = "DemoGadget"
kind = "rename"
confidence = 0.9

[[case]]
rule = "DemoWidget"
input = "class A { DemoWidget w; }"
expected = "class A { DemoGadget w; }"
"#;

    fn dir_with(files: &[(&str, &str)]) -> TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        dir
    }

    fn mem_kb() -> KnowledgeBase {
        KnowledgeBase::open(Path::new(":memory:")).unwrap()
    }

    #[test]
    fn valid_set_passes_and_counts_rows() {
        let dir = dir_with(&[("rules/a.toml", GOOD)]);
        let report = validate_dir(dir.path(), None).unwrap();
        assert!(report.is_ok(), "{:?}", report.errors);
        assert_eq!((report.files, report.mappings, report.cases), (1, 1, 1));
    }

    #[test]
    fn validate_rejects_rule_without_case() {
        let no_case = GOOD.split("[[case]]").next().unwrap();
        let dir = dir_with(&[("a.toml", no_case)]);
        let report = validate_dir(dir.path(), None).unwrap();
        assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
        let text = report.errors[0].to_string();
        assert!(text.contains("a.toml:"), "{text}");
        assert!(text.contains("no [[case]]"), "{text}");
        assert!(text.contains("DemoWidget"), "{text}");
    }

    #[test]
    fn validate_runs_cases_and_reports_failure_with_file_line() {
        let wrong = GOOD.replace("class A { DemoGadget w; }", "class A { SomethingElse w; }");
        let dir = dir_with(&[("a.toml", &wrong)]);
        let report = validate_dir(dir.path(), None).unwrap();
        assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
        let issue = &report.errors[0];
        assert!(issue.file.ends_with("a.toml"));
        // The `[[case]]` header is on line 11 of GOOD.
        assert_eq!(issue.line, 11);
        assert!(issue.message.contains("expected"), "{}", issue.message);
        assert!(issue.message.contains("DemoGadget"), "{}", issue.message);
    }

    #[test]
    fn schema_version_mismatch_is_refused() {
        let dir = dir_with(&[("a.toml", &GOOD.replace("schema = 1", "schema = 2"))]);
        let report = validate_dir(dir.path(), None).unwrap();
        assert_eq!(report.errors.len(), 1);
        assert!(report.errors[0].message.contains("schema 2"));
        assert!(report.errors[0].message.contains("schema 1"));
    }

    #[test]
    fn missing_schema_is_refused() {
        let dir = dir_with(&[("a.toml", &GOOD.replace("schema = 1", ""))]);
        let report = validate_dir(dir.path(), None).unwrap();
        assert!(report.errors[0].message.contains("schema"));
    }

    #[test]
    fn same_rule_with_two_targets_is_a_conflict() {
        let other = GOOD.replace("DemoGadget", "DemoDevice");
        let dir = dir_with(&[("a.toml", GOOD), ("b.toml", &other)]);
        let report = validate_dir(dir.path(), None).unwrap();
        assert!(
            report
                .errors
                .iter()
                .any(|e| e.message.contains("conflicts")),
            "{:?}",
            report.errors
        );
    }

    #[test]
    fn identical_rule_twice_is_a_duplicate() {
        let dir = dir_with(&[("a.toml", GOOD), ("b.toml", GOOD)]);
        let report = validate_dir(dir.path(), None).unwrap();
        assert!(
            report
                .errors
                .iter()
                .any(|e| e.message.contains("duplicate")),
            "{:?}",
            report.errors
        );
    }

    #[test]
    fn rule_that_conflicts_with_the_built_in_kb_is_an_error() {
        let kb = mem_kb();
        kb.insert_mapping(&Mapping {
            version: "1.21".into(),
            loader: "fabric".into(),
            from_api: "DemoWidget".into(),
            to_api: "DemoDevice".into(),
            kind: "rename".into(),
            source: "built-in".into(),
            confidence: 0.9,
        })
        .unwrap();
        let dir = dir_with(&[("a.toml", GOOD)]);
        let report = validate_dir(dir.path(), Some(&kb)).unwrap();
        assert!(
            report
                .errors
                .iter()
                .any(|e| e.message.contains("built-in") && e.message.contains("DemoDevice")),
            "{:?}",
            report.errors
        );
    }

    #[test]
    fn case_for_an_unknown_rule_is_an_error() {
        let extra = format!("{GOOD}\n[[case]]\nrule = \"Nope\"\ninput = \"a\"\nexpected = \"b\"\n");
        let dir = dir_with(&[("a.toml", &extra)]);
        let report = validate_dir(dir.path(), None).unwrap();
        assert!(report.errors.iter().any(|e| e.message.contains("Nope")));
    }

    #[test]
    fn real_looking_names_in_cases_only_warn() {
        let real = GOOD
            .replace(
                "class A { DemoWidget w; }",
                "import net.minecraft.DemoWidget;",
            )
            .replace(
                "class A { DemoGadget w; }",
                "import net.minecraft.DemoGadget;",
            );
        let dir = dir_with(&[("a.toml", &real)]);
        let report = validate_dir(dir.path(), None).unwrap();
        assert!(report.is_ok(), "{:?}", report.errors);
        assert_eq!(report.warnings.len(), 1);
    }

    #[test]
    fn confidence_out_of_range_is_an_error() {
        let dir = dir_with(&[("a.toml", &GOOD.replace("0.9", "1.5"))]);
        let report = validate_dir(dir.path(), None).unwrap();
        assert!(report.errors[0].message.contains("confidence"));
    }

    #[test]
    fn unknown_key_is_an_error_not_ignored() {
        let dir = dir_with(&[("a.toml", &GOOD.replace("kind =", "kinds ="))]);
        let report = validate_dir(dir.path(), None).unwrap();
        assert!(!report.is_ok());
    }

    #[test]
    fn plan_import_writes_nothing_and_apply_inserts() {
        let dir = dir_with(&[("a.toml", GOOD)]);
        let kb = mem_kb();
        let plan = plan_import(dir.path(), &kb).unwrap();
        assert_eq!(plan.mappings.len(), 1);
        assert!(kb.mappings_by_loader("fabric").unwrap().is_empty());
        plan.apply(&kb).unwrap();
        let rows = kb.mappings_by_loader("fabric").unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].source, "community");
    }

    #[test]
    fn plan_import_refuses_an_invalid_directory() {
        let dir = dir_with(&[("a.toml", GOOD.split("[[case]]").next().unwrap())]);
        let kb = mem_kb();
        match plan_import(dir.path(), &kb) {
            Err(RuleFileError::Rejected(report)) => assert_eq!(report.errors.len(), 1),
            other => panic!("expected Rejected, got {other:?}"),
        }
    }
}
