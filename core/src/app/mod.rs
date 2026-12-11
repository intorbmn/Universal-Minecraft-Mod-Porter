//! Application services: every action the desktop UI (and the CLI) can take, as plain
//! Rust functions. The UI crate only forwards to these (ADR 0004); it holds no logic.

pub mod approval;
pub mod credentials;
pub mod helpers;
pub mod jobs;
pub mod runs;
pub mod snapshots;
pub mod views;

use crate::adapter::{loader, Handling};
use crate::ai::orchestrator::OrchestratorError;
use crate::analyzer::{inspect_jar, AnalyzerEngine};
use crate::checkpoint::CheckpointError;
use crate::feature::{
    dependants, plan_regeneration, with_defaults, Feature, FeatureError, FeatureKind, ModManifest,
};
use crate::filesystem::{FileSystem, LocalFileSystem};
use crate::migration::{
    EditSet, MigrationEngine, MigrationError, MigrationPlan, MigrationPlanner, MigrationRequest,
    RunOptions,
};
use crate::modpack::PackError;
use crate::persistence::{DbError, JobDb};
use crate::port::{default_port_root, port, stage_source, PortError, PortOptions};
use crate::project::{DefaultProjectManager, Project, ProjectManager};
use crate::recipe::{load_recipe, validate_recipe};
use crate::scan::{scan_path, Severity};
use helpers::{check_input, loader_label, open_kb, InputKind};
use serde::{Deserialize, Serialize};
use snapshots::{default_snapshots, load_store, save_store};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;
use views::{
    AnalysisView, FileDiffView, FileKind, FindingView, ModView, MoveView, PlanView, ReportView,
    RiskLevel, RiskView, SkippedView, TargetVersion, TargetsView,
};

/// A key or token held in memory only. Not `Serialize`; prints as `***`.
#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The raw value. Call this only where it is handed to a provider or backend.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("***")
    }
}

impl std::fmt::Display for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("***")
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// The person's input is wrong; the message says what to choose instead.
    #[error("{0}")]
    Input(String),
    /// A safety rule stopped the action.
    #[error("{0}")]
    Refused(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Port(#[from] PortError),
    #[error(transparent)]
    Pack(#[from] PackError),
    #[error(transparent)]
    Migration(#[from] MigrationError),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error(transparent)]
    Checkpoint(#[from] CheckpointError),
    #[error(transparent)]
    Ai(#[from] OrchestratorError),
    #[error("cancelled")]
    Cancelled,
    #[error("not found: {0}")]
    NotFound(String),
}

/// Stored in `settings.json`. Holds no keys or tokens: those are passed per call as [`Secret`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Holds `jobs.db` and `settings.json`. Always the folder given to [`AppServices::open`].
    pub data_dir: PathBuf,
    /// `None` = built-in mappings only (in-memory knowledge base).
    pub kb_path: Option<PathBuf>,
    /// `None` = the default port and pack output roots.
    pub output_root: Option<PathBuf>,
    pub sandbox_repo: Option<String>,
    /// `"anthropic"` or `"openai"`.
    pub ai_provider: Option<String>,
    /// `"vi"` or `"en"`.
    pub language: String,
}

impl Settings {
    #[must_use]
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            kb_path: None,
            output_root: None,
            sandbox_repo: None,
            ai_provider: None,
            language: "en".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanRequest {
    pub input: PathBuf,
    /// `None` = detect from the descriptor.
    pub from: Option<String>,
    pub to: String,
    /// `None` = keep the current loader.
    pub loader: Option<String>,
    pub min_confidence: f64,
    /// Optional source loader override; otherwise detected from the mod descriptor.
    #[serde(default)]
    pub source_loader: Option<String>,
    /// Optional command-level knowledge base and mappings overrides.
    #[serde(default)]
    pub kb: Option<PathBuf>,
    #[serde(default)]
    pub mappings: Option<PathBuf>,
    /// Optional checkpoint directory for in-place migration.
    #[serde(default)]
    pub snapshots: Option<PathBuf>,
}

/// Event names the shell forwards to the window (the payloads are in [`views`]).
pub const EVENT_JOB_STARTED: &str = "job.started";
pub const EVENT_JOB_PROGRESS: &str = "job.progress";
pub const EVENT_JOB_LOG: &str = "job.log";
pub const EVENT_JOB_APPROVAL: &str = "job.approval";
pub const EVENT_JOB_FINISHED: &str = "job.finished";

/// A new mod project from a skeleton (Phase 15.A).
#[derive(Debug, Clone)]
pub struct CreateModRequest {
    pub spec: crate::create_mod::ModSpec,
    /// `None` = [`crate::create_mod::default_mod_root`] plus a generated name.
    pub output: Option<PathBuf>,
    /// Skip the online lookup and use the bundled version table.
    pub offline: bool,
    /// Validate and list the files only: no lookup, nothing written.
    pub dry_run: bool,
}

/// What `create_mod` wrote.
#[derive(Debug, Clone, Serialize)]
pub struct CreateModView {
    pub output: String,
    pub files: Vec<String>,
    /// `None` in a preview when the version is looked up only at create time.
    pub loader_version: Option<String>,
    pub api_version: Option<String>,
    /// `online`, or `fallback <table date>`.
    pub version_source: String,
    /// Why the online lookup was not used, when it was skipped or failed.
    pub online_note: Option<String>,
    pub java: u32,
    /// Hash of the planned writes; see `feature::plan_token`.
    pub plan_token: String,
}

/// Online loader version lookup, injected by the caller (`providers` depends on `core`).
pub type LoaderLookup<'a> =
    &'a dyn Fn(crate::skeleton::ModLoader, &str) -> Result<(String, Option<String>), String>;

/// A port job: the source goes in, a ported copy comes out; the source is never written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortRequest {
    pub input: PathBuf,
    /// `None` = `settings.output_root` (or the default port root) plus a generated name.
    pub output: Option<PathBuf>,
    pub to: String,
    /// `None` = detect from the descriptor.
    pub from: Option<String>,
    /// `None` = keep the current loader.
    pub loader: Option<String>,
    pub zip: bool,
    pub min_confidence: f64,
    /// Optional command-level overrides for the configured knowledge base.
    #[serde(default)]
    pub kb: Option<PathBuf>,
    #[serde(default)]
    pub mappings: Option<PathBuf>,
    /// A port recipe file (Phase 14.D). Its rules are added to the knowledge base for this
    /// run only; the base file is never written. The caller resolves `to`/`from`/`loader`.
    #[serde(default)]
    pub recipe: Option<PathBuf>,
}

pub use runs::{BuildJobRequest, PackRequest};

const SETTINGS_FILE: &str = "settings.json";
const JOBS_FILE: &str = "jobs.db";

pub struct AppServices {
    settings: Mutex<Settings>,
    shared: Arc<jobs::Shared>,
    /// Online loader version lookup for ports; `None` = offline.
    lookup: Mutex<Option<crate::port::VersionLookup>>,
}

impl AppServices {
    /// Opens the services on `settings.data_dir`, creating it, and applies any saved
    /// `settings.json` over the defaults.
    ///
    /// # Errors
    /// Returns an error when the data folder cannot be created or `settings.json` is invalid.
    pub fn open(settings: Settings) -> Result<Self, AppError> {
        std::fs::create_dir_all(&settings.data_dir)?;
        let mut current = read_settings(&settings.data_dir)?.unwrap_or_else(|| settings.clone());
        current.data_dir = settings.data_dir;
        let shared = Arc::new(jobs::Shared::new(JobDb::open(
            &current.data_dir.join(JOBS_FILE),
        )?));
        shared.fail_stale_jobs()?;
        Ok(Self {
            settings: Mutex::new(current),
            shared,
            lookup: Mutex::new(None),
        })
    }

    /// Turns on the online loader version lookup for later ports (`None` turns it off).
    pub fn set_loader_lookup(&self, lookup: Option<crate::port::VersionLookup>) {
        *self.lookup.lock().expect("lookup lock") = lookup;
    }

    #[must_use]
    pub fn settings(&self) -> Settings {
        self.settings.lock().expect("settings lock").clone()
    }

    /// Validates and saves the settings (`data_dir` never changes).
    ///
    /// # Errors
    /// Returns [`AppError::Input`] for an unknown language, or an I/O error.
    pub fn save_settings(&self, mut s: Settings) -> Result<(), AppError> {
        if !matches!(s.language.as_str(), "vi" | "en") {
            return Err(AppError::Input(format!(
                "unknown language {:?} (vi, en)",
                s.language
            )));
        }
        let mut guard = self.settings.lock().expect("settings lock");
        s.data_dir.clone_from(&guard.data_dir);
        write_settings(&s)?;
        *guard = s;
        drop(guard);
        Ok(())
    }

    /// What UMMP finds in a mod source folder or `.zip`. Writes nothing.
    ///
    /// # Errors
    /// Returns [`AppError::Input`] when the path is wrong or holds no mod.
    pub fn analyze(&self, input: &Path) -> Result<AnalysisView, AppError> {
        let kind = check_input(input, true)?;
        if kind == InputKind::Jar {
            let m = inspect_jar(input, &LocalFileSystem).map_err(input_err)?;
            return Ok(AnalysisView {
                kind: "jar".into(),
                mods: vec![ModView {
                    id: m.metadata.mod_id,
                    name: m.metadata.name,
                    version: m.metadata.version,
                    loader: loader_label(&m.detected_loader)
                        .map_or_else(|| format!("{:?}", m.detected_loader), str::to_owned),
                    minecraft: m.metadata.minecraft.to_string(),
                    java: m.detected_java.map(|j| j.major),
                }],
                build_system: None,
                languages: Vec::new(),
                technologies: Vec::new(),
            });
        }
        let staging = tempfile::tempdir()?;
        let root = stage_source(input, staging.path())?;
        let project = DefaultProjectManager.open(&root).map_err(input_err)?;
        let fs: Arc<dyn FileSystem> = Arc::new(LocalFileSystem);
        let report = AnalyzerEngine::default()
            .analyze(&project.root, &fs)
            .map_err(input_err)?;
        if report.mods.is_empty() {
            // Multi-loader repositories (common/ + fabric/ + forge/) keep one mod per subfolder.
            let mut subs: Vec<String> = std::fs::read_dir(&project.root)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                .filter(|e| {
                    crate::analyzer::IAnalyzer::analyze(
                        &crate::analyzer::SourceScanner,
                        &e.path(),
                        &fs,
                    )
                    .is_ok_and(|r| !r.mods.is_empty())
                })
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            subs.sort();
            if !subs.is_empty() {
                return Err(AppError::Input(format!(
                    "{} is a multi-loader project: the mods are in {}. Choose one of those folders; code shared from other folders (such as common) is not included.",
                    input.display(),
                    subs.join(", ")
                )));
            }
            return Err(AppError::Input(format!(
                "no mod found in {}. Choose the mod's source folder (it contains the descriptor, e.g. fabric.mod.json).",
                input.display()
            )));
        }
        Ok(AnalysisView {
            kind: if kind == InputKind::Zip {
                "zip"
            } else {
                "folder"
            }
            .into(),
            mods: report
                .mods
                .iter()
                .map(|m| ModView {
                    id: m.metadata.mod_id.clone(),
                    name: m.metadata.name.clone(),
                    version: m.metadata.version.clone(),
                    loader: loader_label(&m.metadata.loader)
                        .map_or_else(|| format!("{:?}", m.metadata.loader), str::to_owned),
                    minecraft: m.metadata.minecraft.to_string(),
                    java: m.detected_java.as_ref().map(|j| j.major),
                })
                .collect(),
            build_system: report.build_system.map(|b| format!("{:?}", b.kind)),
            languages: report.languages,
            technologies: report.technologies,
        })
    }

    /// Malware-risk indicators in a folder, `.zip` or `.jar`. Never runs anything.
    ///
    /// # Errors
    /// Returns [`AppError::Input`] when the path is wrong or unreadable.
    pub fn scan(&self, input: &Path) -> Result<RiskView, AppError> {
        check_input(input, true)?;
        let report = scan_path(input).map_err(input_err)?;
        Ok(RiskView {
            level: report.risk().map(risk_level),
            findings: report
                .findings
                .iter()
                .map(|f| FindingView {
                    rule: f.rule.clone(),
                    severity: risk_level(f.severity),
                    file: f.file.clone(),
                    evidence: f.evidence.clone(),
                })
                .collect(),
        })
    }

    /// Every loader the converter knows, and the Minecraft versions UMMP ships build
    /// templates for (ports to other versions stay possible through `plan`).
    #[must_use]
    pub fn targets(&self) -> TargetsView {
        let mut versions: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut order: Vec<String> = Vec::new();
        for (l, mc) in loader::templates() {
            if !versions.contains_key(mc) {
                order.push(mc.to_owned());
            }
            let entry = versions.entry(mc.to_owned()).or_default();
            if !entry.iter().any(|x| x == l) {
                entry.push(l.to_owned());
            }
        }
        TargetsView {
            loaders: ["forge", "fabric", "neoforge", "quilt"]
                .map(str::to_owned)
                .to_vec(),
            versions: order
                .into_iter()
                .map(|mc| TargetVersion {
                    loaders: versions.remove(&mc).unwrap_or_default(),
                    minecraft: mc,
                })
                .collect(),
        }
    }

    /// The edits a migration would make, as diffs. Never writes.
    ///
    /// # Errors
    /// Returns [`AppError::Input`] for bad input or an undetectable version or loader, and
    /// [`AppError::Migration`] when the planner refuses (for example a downgrade).
    pub fn plan(&self, req: &PlanRequest) -> Result<PlanView, AppError> {
        check_input(&req.input, false)?;
        let staging = tempfile::tempdir()?;
        let root = stage_source(&req.input, staging.path())?;
        let project = DefaultProjectManager.open(&root).map_err(input_err)?;
        let Resolved {
            plan,
            from,
            source_loader,
            target_loader,
        } = resolve_plan(
            plan_kb_path(&self.settings(), req),
            req.mappings.clone(),
            &project,
            req,
        )?;
        let set = MigrationEngine::default().compute_edits(&plan, &project)?;
        let attention: Vec<String> = set
            .technologies
            .iter()
            .filter(|t| t.handling != Handling::Auto)
            .map(|t| t.file.replace('\\', "/"))
            .collect();
        Ok(PlanView {
            source_minecraft: from,
            target_minecraft: req.to.clone(),
            source_loader,
            target_loader,
            files: set
                .edits
                .iter()
                .map(|e| {
                    let path = slash(&e.path);
                    FileDiffView {
                        kind: if e.original.is_empty() {
                            FileKind::Created
                        } else {
                            FileKind::Modified
                        },
                        diff: e.unified_diff(),
                        replacements: e.replacements.len(),
                        needs_attention: attention.iter().any(|a| *a == path),
                        path,
                    }
                })
                .collect(),
            moves: set
                .moves
                .iter()
                .map(|m| MoveView {
                    from: slash(&m.from),
                    to: slash(&m.to),
                })
                .collect(),
            deletes: set.deletes.iter().map(|p| slash(p)).collect(),
            technologies: set.technologies,
            skipped: plan
                .skipped
                .iter()
                .map(|s| SkippedView {
                    description: format!("{} -> {}", s.mapping.from_api, s.mapping.to_api),
                    reason: s.reason.clone(),
                })
                .collect(),
            warnings: set.warnings,
            files_scanned: set.files_scanned,
        })
    }
}

fn read_settings(data_dir: &Path) -> Result<Option<Settings>, AppError> {
    let file = data_dir.join(SETTINGS_FILE);
    if !file.exists() {
        return Ok(None);
    }
    serde_json::from_slice(&std::fs::read(&file)?)
        .map(Some)
        .map_err(|e| AppError::Input(format!("{} is not valid: {e}", file.display())))
}

fn write_settings(s: &Settings) -> Result<(), AppError> {
    let json = serde_json::to_vec_pretty(s)
        .map_err(|e| AppError::Input(format!("cannot write settings: {e}")))?;
    let tmp = s.data_dir.join("settings.json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, s.data_dir.join(SETTINGS_FILE))?;
    Ok(())
}

/// Wraps an engine error that has no variant of its own as a message for the person.
/// A migration plan plus the versions and loaders it was resolved from.
struct Resolved {
    plan: MigrationPlan,
    from: String,
    source_loader: Option<String>,
    target_loader: String,
}

/// Detects what the request leaves open (source version, loaders) and plans the migration.
fn resolve_plan(
    kb_path: Option<PathBuf>,
    mappings: Option<PathBuf>,
    project: &Project,
    req: &PlanRequest,
) -> Result<Resolved, AppError> {
    let fs: Arc<dyn FileSystem> = Arc::new(LocalFileSystem);
    let report = AnalyzerEngine::default()
        .analyze(&project.root, &fs)
        .map_err(input_err)?;
    let first = report.mods.first();
    let source_loader = req
        .source_loader
        .as_deref()
        .map(str::to_ascii_lowercase)
        .or_else(|| first.and_then(|m| loader_label(&m.metadata.loader).map(str::to_owned)));
    let from = match (&req.from, first) {
        (Some(f), _) => f.clone(),
        (None, Some(m)) => m.metadata.minecraft.to_string(),
        (None, None) => {
            return Err(AppError::Input(
                "cannot detect the Minecraft version: choose the source version".into(),
            ))
        }
    };
    let target_loader = match (&req.loader, &source_loader) {
        (Some(l), _) => l.to_ascii_lowercase(),
        (None, Some(l)) => l.clone(),
        (None, None) => {
            return Err(AppError::Input(
                "cannot detect the loader: choose a target loader".into(),
            ))
        }
    };
    let kb = open_kb(kb_path, mappings)?;
    let request = MigrationRequest {
        source_minecraft: from.clone(),
        target_minecraft: req.to.clone(),
        target_loader: target_loader.clone(),
        min_confidence: req.min_confidence,
        source_loader: source_loader.clone(),
    };
    let plan = MigrationPlanner::plan(&kb, &request)?;
    Ok(Resolved {
        plan,
        from,
        source_loader,
        target_loader,
    })
}

/// Selects request-level KB overrides before the saved application setting.
fn plan_kb_path(settings: &Settings, req: &PlanRequest) -> Option<PathBuf> {
    req.kb.clone().or_else(|| {
        if req.mappings.is_none() {
            settings.kb_path.clone()
        } else {
            None
        }
    })
}

/// Canonical form of `p`, or of its nearest existing ancestor with the rest appended.
fn resolve_loose(p: &Path) -> PathBuf {
    let mut rest = Vec::new();
    let mut cur = p;
    loop {
        if let Ok(c) = cur.canonicalize() {
            return rest.iter().rev().fold(c, |acc, n| acc.join(n));
        }
        match (cur.parent(), cur.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_owned());
                cur = parent;
            }
            _ => return p.to_path_buf(),
        }
    }
}

/// `{stem}-{to}-{loader}-{timestamp}`, safe as a single folder name.
fn default_output_name(input: &Path, to: &str, loader: &str) -> String {
    let stem = input
        .file_stem()
        .map_or_else(|| "mod".to_owned(), |s| s.to_string_lossy().into_owned());
    let clean = |s: &str| {
        s.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' {
                    c
                } else {
                    '-'
                }
            })
            .collect::<String>()
    };
    format!(
        "{}-{}-{}-{}",
        clean(&stem),
        clean(to),
        clean(loader),
        chrono::Utc::now().format("%Y%m%d-%H%M%S")
    )
}

fn input_err(e: impl std::fmt::Display) -> AppError {
    AppError::Input(e.to_string())
}

/// Applies `set` through `MigrationEngine` after a checkpoint (ADR 0005/0006), then drops the
/// snapshot folder: on failure the engine has already restored it, and generated mod files are
/// rebuilt from `ummp-mod.toml`, so a later rollback point is not needed.
fn apply_now(root: &Path, set: &EditSet) -> Result<(), AppError> {
    let project = Project::new(root.to_path_buf());
    let snap_dir = default_snapshots(root);
    let mut store = load_store(&snap_dir)?;
    let applied = MigrationEngine::default().apply_edit_set(
        set,
        &project,
        &mut store,
        &RunOptions {
            dry_run: false,
            snapshot_root: &snap_dir,
            session_id: Uuid::new_v4(),
        },
    );
    drop(store);
    if snap_dir.exists() {
        std::fs::remove_dir_all(&snap_dir)?;
    }
    applied?;
    Ok(())
}

pub(crate) fn feature_err(e: FeatureError) -> AppError {
    match e {
        FeatureError::Io(io) => AppError::Io(io),
        other => AppError::Input(other.to_string()),
    }
}

fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

const fn risk_level(s: Severity) -> RiskLevel {
    match s {
        Severity::Low => RiskLevel::Low,
        Severity::Medium => RiskLevel::Medium,
        Severity::High => RiskLevel::High,
    }
}

impl AppServices {
    /// Starts a port job and returns its id at once. Cheap checks run before the job starts,
    /// so a bad input or output is an error here and not a failed job.
    ///
    /// # Errors
    /// Returns [`AppError::Input`] when the input is missing, the output folder is not empty
    /// or lies inside the source folder.
    /// Creates a new mod project from a skeleton (Phase 15.A). Versions come from `lookup`
    /// unless `req.offline`; when that fails, the bundled table is used and the view says so.
    /// The files are written by the migration engine after a checkpoint.
    pub fn create_mod(
        &self,
        req: CreateModRequest,
        lookup: LoaderLookup<'_>,
    ) -> Result<CreateModView, AppError> {
        use crate::create_mod::{fallback_versions, plan_mod, ResolvedVersions, VersionSource};
        let spec = req.spec;
        let era = spec.validate().map_err(input_err)?;
        let output = req.output.unwrap_or_else(|| {
            crate::create_mod::default_mod_root().join(format!(
                "{}-{}-{}-{}",
                spec.mod_id,
                spec.minecraft,
                spec.loader,
                chrono::Utc::now().format("%Y%m%d-%H%M%S")
            ))
        });
        if output.is_file() || (output.exists() && std::fs::read_dir(&output)?.next().is_some()) {
            return Err(input_err(crate::create_mod::CreateError::OutputNotEmpty(
                output,
            )));
        }

        if req.dry_run {
            // No network and no writes: bundled versions, or a placeholder decided at create time.
            let known = fallback_versions(spec.loader, &spec.minecraft);
            // Any valid token works for listing files; the real version is looked up on create.
            let versions = known.clone().unwrap_or_else(|| ResolvedVersions {
                loader: "0".into(),
                api: Some("0".into()),
                source: VersionSource::Online,
            });
            let set = plan_mod(&spec, &versions).map_err(input_err)?;
            let mut files: Vec<String> = set
                .edits
                .iter()
                .map(|e| slash(&e.path))
                .chain(set.creates.iter().map(|c| slash(&c.path)))
                .collect();
            files.sort();
            let plan_token = create_token(&output, &spec, &files);
            return Ok(CreateModView {
                output: slash(&output),
                files,
                loader_version: known.as_ref().map(|v| v.loader.clone()),
                api_version: known.and_then(|v| v.api),
                version_source: "preview".into(),
                online_note: None,
                java: era.java,
                plan_token,
            });
        }
        let online = if req.offline {
            Err("offline requested".to_string())
        } else {
            lookup(spec.loader, &spec.minecraft)
        };
        let online = online.and_then(|(loader, api)| {
            let usable = crate::create_mod::usable_version;
            if usable(&loader) && api.as_deref().is_none_or(usable) {
                Ok((loader, api))
            } else {
                Err(format!(
                    "the source returned an unusable version {loader:?} / {api:?}"
                ))
            }
        });
        let (versions, online_note) = match online {
            Ok((loader, api)) => (
                ResolvedVersions {
                    loader,
                    api,
                    source: VersionSource::Online,
                },
                None,
            ),
            Err(why) => {
                let fallback =
                    fallback_versions(spec.loader, &spec.minecraft).ok_or_else(|| {
                        AppError::Input(format!(
                            "no {} version for Minecraft {}: online lookup failed ({why}) and the \
                         bundled table has no entry",
                            spec.loader, spec.minecraft
                        ))
                    })?;
                (fallback, Some(why))
            }
        };
        let set = plan_mod(&spec, &versions).map_err(input_err)?;

        std::fs::create_dir_all(&output)?;
        apply_now(&output, &set)?;

        let mut files: Vec<String> = set
            .edits
            .iter()
            .map(|e| slash(&e.path))
            .chain(set.creates.iter().map(|c| slash(&c.path)))
            .collect();
        files.sort();
        let plan_token = create_token(&output, &spec, &files);
        Ok(CreateModView {
            output: slash(&output),
            files,
            loader_version: Some(versions.loader),
            api_version: versions.api,
            version_source: match versions.source {
                VersionSource::Online => "online".into(),
                VersionSource::Fallback { table_date } => format!("fallback {table_date}"),
            },
            online_note,
            java: era.java,
            plan_token,
        })
    }

    pub fn start_port(&self, req: PortRequest) -> Result<Uuid, AppError> {
        check_input(&req.input, false)?;
        let settings = self.settings();
        let output = req.output.clone().unwrap_or_else(|| {
            let root = settings
                .output_root
                .clone()
                .unwrap_or_else(default_port_root);
            let loader = req.loader.as_deref().unwrap_or("same");
            root.join(default_output_name(&req.input, &req.to, loader))
        });
        if output.exists() && std::fs::read_dir(&output)?.next().is_some() {
            return Err(AppError::Input(format!(
                "output folder {} is not empty",
                output.display()
            )));
        }
        if req.input.is_dir() && resolve_loose(&output).starts_with(resolve_loose(&req.input)) {
            return Err(AppError::Input(format!(
                "output folder {} is inside the source folder",
                output.display()
            )));
        }
        let kb_path = req.kb.clone().or_else(|| {
            if req.mappings.is_none() {
                settings.kb_path
            } else {
                None
            }
        });
        let lookup = self.lookup.lock().expect("lookup lock").clone();
        let mappings = req.mappings.clone();
        // A recipe is untrusted: it must parse and pass its own cases before the job starts.
        let recipe = match &req.recipe {
            Some(path) => {
                let recipe =
                    load_recipe(path).map_err(|e| AppError::Input(format!("recipe: {e}")))?;
                let report = validate_recipe(&recipe, None)?;
                if let Some(first) = report.errors.first() {
                    return Err(AppError::Input(format!(
                        "recipe `{}` is invalid ({} problem(s)); first: {first}",
                        recipe.name,
                        report.errors.len()
                    )));
                }
                Some(recipe)
            }
            None => None,
        };
        self.start_job("port", move |ctx| {
            ctx.step("validate", 1, 3)?;
            let kb = open_kb(kb_path, mappings)?;
            let kb = match &recipe {
                Some(recipe) => recipe.overlay(&kb)?,
                None => kb,
            };
            ctx.step("porting", 2, 3)?;
            let result = port(
                &PortOptions {
                    input: req.input,
                    output: Some(output),
                    to: req.to,
                    loader: req.loader,
                    from: req.from,
                    zip: req.zip,
                    min_confidence: req.min_confidence,
                    lookup,
                },
                &kb,
            )?;
            ctx.log(&format!("wrote {}", result.output.display()));
            ctx.progress("done", 3, 3);
            Ok(serde_json::json!({
                "output": slash(&result.output),
                "zip": result.zip.as_deref().map(slash),
                "report": ReportView::from(&result.report),
            }))
        })
    }
}

impl AppServices {
    /// Starts an in-place migration of a project folder as a job. The folder is only touched
    /// after the person reviewed the plan (`reviewed`) and a checkpoint was taken; cancelling
    /// at any step restores the checkpoint.
    ///
    /// # Errors
    /// Returns [`AppError::Refused`] when the plan was not reviewed and [`AppError::Input`]
    /// when the input is missing or not a folder. Nothing is written in either case.
    pub fn start_migrate_in_place(
        &self,
        req: PlanRequest,
        reviewed: bool,
    ) -> Result<Uuid, AppError> {
        if !reviewed {
            return Err(AppError::Refused(
                "review the plan before changing the folder in place".into(),
            ));
        }
        if check_input(&req.input, false)? != InputKind::Folder {
            return Err(AppError::Input(
                "in-place migration needs a mod folder, not a .zip file".into(),
            ));
        }
        let settings = self.settings();
        let kb_path = plan_kb_path(&settings, &req);
        let mappings = req.mappings.clone();
        let snapshots = req.snapshots.clone();
        self.start_job("migrate", move |ctx| {
            ctx.step("validate", 1, 5)?;
            let project = DefaultProjectManager.open(&req.input).map_err(input_err)?;
            ctx.step("planning", 2, 5)?;
            let resolved = resolve_plan(kb_path, mappings, &project, &req)?;
            ctx.step("applying", 3, 5)?;
            let snap_dir = snapshots.unwrap_or_else(|| default_snapshots(&project.root));
            let mut store = load_store(&snap_dir)?;
            let report = MigrationEngine::default().run(
                &resolved.plan,
                &project,
                &mut store,
                &RunOptions {
                    dry_run: false,
                    snapshot_root: &snap_dir,
                    session_id: ctx.id(),
                },
            )?;
            save_store(&snap_dir, &store)?;
            if let Err(cancelled) = ctx.step("verify", 4, 5) {
                if let Some(id) = report.checkpoint_id {
                    store.restore(id, &project.root)?;
                    ctx.log("cancelled: the folder was restored from the checkpoint");
                }
                return Err(cancelled);
            }
            ctx.progress("done", 5, 5);
            Ok(serde_json::json!({
                "checkpoint": report.checkpoint_id,
                "report": ReportView::from(&report),
            }))
        })
    }

    /// Restores `project` from a checkpoint (the latest when `checkpoint` is `None`).
    ///
    /// # Errors
    /// Returns [`AppError::Input`] when the project cannot be opened or has no checkpoint,
    /// and [`AppError::Checkpoint`] when the restore itself fails.
    pub fn rollback(&self, project: &Path, checkpoint: Option<Uuid>) -> Result<(), AppError> {
        self.rollback_with_snapshots(project, checkpoint, None)
            .map(|_| ())
    }

    /// Restores a checkpoint from the supplied snapshot directory, or the project default.
    ///
    /// # Errors
    /// Returns [`AppError::Input`] when the project or checkpoint is missing, and
    /// [`AppError::Checkpoint`] when the restore itself fails.
    pub fn rollback_with_snapshots(
        &self,
        project: &Path,
        checkpoint: Option<Uuid>,
        snapshots: Option<&Path>,
    ) -> Result<Uuid, AppError> {
        let project = DefaultProjectManager.open(project).map_err(input_err)?;
        let snap_dir =
            snapshots.map_or_else(|| default_snapshots(&project.root), Path::to_path_buf);
        let store = load_store(&snap_dir)?;
        let id = match checkpoint {
            Some(id) => id,
            None => {
                store
                    .latest()
                    .ok_or_else(|| AppError::Input("no checkpoints found for this project".into()))?
                    .id
            }
        };
        store.restore(id, &project.root)?;
        Ok(id)
    }
}

/// One change to a mod's feature list (Phase 15.B).
#[derive(Debug, Clone)]
pub enum FeatureChange {
    Add(Feature),
    /// Merge properties into an existing feature. The ID cannot change: remove and add instead.
    Set {
        kind: FeatureKind,
        id: String,
        props: BTreeMap<String, toml::Value>,
        /// Properties to drop so they fall back to their default.
        unset: Vec<String>,
    },
    Remove {
        kind: FeatureKind,
        id: String,
    },
}

impl FeatureChange {
    /// Builds a change from adapter input (MCP, desktop UI): `action` is `add`, `set` or
    /// `remove`; `props` is a JSON object. In `set`, a `null` value unsets that property.
    ///
    /// # Errors
    /// [`AppError::Input`] for an unknown action or kind, or a property of the wrong type.
    pub fn from_json(
        action: &str,
        kind: &str,
        id: String,
        props: Option<&serde_json::Value>,
    ) -> Result<Self, AppError> {
        use crate::feature::props_from_json;
        let kind = kind.parse::<FeatureKind>().map_err(AppError::Input)?;
        let mut unset = Vec::new();
        let props = match props {
            None | Some(serde_json::Value::Null) => BTreeMap::default(),
            Some(serde_json::Value::Object(o)) if action == "set" => {
                let mut kept = serde_json::Map::new();
                for (k, v) in o {
                    if v.is_null() {
                        unset.push(k.clone());
                    } else {
                        kept.insert(k.clone(), v.clone());
                    }
                }
                props_from_json(kind, &serde_json::Value::Object(kept)).map_err(feature_err)?
            }
            Some(v) => props_from_json(kind, v).map_err(feature_err)?,
        };
        Ok(match action {
            "add" => Self::Add(Feature { kind, id, props }),
            "set" => Self::Set {
                kind,
                id,
                props,
                unset,
            },
            "remove" => Self::Remove { kind, id },
            other => {
                return Err(AppError::Input(format!(
                    "action '{other}' must be add, set or remove"
                )))
            }
        })
    }
}

#[derive(Debug, Clone)]
pub struct FeatureRequest {
    pub project: PathBuf,
    pub change: FeatureChange,
    /// Overwrite or delete generated files that were edited by hand.
    pub force: bool,
    /// Plan and report the writes without applying them.
    pub dry_run: bool,
}

/// The feature list of a mod, with defaults filled in, and what the last change wrote.
#[derive(Debug, Clone, Serialize)]
pub struct FeatureView {
    pub project: String,
    pub loader: String,
    pub minecraft: String,
    pub features: Vec<Feature>,
    pub written: Vec<String>,
    pub deleted: Vec<String>,
    /// Hash of the planned writes (empty for a plain list); see `feature::plan_token`.
    pub plan_token: String,
}

/// Binds a create preview to the approved call: output, spec and file list (the loader
/// version is looked up only when creating, so it is not part of the token).
fn create_token(output: &Path, spec: &crate::create_mod::ModSpec, files: &[String]) -> String {
    let mut text = format!(
        "{}\n{}\n{}\n{}\n{}\n{}\n",
        slash(output),
        spec.loader,
        spec.minecraft,
        spec.mod_id,
        spec.name,
        spec.package
    );
    for f in files {
        text.push_str(f);
        text.push('\n');
    }
    crate::feature::sha256_hex(text.as_bytes())
}

fn feature_view(root: &Path, m: &ModManifest, set: Option<&EditSet>) -> FeatureView {
    let mut written: Vec<String> = set
        .into_iter()
        .flat_map(|s| {
            s.edits
                .iter()
                .map(|e| slash(&e.path))
                .chain(s.creates.iter().map(|c| slash(&c.path)))
        })
        .collect();
    written.sort();
    let mut deleted: Vec<String> = set
        .into_iter()
        .flat_map(|s| s.deletes.iter().map(|p| slash(p)))
        .collect();
    deleted.sort();
    FeatureView {
        project: slash(root),
        loader: m.loader.to_string(),
        minecraft: m.minecraft.clone(),
        features: m.features.iter().map(|f| with_defaults(m, f)).collect(),
        written,
        deleted,
        plan_token: set.map_or_else(String::new, |s| crate::feature::plan_token(s, &slash(root))),
    }
}

impl AppServices {
    /// Lists the features of a mod made by `ummp new`; the manifest must be valid.
    pub fn feature_list(&self, project: &Path) -> Result<FeatureView, AppError> {
        let m = ModManifest::load(project).map_err(feature_err)?;
        crate::feature::validate(&m).map_err(feature_err)?;
        Ok(feature_view(project, &m, None))
    }

    /// Adds, changes or removes one feature and regenerates the mod's generated files.
    /// Nothing is written when the manifest or the change is invalid, a dependant exists,
    /// or a generated file was edited by hand (unless `force`).
    pub fn feature_apply(&self, req: FeatureRequest) -> Result<FeatureView, AppError> {
        let root = req.project.as_path();
        let old = ModManifest::load(root).map_err(feature_err)?;
        crate::feature::validate(&old).map_err(feature_err)?;
        let mut new = old.clone();
        match req.change {
            FeatureChange::Add(f) => {
                if new.find(f.kind, &f.id).is_some() {
                    return Err(AppError::Input(format!(
                        "{} already exists; use set to change it",
                        f.label()
                    )));
                }
                new.features.push(f);
            }
            FeatureChange::Set {
                kind,
                id,
                props,
                unset,
            } => {
                let f = new
                    .features
                    .iter_mut()
                    .find(|f| f.kind == kind && f.id == id)
                    .ok_or_else(|| AppError::Input(format!("{kind} {id} does not exist")))?;
                f.props.extend(props);
                for k in unset {
                    f.props.remove(&k);
                }
            }
            FeatureChange::Remove { kind, id } => {
                if new.find(kind, &id).is_none() {
                    return Err(AppError::Input(format!("{kind} {id} does not exist")));
                }
                let by = dependants(&new, kind, &id);
                if !by.is_empty() {
                    return Err(feature_err(FeatureError::Dependants {
                        feature: format!("{kind} {id}"),
                        by,
                    }));
                }
                new.features.retain(|f| !(f.kind == kind && f.id == id));
            }
        }
        let preview = new.clone();
        let set = plan_regeneration(root, &old, new, req.force).map_err(feature_err)?;
        if req.dry_run {
            return Ok(feature_view(root, &preview, Some(&set)));
        }
        apply_now(root, &set)?;
        let m = ModManifest::load(root).map_err(feature_err)?;
        Ok(feature_view(root, &m, Some(&set)))
    }
}

/// One skeleton era, as listed for tools and UIs.
#[derive(Debug, Clone, Serialize)]
pub struct SkeletonEraView {
    pub id: String,
    pub loader: String,
    pub from: String,
    pub java: u32,
}

/// One feature era, as listed for tools and UIs.
#[derive(Debug, Clone, Serialize)]
pub struct FeatureEraView {
    pub id: String,
    pub loader: String,
    pub from: String,
}

/// What `ummp new` and `ummp feature` support: eras and every feature's properties.
#[derive(Debug, Clone, Serialize)]
pub struct ModTemplatesView {
    pub skeletons: Vec<SkeletonEraView>,
    pub feature_eras: Vec<FeatureEraView>,
    pub features: serde_json::Value,
}

impl AppServices {
    /// Supported loaders, versions and feature properties (read-only).
    #[must_use]
    pub fn mod_templates(&self) -> ModTemplatesView {
        ModTemplatesView {
            skeletons: crate::skeleton::eras()
                .iter()
                .map(|e| SkeletonEraView {
                    id: e.id.clone(),
                    loader: e.loader.to_string(),
                    from: e.min_mc.clone(),
                    java: e.java,
                })
                .collect(),
            feature_eras: crate::feature::render::feature_eras()
                .iter()
                .map(|e| FeatureEraView {
                    id: e.id.clone(),
                    loader: e.loader.to_string(),
                    from: e.min_mc.clone(),
                })
                .collect(),
            features: crate::feature::property_specs(),
        }
    }
}

// ---- JDK manager (Phase 15.C) ----

const JDKS_FILE: &str = "jdks.json";

/// UMMP's own JDK list: folders the user added and detected folders they hid.
#[derive(Debug, Default, Serialize, Deserialize)]
struct JdkStore {
    #[serde(default)]
    added: Vec<PathBuf>,
    #[serde(default)]
    ignored: Vec<PathBuf>,
}

/// One Java major: which Minecraft versions need it, whether a JDK for it is known, and what
/// to install when it is not.
#[derive(Debug, Clone, Serialize)]
pub struct JdkNeed {
    pub major: u32,
    pub minecraft: &'static str,
    pub installed: bool,
    pub hint: Option<crate::jdk::JdkHint>,
}

#[derive(Debug, Clone, Serialize)]
pub struct JdkListView {
    pub jdks: Vec<crate::jdk::Jdk>,
    pub needed: Vec<JdkNeed>,
}

fn canonical(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

impl AppServices {
    fn jdk_store(&self) -> Result<JdkStore, AppError> {
        let path = self.settings().data_dir.join(JDKS_FILE);
        match std::fs::read(&path) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| {
                AppError::Input(format!("{JDKS_FILE} is not valid ({e}); fix or delete it"))
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(JdkStore::default()),
            Err(e) => Err(e.into()),
        }
    }

    fn save_jdk_store(&self, store: &JdkStore) -> Result<(), AppError> {
        let dir = self.settings().data_dir;
        let tmp = dir.join(format!("{JDKS_FILE}.tmp"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(store).map_err(input_err)?)?;
        std::fs::rename(&tmp, dir.join(JDKS_FILE))?;
        Ok(())
    }

    /// Detected (minus hidden) and added JDKs, and every Java major with an install hint.
    pub fn jdk_list_in(&self, env: &crate::jdk::DetectEnv) -> Result<JdkListView, AppError> {
        let store = self.jdk_store()?;
        let ignored: Vec<PathBuf> = store.ignored.iter().map(|p| canonical(p)).collect();
        let mut jdks: Vec<crate::jdk::Jdk> = crate::jdk::detect(env)
            .into_iter()
            .filter(|j| !ignored.contains(&canonical(&j.path)))
            .collect();
        for p in &store.added {
            // shortcut: an added folder that no longer is a JDK is skipped silently; show it as broken if users ask.
            if let Ok(j) = crate::jdk::inspect(p) {
                if !jdks
                    .iter()
                    .any(|x| canonical(&x.path) == canonical(&j.path))
                {
                    jdks.push(j);
                }
            }
        }
        let needed = crate::jdk::majors()
            .into_iter()
            .map(|m| {
                let installed = jdks.iter().any(|j| j.major == m.major);
                JdkNeed {
                    major: m.major,
                    minecraft: m.minecraft,
                    installed,
                    hint: (!installed).then(|| crate::jdk::hint(m.major)),
                }
            })
            .collect();
        Ok(JdkListView { jdks, needed })
    }

    /// [`Self::jdk_list_in`] for this computer.
    pub fn jdk_list(&self) -> Result<JdkListView, AppError> {
        self.jdk_list_in(&crate::jdk::DetectEnv::system())
    }

    /// Adds a JDK folder to UMMP's list (and shows it again if it was hidden).
    pub fn jdk_add(&self, path: &Path) -> Result<crate::jdk::Jdk, AppError> {
        let jdk = crate::jdk::inspect(path).map_err(input_err)?;
        let key = canonical(path);
        let mut store = self.jdk_store()?;
        store.ignored.retain(|p| canonical(p) != key);
        if !store.added.iter().any(|p| canonical(p) == key) {
            store.added.push(key);
        }
        self.save_jdk_store(&store)?;
        Ok(jdk)
    }

    /// Removes a JDK from UMMP's list only: an added folder is dropped, a detected one is
    /// hidden. Files are never touched.
    pub fn jdk_remove(&self, path: &Path) -> Result<(), AppError> {
        let key = canonical(path);
        let mut store = self.jdk_store()?;
        let before = store.added.len();
        store.added.retain(|p| canonical(p) != key);
        if store.added.len() == before && !store.ignored.iter().any(|p| canonical(p) == key) {
            store.ignored.push(key);
        }
        self.save_jdk_store(&store)
    }

    /// The JDK with exactly the Java major Minecraft `mc` needs, or an error that says what to
    /// install and where to get it.
    pub fn jdk_for_in(
        &self,
        env: &crate::jdk::DetectEnv,
        mc: &str,
    ) -> Result<crate::jdk::Jdk, AppError> {
        let major = crate::build_script::required_java(mc)
            .ok_or_else(|| AppError::Input(format!("'{mc}' is not a Minecraft version")))?;
        self.jdk_for_major_in(env, major, &format!("Minecraft {mc} needs Java {major}"))
    }

    fn jdk_for_major_in(
        &self,
        env: &crate::jdk::DetectEnv,
        major: u32,
        why: &str,
    ) -> Result<crate::jdk::Jdk, AppError> {
        let list = self.jdk_list_in(env)?;
        list.jdks.into_iter().find(|j| j.major == major).ok_or_else(|| {
            let h = crate::jdk::hint(major);
            AppError::Input(format!(
                "{why}, and no JDK {major} was found. Install {} from {} (UMMP does not download it), then UMMP finds it; or add its folder in Settings > Java or with `ummp jdk add`.",
                h.name, h.url
            ))
        })
    }

    /// The JDK a build of `project` needs: an explicit Java version, else the Minecraft version
    /// in `ummp-mod.toml`, else what the analyzer detected. `None` when nothing says which.
    pub fn build_jdk_in(
        &self,
        env: &crate::jdk::DetectEnv,
        project: &Path,
        java: Option<u32>,
    ) -> Result<Option<crate::jdk::Jdk>, AppError> {
        let from_manifest = crate::feature::ModManifest::load(project)
            .ok()
            .and_then(|m| {
                // The era's JDK runs the build (Loom needs 17 even for a Java 8 mod).
                crate::skeleton::era_for(m.loader, &m.minecraft)
                    .map(|e| e.java)
                    .or_else(|| crate::build_script::required_java(&m.minecraft))
                    .map(|j| (j, m.minecraft))
            });
        let (major, why) = match (java, from_manifest) {
            (Some(j), _) => (j, format!("This build needs Java {j}")),
            (None, Some((j, mc))) => (j, format!("Minecraft {mc} needs Java {j}")),
            (None, None) => match helpers::mod_identity(project).1 {
                Some(j) => (j, format!("This mod needs Java {j}")),
                None => return Ok(None),
            },
        };
        self.jdk_for_major_in(env, major, &why).map(Some)
    }

    /// [`Self::jdk_for_in`] for this computer.
    pub fn jdk_for(&self, mc: &str) -> Result<crate::jdk::Jdk, AppError> {
        self.jdk_for_in(&crate::jdk::DetectEnv::system(), mc)
    }
}

// ---- Mod editor (Phase 15.E) ----

/// One file of a mod project, for the editor's file tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModFileEntry {
    pub path: String,
    /// UMMP rebuilds it from the feature list; edit features instead.
    pub generated: bool,
}

/// A text file opened in the editor, with the hash it had when opened.
#[derive(Debug, Clone, Serialize)]
pub struct ModFileText {
    pub path: String,
    pub text: String,
    pub sha256: String,
    pub generated: bool,
}

/// Top-level folders that hold build output or tool caches, not the mod's source.
const EDITOR_SKIP: [&str; 7] = [".gradle", "build", "run", ".idea", ".git", "out", "bin"];
const EDITOR_MAX_FILES: usize = 5000;
const EDITOR_MAX_BYTES: u64 = 1024 * 1024;

impl AppServices {
    fn editor_manifest(root: &Path) -> Result<ModManifest, AppError> {
        ModManifest::load(root).map_err(feature_err)
    }

    /// The checked absolute path and its normalised project key (`./a`, `a\\b` → `a/b`).
    fn editor_path(root: &Path, rel: &str) -> Result<(PathBuf, String), AppError> {
        let path = crate::filesystem::resolve_within(root, Path::new(rel))
            .map_err(|e| AppError::Input(format!("{rel}: {e}")))?;
        let key = slash(path.strip_prefix(root).unwrap_or(&path));
        Ok((path, key))
    }

    /// The source files of a mod made by UMMP, sorted, without build output.
    pub fn mod_files(&self, root: &Path) -> Result<Vec<ModFileEntry>, AppError> {
        let manifest = Self::editor_manifest(root)?;
        let mut out = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir)?.flatten() {
                let path = entry.path();
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                if kind.is_symlink() {
                    continue;
                }
                let rel = slash(path.strip_prefix(root).unwrap_or(&path));
                if kind.is_dir() {
                    if !(dir == root && EDITOR_SKIP.contains(&rel.as_str())) {
                        stack.push(path);
                    }
                } else if kind.is_file() {
                    out.push(ModFileEntry {
                        generated: manifest.generated.contains_key(&rel),
                        path: rel,
                    });
                    if out.len() > EDITOR_MAX_FILES {
                        return Err(AppError::Input(format!(
                            "the project has more than {EDITOR_MAX_FILES} source files; open a smaller folder"
                        )));
                    }
                }
            }
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    /// Opens a text file of the project for editing.
    pub fn read_mod_file(&self, root: &Path, rel: &str) -> Result<ModFileText, AppError> {
        let manifest = Self::editor_manifest(root)?;
        let (path, key) = Self::editor_path(root, rel)?;
        if std::fs::metadata(&path)?.len() > EDITOR_MAX_BYTES {
            return Err(AppError::Input(format!(
                "{rel} is larger than 1 MiB; open it in another editor"
            )));
        }
        let bytes = std::fs::read(&path)?;
        let sha256 = crate::feature::sha256_hex(&bytes);
        let text = String::from_utf8(bytes)
            .map_err(|_| AppError::Input(format!("{rel} is not a text file")))?;
        Ok(ModFileText {
            generated: manifest.generated.contains_key(&key),
            path: key,
            text,
            sha256,
        })
    }

    /// Saves an edited (or new) file through `MigrationEngine` after a checkpoint. Refused when
    /// UMMP generates the file, or when it changed since it was opened (`opened_sha256`; the
    /// hash of empty content for a new file).
    pub fn save_mod_file(
        &self,
        root: &Path,
        rel: &str,
        text: &str,
        opened_sha256: &str,
    ) -> Result<(), AppError> {
        let manifest = Self::editor_manifest(root)?;
        let (path, key) = Self::editor_path(root, rel)?;
        if manifest.generated.contains_key(&key) {
            return Err(AppError::Input(format!(
                "UMMP generates {key} from the feature list; change it with a feature instead"
            )));
        }
        let current = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e.into()),
        };
        if crate::feature::sha256_hex(&current) != opened_sha256 {
            return Err(AppError::Input(format!(
                "{key} changed on disk since it was opened; reopen it before saving"
            )));
        }
        let set = EditSet {
            edits: vec![crate::migration::FileEdit {
                path: PathBuf::from(&key),
                original: String::from_utf8_lossy(&current).into_owned(),
                updated: text.to_string(),
                replacements: Vec::new(),
            }],
            ..EditSet::default()
        };
        apply_now(root, &set)
    }
}
