//! `ummp plugins search|install` and `ummp report-issue` (Phase 14.E/14.F, ADR 0024/0025).
//!
//! Two rules hold for everything here: nothing is written to the plugins folder, and nothing
//! is opened or created on GitHub, until the user has seen what it is and answered yes. Without
//! a terminal there is nobody to ask, so these commands refuse instead of assuming a yes.

use crate::args::ReportIssueArgs;
use crate::community::{ask, confirm_with};
use crate::exit::{CliFailure, ExitCode};
use crate::output;
use std::io::{IsTerminal, Read, Write as _};
use std::path::Path;
use std::process::{Command, Stdio};
use ummp_ai_providers::fetch_limited;
use ummp_core::issue_report::{
    build_report, send_report, Action, Opener, Outcome, ReportInput, DEFAULT_REPO,
};
use ummp_core::plugin_index::{
    parse_index, prepare_install, url_allowed, IndexError, PluginIndex, MAX_ARCHIVE_BYTES,
};

type Fail = Box<dyn std::error::Error>;

/// Where `plugins search|install` look unless `--index` or `UMMP_PLUGIN_INDEX` says otherwise.
/// The community repository is created only after the maintainer agrees (Phase 14 decisions).
pub const DEFAULT_INDEX: &str =
    "https://raw.githubusercontent.com/intorbmn/ummp-knowledge/main/plugins.toml";
const MAX_INDEX_BYTES: usize = 1024 * 1024;
const MAX_INPUT_FILE_BYTES: u64 = 2 * 1024 * 1024;

fn invalid(message: impl Into<String>) -> Fail {
    CliFailure::new(ExitCode::InvalidInput, message).into()
}

/// A hash mismatch, a wrong plugin API or an existing install is a safety refusal (exit 2).
fn index_failure(error: &IndexError) -> Fail {
    let code = match error {
        IndexError::HashMismatch { .. } | IndexError::Api { .. } | IndexError::Exists(_) => {
            ExitCode::Refused
        }
        _ => ExitCode::InvalidInput,
    };
    CliFailure::new(code, error.to_string()).into()
}

fn load_index(source: Option<&str>) -> Result<PluginIndex, Fail> {
    let source = source
        .map(str::to_string)
        .or_else(|| {
            std::env::var("UMMP_PLUGIN_INDEX")
                .ok()
                .filter(|v| !v.is_empty())
        })
        .unwrap_or_else(|| DEFAULT_INDEX.to_string());
    let text = if source.starts_with("http://") || source.starts_with("https://") {
        if !url_allowed(&source) {
            return Err(invalid(format!("index URL must be https: {source}")));
        }
        let bytes = fetch_limited(&source, MAX_INDEX_BYTES).map_err(invalid)?;
        String::from_utf8(bytes).map_err(|_| invalid("the plugin index is not UTF-8"))?
    } else {
        std::fs::read_to_string(&source)
            .map_err(|e| invalid(format!("cannot read plugin index {source}: {e}")))?
    };
    parse_index(&text).map_err(|e| index_failure(&e))
}

pub fn plugins_search(
    query: Option<&str>,
    index: Option<&str>,
    json_mode: bool,
) -> Result<i32, Fail> {
    let index = load_index(index)?;
    let found = index.search(query.unwrap_or(""));
    if found.is_empty() {
        println!("No plugins match.");
    }
    for p in &found {
        println!(
            "{} {} (API {})  {}\n    source: {}",
            p.name, p.version, p.ummp_api, p.description, p.repo
        );
    }
    if json_mode {
        output::set_result(serde_json::json!({ "plugins": found }));
    }
    Ok(ExitCode::Ok.value())
}

pub fn plugins_install(
    name: &str,
    index: Option<&str>,
    yes: bool,
    plugins_root: &Path,
    json_mode: bool,
) -> Result<i32, Fail> {
    let index = load_index(index)?;
    let entry = index.find(name).map_err(|e| index_failure(&e))?.clone();
    // Refuse a plugin for another plugin API before downloading anything.
    entry.check_api().map_err(|e| index_failure(&e))?;
    println!("Downloading {} ...", entry.url);
    let bytes = fetch_limited(&entry.url, MAX_ARCHIVE_BYTES).map_err(invalid)?;
    let prepared = prepare_install(&entry, &bytes).map_err(|e| index_failure(&e))?;
    println!(
        "Plugin {} {} ({:?}, API {}): {} file(s), {} byte(s); sha256 matches the index.",
        prepared.name,
        prepared.version,
        prepared.kind,
        entry.ummp_api,
        prepared.file_count(),
        prepared.total_bytes()
    );
    println!("  command: {}", prepared.command.join(" "));
    println!("  source:  {}", entry.repo);
    println!(
        "Plugins are not sandboxed: once installed, UMMP starts this program with your user's \
         permissions whenever it analyzes or ports a project. Read the source first. \
         Installing runs nothing."
    );
    if !yes
        && !confirm_with(
            "Install this plugin?",
            "pass --yes to install without a prompt",
        )?
    {
        println!("Cancelled. Nothing was installed.");
        return Ok(ExitCode::Refused.value());
    }
    let dest = prepared
        .apply(plugins_root)
        .map_err(|e| index_failure(&e))?;
    println!("Installed to {}.", dest.display());
    if json_mode {
        output::set_result(serde_json::json!({
            "installed": true,
            "name": prepared.name,
            "version": prepared.version,
            "directory": dest.to_string_lossy(),
        }));
    }
    Ok(ExitCode::Ok.value())
}

fn read_capped(path: &Path) -> Result<String, Fail> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| invalid(format!("cannot read {}: {e}", path.display())))?
        .take(MAX_INPUT_FILE_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|e| invalid(format!("cannot read {}: {e}", path.display())))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Opens the browser or runs `gh`. Only ever called after the user said yes.
struct SystemOpener;

impl Opener for SystemOpener {
    fn perform(&self, action: &Action) -> std::io::Result<()> {
        match action {
            Action::Browser { url } => {
                let status = if cfg!(target_os = "macos") {
                    Command::new("open").arg(url).status()?
                } else if cfg!(windows) {
                    // `start` would split the URL at `&`; this entry point does not.
                    Command::new("rundll32")
                        .args(["url.dll,FileProtocolHandler", url])
                        .status()?
                } else {
                    Command::new("xdg-open").arg(url).status()?
                };
                if status.success() {
                    Ok(())
                } else {
                    Err(std::io::Error::other(format!(
                        "could not open a browser ({status}); open this link yourself:\n{url}"
                    )))
                }
            }
            Action::Gh { repo, title, body } => {
                let mut child = Command::new("gh")
                    .args(["issue", "create", "--repo", repo, "--title", title])
                    .args(["--body-file", "-"])
                    .stdin(Stdio::piped())
                    .spawn()?;
                if let Some(mut stdin) = child.stdin.take() {
                    stdin.write_all(body.as_bytes())?;
                }
                let status = child.wait()?;
                if status.success() {
                    Ok(())
                } else {
                    Err(std::io::Error::other(format!(
                        "`gh issue create` failed ({status})"
                    )))
                }
            }
        }
    }
}

pub fn report_issue(args: &ReportIssueArgs, json_mode: bool) -> Result<i32, Fail> {
    let report = args.report.as_deref().map(read_capped).transpose()?;
    let log = args.log.as_deref().map(read_capped).transpose()?;
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .ok();
    let os = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    let body = build_report(
        &ReportInput {
            version: env!("CARGO_PKG_VERSION"),
            os: &os,
            command: args.command.as_deref(),
            report: report.as_deref(),
            log: log.as_deref(),
        },
        home.as_deref(),
    );
    let title = ummp_core::issue_report::redact(
        args.title
            .as_deref()
            .unwrap_or("Problem reported from ummp"),
        home.as_deref(),
    );
    let repo = args.repo.as_deref().unwrap_or(DEFAULT_REPO);
    println!("----- the report (this exact text is what would be sent) -----");
    println!("Title: {title}\n");
    println!("{body}");
    println!("----- end of report -----");
    if args.dry_run {
        if json_mode {
            output::set_result(serde_json::json!({ "sent": false, "title": title, "body": body }));
        }
        return Ok(ExitCode::Ok.value());
    }
    if !std::io::stdin().is_terminal() {
        return Err(invalid(
            "nobody to ask: run this in a terminal, or use --dry-run to only print the report",
        ));
    }
    let way = if args.gh {
        format!("Create an issue in {repo} with `gh`")
    } else {
        format!("Open your browser on a pre-filled issue for {repo}")
    };
    let outcome = send_report(
        repo,
        &title,
        &body,
        args.gh,
        |_| ask(&format!("{way}, with exactly the text above?")),
        &SystemOpener,
    )
    .map_err(|e| invalid(e.to_string()))?;
    match outcome {
        Outcome::Declined => {
            println!("Cancelled. Nothing was sent.");
            Ok(ExitCode::Refused.value())
        }
        Outcome::Sent => {
            if args.gh {
                println!("Issue created.");
            } else {
                println!("Opened your browser. Press \"Submit new issue\" there to send it.");
            }
            if json_mode {
                output::set_result(serde_json::json!({ "sent": true, "repo": repo }));
            }
            Ok(ExitCode::Ok.value())
        }
    }
}
