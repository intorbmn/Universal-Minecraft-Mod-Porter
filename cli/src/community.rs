//! `ummp kb ...` and `ummp recipe ...` (Phase 14.C/14.D, ADR 0023).
//!
//! Both only read community files and print findings. The one write, `kb import`, shows a
//! summary and asks first; without a terminal it needs `--yes`.

use crate::args::{KbCmd, RecipeCmd};
use crate::config::{data_dir, CliConfig};
use crate::exit::{CliFailure, ExitCode};
use crate::output;
use std::io::{BufRead, IsTerminal, Write as _};
use std::path::{Path, PathBuf};
use ummp_core::knowledge::KnowledgeBase;
use ummp_core::recipe::{list_recipes, load_recipe, resolve_recipe, validate_recipe, RecipeError};
use ummp_core::rulefile::{plan_import, validate_dir, Issue, RuleFileError, ValidationReport};

type Fail = Box<dyn std::error::Error>;

fn invalid(message: impl Into<String>) -> Fail {
    CliFailure::new(ExitCode::InvalidInput, message).into()
}

/// The folder `ummp recipe list` and `port --recipe <name>` look in.
#[must_use]
pub fn recipes_dir() -> PathBuf {
    data_dir().join("recipes")
}

/// Opens an existing KB file for conflict checks; `None` when no file was asked for.
fn existing_kb(path: Option<&Path>) -> Result<Option<KnowledgeBase>, Fail> {
    match path {
        None => Ok(None),
        Some(p) if !p.is_file() => Err(invalid(format!(
            "knowledge base {} does not exist",
            p.display()
        ))),
        Some(p) => Ok(Some(KnowledgeBase::open(p)?)),
    }
}

fn print_report(report: &ValidationReport) {
    for w in &report.warnings {
        println!("warning: {w}");
    }
    for e in &report.errors {
        println!("error: {e}");
    }
    println!(
        "{} file(s), {} mapping(s), {} compatibility row(s), {} case(s): {} error(s), {} warning(s)",
        report.files,
        report.mappings,
        report.compatibilities,
        report.cases,
        report.errors.len(),
        report.warnings.len()
    );
}

fn issues_json(issues: &[Issue]) -> Vec<serde_json::Value> {
    issues
        .iter()
        .map(|i| {
            serde_json::json!({
                "file": i.file.to_string_lossy(),
                "line": i.line,
                "message": i.message,
            })
        })
        .collect()
}

fn report_json(report: &ValidationReport) -> serde_json::Value {
    serde_json::json!({
        "ok": report.is_ok(),
        "files": report.files,
        "mappings": report.mappings,
        "compatibilities": report.compatibilities,
        "cases": report.cases,
        "errors": issues_json(&report.errors),
        "warnings": issues_json(&report.warnings),
    })
}

const fn exit_for(ok: bool) -> i32 {
    if ok {
        ExitCode::Ok.value()
    } else {
        ExitCode::InvalidInput.value()
    }
}

/// Reads one `y` answer from the terminal.
pub fn ask(prompt: &str) -> std::io::Result<bool> {
    print!("{prompt} [y/N] ");
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    Ok(line.trim().eq_ignore_ascii_case("y"))
}

/// Asks first. Without a terminal there is nobody to ask, so this refuses and says what to do.
pub fn confirm_with(prompt: &str, no_terminal_hint: &str) -> Result<bool, Fail> {
    if !std::io::stdin().is_terminal() {
        return Err(invalid(format!(
            "nobody to ask: run this in a terminal, or {no_terminal_hint}"
        )));
    }
    Ok(ask(prompt)?)
}

pub fn run_kb(cmd: KbCmd, config: &CliConfig, json_mode: bool) -> Result<i32, Fail> {
    match cmd {
        KbCmd::Validate { dir, kb } => {
            let base = existing_kb(kb.as_deref().or(config.kb.as_deref()))?;
            let report = validate_dir(&dir, base.as_ref()).map_err(|e| invalid(e.to_string()))?;
            print_report(&report);
            if json_mode {
                output::set_result(report_json(&report));
            }
            Ok(exit_for(report.is_ok()))
        }
        KbCmd::Import { dir, kb, yes } => {
            let path = kb
                .or_else(|| config.kb.clone())
                .ok_or_else(|| invalid("no knowledge base: pass --kb <file> or set UMMP_KB"))?;
            let base = KnowledgeBase::open(&path)?;
            let plan = match plan_import(&dir, &base) {
                Ok(plan) => plan,
                Err(RuleFileError::Rejected(report)) => {
                    print_report(&report);
                    if json_mode {
                        output::set_result(report_json(&report));
                    }
                    println!("Nothing was imported.");
                    return Ok(ExitCode::InvalidInput.value());
                }
                Err(e) => return Err(invalid(e.to_string())),
            };
            for w in &plan.warnings {
                println!("warning: {w}");
            }
            println!(
                "Import {} mapping(s) and {} compatibility row(s) from {} file(s) into {}",
                plan.mappings.len(),
                plan.compatibilities.len(),
                plan.files,
                path.display()
            );
            if !yes
                && !confirm_with(
                    "Import these rules?",
                    "pass --yes to import without a prompt",
                )?
            {
                println!("Cancelled. Nothing was imported.");
                return Ok(ExitCode::Refused.value());
            }
            plan.apply(&base)?;
            println!("Imported.");
            if json_mode {
                output::set_result(serde_json::json!({
                    "imported": true,
                    "mappings": plan.mappings.len(),
                    "compatibilities": plan.compatibilities.len(),
                }));
            }
            Ok(ExitCode::Ok.value())
        }
    }
}

pub fn run_recipe(cmd: RecipeCmd, config: &CliConfig, json_mode: bool) -> Result<i32, Fail> {
    match cmd {
        RecipeCmd::List { dir } => {
            let dir = dir.unwrap_or_else(recipes_dir);
            let (recipes, broken) = list_recipes(&dir).map_err(|e| recipe_failure(&e))?;
            if recipes.is_empty() && broken.is_empty() {
                println!("No recipes in {}.", dir.display());
            }
            for r in &recipes {
                println!(
                    "{}  to {} {}  {}",
                    r.name,
                    r.to,
                    r.loader.as_deref().unwrap_or(""),
                    r.description
                );
            }
            for b in &broken {
                println!("error: {b}");
            }
            if json_mode {
                output::set_result(serde_json::json!({
                    "dir": dir.to_string_lossy(),
                    "recipes": recipes.iter().map(|r| serde_json::json!({
                        "name": r.name,
                        "description": r.description,
                        "to": r.to,
                        "loader": r.loader,
                        "file": r.file.to_string_lossy(),
                    })).collect::<Vec<_>>(),
                    "errors": issues_json(&broken),
                }));
            }
            Ok(exit_for(broken.is_empty()))
        }
        RecipeCmd::Validate { recipe, kb } => {
            let file = resolve_recipe(&recipe, &recipes_dir()).map_err(|e| recipe_failure(&e))?;
            let base = existing_kb(kb.as_deref().or(config.kb.as_deref()))?;
            let report = match load_recipe(&file) {
                Ok(r) => validate_recipe(&r, base.as_ref())?,
                Err(RecipeError::Invalid(issues)) => ValidationReport {
                    files: 1,
                    errors: issues,
                    ..ValidationReport::default()
                },
                Err(e) => return Err(recipe_failure(&e)),
            };
            print_report(&report);
            if json_mode {
                output::set_result(report_json(&report));
            }
            Ok(exit_for(report.is_ok()))
        }
    }
}

/// Maps a recipe error to the CLI's input-error exit code.
pub fn recipe_failure(error: &RecipeError) -> Fail {
    invalid(error.to_string())
}
