//! MCP stdio adapter. All domain operations are delegated to AppServices.

use rmcp::{
    handler::server::wrapper::Parameters,
    model::{
        CallToolResult, ContentBlock, ListResourceTemplatesResult, ReadResourceRequestParams,
        ReadResourceResponse, ReadResourceResult, ResourceContents, ResourceTemplate,
        ServerCapabilities, ServerConfig,
    },
    service::RequestContext,
    tool, tool_handler, tool_router,
    transport::stdio,
    ErrorData, RoleServer, ServerHandler, ServiceExt,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde::Serialize;
use std::{
    error::Error,
    fmt::Write as _,
    path::{Path, PathBuf},
    sync::Arc,
};
use ummp_core::app::{
    views::{JobView, RiskLevel},
    AppError, AppServices, BuildJobRequest, CreateModRequest, FeatureChange, FeatureRequest,
    PlanRequest, PortRequest,
};
use ummp_core::create_mod::ModSpec;
use ummp_core::skeleton::ModLoader;
use uuid::Uuid;

/// Runs the MCP server over stdin/stdout. Stdout is reserved for protocol frames.
pub fn serve(
    services: Arc<AppServices>,
    allowed_roots: Vec<PathBuf>,
) -> Result<(), Box<dyn Error>> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let server = McpServer::new(services, allowed_roots)
            .serve(stdio())
            .await?;
        server.waiting().await?;
        Ok::<(), Box<dyn Error>>(())
    })?;
    Ok(())
}

#[derive(Clone)]
struct McpServer {
    services: Arc<AppServices>,
    roots: Vec<PathBuf>,
}

impl McpServer {
    fn new(services: Arc<AppServices>, roots: Vec<PathBuf>) -> Self {
        Self {
            services,
            roots: super::canonical_roots(roots),
        }
    }

    fn path(&self, path: &Path) -> Result<PathBuf, AppError> {
        super::resolve_allowed_path(path, &self.roots).map_err(AppError::Refused)
    }

    const fn plan_request(path: PathBuf, to: String, loader: String) -> PlanRequest {
        PlanRequest {
            input: path,
            from: None,
            to,
            loader: Some(loader),
            min_confidence: 0.8,
            source_loader: None,
            kb: None,
            mappings: None,
            snapshots: None,
        }
    }
}

fn result<T: Serialize>(value: Result<T, AppError>) -> Result<CallToolResult, ErrorData> {
    match value {
        Ok(value) => {
            let value = serde_json::to_value(value)
                .map_err(|_| ErrorData::internal_error("could not serialize tool result", None))?;
            Ok(CallToolResult::structured(value))
        }
        Err(error) => Ok(CallToolResult::error(vec![ContentBlock::text(
            error.to_string(),
        )])),
    }
}

fn report_markdown(job: &JobView) -> String {
    let mut report = format!(
        "# UMMP job report\n\n- Job: {}\n- State: {:?}\n- Step: {}\n",
        job.id, job.state, job.step
    );
    if let Some(progress) = &job.progress {
        let _ = writeln!(report, "- Progress: {}/{}", progress.done, progress.total);
    }
    if let Some(error) = &job.error {
        let _ = writeln!(report, "\n## Error\n\n{error}");
    }
    if let Some(value) = &job.result {
        report.push_str("\n## Result\n\n```json\n");
        report.push_str(&serde_json::to_string_pretty(value).unwrap_or_default());
        report.push_str("\n```\n");
    }
    if !job.log.is_empty() {
        report.push_str("\n## Log\n");
        for line in &job.log {
            let _ = writeln!(report, "- {line}");
        }
    }
    report
}

#[derive(Debug, Deserialize, JsonSchema)]
struct PathArgs {
    /// Absolute or relative path inside configured allowed_roots.
    path: PathBuf,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct PlanArgs {
    /// Source project path inside configured allowed_roots.
    path: PathBuf,
    /// Target Minecraft version, for example 1.21.1.
    to: String,
    /// Target loader: fabric, forge, neoforge or quilt.
    loader: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ModGuideArgs {
    /// forge, neoforge or fabric.
    loader: String,
    /// Minecraft version, for example 1.21.1.
    minecraft: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct CreateModArgs {
    /// forge, neoforge or fabric.
    loader: String,
    /// Minecraft version, for example 1.21.1.
    minecraft: String,
    /// 2-64 lowercase letters, digits or '_', starting with a letter.
    mod_id: String,
    /// Display name.
    name: String,
    /// Java package, for example com.example.mymod.
    package: String,
    /// New, empty folder inside allowed_roots.
    output: PathBuf,
    /// Use the bundled version table instead of the official online sources.
    #[serde(default)]
    offline: bool,
    /// The plan_token from the approve=false preview. Required with approve=true; the call is
    /// refused if the plan changed since the preview.
    #[serde(default)]
    plan_token: Option<String>,
    /// Must be true to write. False returns a preview of the files.
    #[serde(default)]
    approve: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct FeaturesArgs {
    /// Mod project made by ummp_create_mod or `ummp new`, inside allowed_roots.
    project: PathBuf,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct FeatureArgs {
    /// Mod project made by ummp_create_mod or `ummp new`, inside allowed_roots.
    project: PathBuf,
    /// add, set or remove.
    action: String,
    /// block, item, recipe, creative_tab or command.
    kind: String,
    /// Feature ID: lowercase letters, digits and '_'.
    id: String,
    /// Properties as a JSON object, for example {"stack_size": 16}. See ummp_mod_templates.
    #[serde(default)]
    props: Option<serde_json::Value>,
    /// Replace generated files that were edited by hand.
    #[serde(default)]
    force: bool,
    /// The plan_token from the approve=false preview. Required with approve=true; the call is
    /// refused if the plan changed since the preview.
    #[serde(default)]
    plan_token: Option<String>,
    /// Must be true to write. False returns the files that would be written or deleted.
    #[serde(default)]
    approve: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct PortArgs {
    /// Source project path inside configured allowed_roots.
    path: PathBuf,
    to: String,
    loader: String,
    /// Optional output directory, also restricted to allowed_roots.
    output: Option<PathBuf>,
    /// Create a ZIP of the ported output.
    #[serde(default)]
    zip: bool,
    /// Must be true to start writing. False returns a read-only plan.
    #[serde(default)]
    approve: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct BuildArgs {
    /// Source project path inside configured allowed_roots.
    path: PathBuf,
    /// "github" (default) or "local". Local builds are allowed only for Low risk.
    #[serde(default = "default_backend")]
    backend: String,
}

fn default_backend() -> String {
    "github".into()
}

#[derive(Debug, Deserialize, JsonSchema)]
struct JobArgs {
    /// UUID returned by a start_port or build operation.
    id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct RollbackArgs {
    /// Project path inside configured allowed_roots.
    project: PathBuf,
    /// Optional checkpoint UUID; omitted means the latest checkpoint.
    checkpoint: Option<String>,
    /// Must be true to restore files.
    #[serde(default)]
    confirm: bool,
}

#[tool_router]
impl McpServer {
    #[tool(
        description = "Analyze a Minecraft mod project or JAR. Read-only; path must be inside allowed_roots."
    )]
    fn ummp_analyze(
        &self,
        Parameters(PathArgs { path }): Parameters<PathArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let path = self.path(&path);
        result(path.and_then(|path| self.services.analyze(&path)))
    }

    #[tool(
        description = "Scan a mod project or JAR for malware-risk indicators. Read-only; path must be inside allowed_roots."
    )]
    fn ummp_scan(
        &self,
        Parameters(PathArgs { path }): Parameters<PathArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let path = self.path(&path);
        result(path.and_then(|path| self.services.scan(&path)))
    }

    #[tool(
        description = "Create a read-only migration plan. Returns a summary and at most 40 diff lines per file; does not write files."
    )]
    fn ummp_plan(
        &self,
        Parameters(PlanArgs { path, to, loader }): Parameters<PlanArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let request = self
            .path(&path)
            .map(|path| Self::plan_request(path, to, loader));
        let plan = request.and_then(|request| self.services.plan(&request));
        let value = plan.map(|plan| {
            serde_json::json!({
                "source_minecraft": plan.source_minecraft,
                "target_minecraft": plan.target_minecraft,
                "source_loader": plan.source_loader,
                "target_loader": plan.target_loader,
                "files_scanned": plan.files_scanned,
                "files": plan.files.iter().map(|file| serde_json::json!({
                    "path": file.path,
                    "kind": file.kind,
                    "replacements": file.replacements,
                    "needs_attention": file.needs_attention,
                    "diff_preview": file.diff.lines().take(40).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
                "moves": plan.moves,
                "deletes": plan.deletes,
                "warnings": plan.warnings,
                "skipped": plan.skipped,
            })
        });
        result(value)
    }

    #[tool(
        description = "Port a mod. With approve=false (default), returns a read-only plan. Set approve=true only after the human explicitly approves; then a job is started."
    )]
    fn ummp_port(
        &self,
        Parameters(PortArgs {
            path,
            to,
            loader,
            output,
            zip,
            approve,
        }): Parameters<PortArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let input = self.path(&path);
        let output = output.map(|path| self.path(&path)).transpose();
        if !approve {
            let plan = input
                .and_then(|input| output.map(|_| Self::plan_request(input, to, loader)))
                .and_then(|request| self.services.plan(&request));
            return result(plan.map(|plan| serde_json::json!({
                "approved": false,
                "writes_started": false,
                "plan": plan,
                "next_step": "Ask the human for approval, then call ummp_port again with approve=true."
            })));
        }
        let request = input.and_then(|input| {
            let output = output?;
            Ok(PortRequest {
                input,
                output,
                to,
                from: None,
                loader: Some(loader),
                zip,
                min_confidence: 0.8,
                kb: None,
                mappings: None,
                recipe: None,
            })
        });
        result(request.and_then(|request| {
            self.services
                .start_port(request)
                .map(|id| serde_json::json!({ "job": id, "approved": true }))
        }))
    }

    #[tool(
        description = "Build and test a mod project. GitHub Actions is the default backend. Local execution is refused unless AppServices rates the project Low risk."
    )]
    fn ummp_build(
        &self,
        Parameters(BuildArgs { path, backend }): Parameters<BuildArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let path = self.path(&path);
        let request = path.and_then(|path| {
            let local = match backend.as_str() {
                "github" => false,
                "local" => {
                    let risk = self.services.check_build_risk(&path, true, false, false)?;
                    if risk.is_some_and(|level| level != RiskLevel::Low) {
                        return Err(AppError::Refused(
                            "local builds require Low risk; use the GitHub backend".into(),
                        ));
                    }
                    true
                }
                _ => return Err(AppError::Input("backend must be github or local".into())),
            };
            Ok(BuildJobRequest {
                path,
                local,
                repo: None,
                stages: vec!["build".into(), "test".into(), "server".into()],
                timeout_secs: 1800,
                java: None,
                workdir: None,
                accept_high_risk: false,
                confirm_medium: false,
            })
        });
        result(request.and_then(|request| {
            self.services
                .start_build(request)
                .map(|id| serde_json::json!({ "job": id }))
        }))
    }

    #[tool(description = "Get the current state, progress, recent logs and result of a UMMP job.")]
    fn ummp_job(
        &self,
        Parameters(JobArgs { id }): Parameters<JobArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let id = Uuid::parse_str(&id)
            .map_err(|_| ErrorData::invalid_params("id must be a valid UUID", None))?;
        result(self.services.job(id))
    }

    #[tool(description = "Request cancellation of a running UMMP job.")]
    fn ummp_cancel(
        &self,
        Parameters(JobArgs { id }): Parameters<JobArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let id = Uuid::parse_str(&id)
            .map_err(|_| ErrorData::invalid_params("id must be a valid UUID", None))?;
        result(self.services.cancel(id).map(|()| {
            serde_json::json!({
                "job": id,
                "cancel_requested": true
            })
        }))
    }

    #[tool(
        description = "Restore a project checkpoint. Requires confirm=true after the human explicitly approves the rollback."
    )]
    fn ummp_rollback(
        &self,
        Parameters(RollbackArgs {
            project,
            checkpoint,
            confirm,
        }): Parameters<RollbackArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        if !confirm {
            return Ok(CallToolResult::error(vec![ContentBlock::text(
                "Rollback refused: obtain explicit human approval and call again with confirm=true.",
            )]));
        }
        let project = self.path(&project);
        let checkpoint = checkpoint
            .map(|id| {
                Uuid::parse_str(&id)
                    .map_err(|_| ErrorData::invalid_params("checkpoint must be a valid UUID", None))
            })
            .transpose()?;
        result(project.and_then(|project| {
            self.services
                .rollback_with_snapshots(&project, checkpoint, None)
                .map(|id| serde_json::json!({ "restored": true, "checkpoint": id }))
        }))
    }
    #[tool(
        description = "List what UMMP can create: loaders and Minecraft versions (with the Java version) for new mods, feature eras, and every feature property (type, bounds, default). Read-only."
    )]
    fn ummp_mod_templates(&self) -> Result<CallToolResult, ErrorData> {
        result(Ok::<_, AppError>(self.services.mod_templates()))
    }

    #[tool(
        description = "Read the knowledge guide for a loader and Minecraft version: workflow, files UMMP owns, registration APIs, pitfalls, and example code generated for that exact version. Read it before writing mod code. Read-only."
    )]
    #[allow(clippy::unused_self)] // rmcp tool methods take &self
    fn ummp_mod_guide(
        &self,
        Parameters(ModGuideArgs { loader, minecraft }): Parameters<ModGuideArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let guide = loader
            .parse::<ModLoader>()
            .map_err(AppError::Input)
            .and_then(|l| {
                ummp_core::feature::guide::mod_guide(l, &minecraft)
                    .map_err(|e| AppError::Input(e.to_string()))
            });
        result(guide.map(|g| serde_json::json!({ "guide": g })))
    }

    #[tool(
        description = "Create a new, buildable Forge/NeoForge/Fabric mod from a UMMP skeleton. With approve=false (default) returns the files it would create and writes nothing. Set approve=true only after the human explicitly approves. output must be a new or empty folder inside allowed_roots."
    )]
    fn ummp_create_mod(
        &self,
        Parameters(args): Parameters<CreateModArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let approve = args.approve;
        let request = self.path(&args.output).and_then(|output| {
            let loader = args.loader.parse::<ModLoader>().map_err(AppError::Input)?;
            Ok(CreateModRequest {
                spec: ModSpec {
                    loader,
                    minecraft: args.minecraft,
                    mod_id: args.mod_id,
                    name: args.name,
                    package: args.package,
                },
                output: Some(output),
                offline: args.offline,
                dry_run: !approve,
            })
        });
        let lookup = |l: ModLoader, mc: &str| {
            ummp_ai_providers::lookup(&l.to_string(), mc).map(|v| (v.loader, v.api))
        };
        let token = args.plan_token;
        let checked = request.and_then(|r| {
            if approve {
                let preview = self.services.create_mod(
                    CreateModRequest {
                        dry_run: true,
                        ..r.clone()
                    },
                    &lookup,
                )?;
                check_plan_token(token.as_deref(), &preview.plan_token, "ummp_create_mod")?;
            }
            Ok(r)
        });
        result(checked.and_then(|r| self.services.create_mod(r, &lookup)).map(|view| {
            if approve {
                serde_json::json!({ "approved": true, "created": view })
            } else {
                serde_json::json!({
                    "approved": false,
                    "preview": view,
                    "next_step": "Show the human what will be created, then call ummp_create_mod again with approve=true and this plan_token."
                })
            }
        }))
    }

    #[tool(
        description = "List the features of a mod made by UMMP (from ummp-mod.toml), with every property including defaults. Read-only."
    )]
    fn ummp_features(
        &self,
        Parameters(FeaturesArgs { project }): Parameters<FeaturesArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        result(
            self.path(&project)
                .and_then(|p| self.services.feature_list(&p)),
        )
    }

    #[tool(
        description = "Add, set or remove a feature (block, item, recipe, creative_tab, command) of a mod made by UMMP; generated files are rebuilt. With approve=false (default) returns the files that would be written or deleted. Set approve=true only after the human approves. Generated files edited by hand are refused unless force=true."
    )]
    fn ummp_feature(
        &self,
        Parameters(args): Parameters<FeatureArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        use ummp_core::feature::{props_from_json, Feature, FeatureKind};
        let approve = args.approve;
        let request = self.path(&args.project).and_then(|project| {
            let kind = args.kind.parse::<FeatureKind>().map_err(AppError::Input)?;
            // In `set`, a null value unsets the property (it falls back to its default).
            let mut unset = Vec::new();
            let props = match &args.props {
                None | Some(serde_json::Value::Null) => std::collections::BTreeMap::default(),
                Some(serde_json::Value::Object(o)) if args.action == "set" => {
                    let mut kept = serde_json::Map::new();
                    for (k, v) in o {
                        if v.is_null() {
                            unset.push(k.clone());
                        } else {
                            kept.insert(k.clone(), v.clone());
                        }
                    }
                    props_from_json(kind, &serde_json::Value::Object(kept))
                        .map_err(|e| AppError::Input(e.to_string()))?
                }
                Some(v) => props_from_json(kind, v).map_err(|e| AppError::Input(e.to_string()))?,
            };
            let change = match args.action.as_str() {
                "add" => FeatureChange::Add(Feature {
                    kind,
                    id: args.id,
                    props,
                }),
                "set" => FeatureChange::Set {
                    kind,
                    id: args.id,
                    props,
                    unset,
                },
                "remove" => FeatureChange::Remove { kind, id: args.id },
                other => {
                    return Err(AppError::Input(format!(
                        "action '{other}' must be add, set or remove"
                    )))
                }
            };
            Ok(FeatureRequest {
                project,
                change,
                force: args.force,
                dry_run: !approve,
            })
        });
        let token = args.plan_token;
        let checked = request.and_then(|r| {
            if approve {
                let preview = self.services.feature_apply(FeatureRequest {
                    dry_run: true,
                    ..r.clone()
                })?;
                check_plan_token(token.as_deref(), &preview.plan_token, "ummp_feature")?;
            }
            Ok(r)
        });
        result(checked.and_then(|r| self.services.feature_apply(r)).map(|view| {
            if approve {
                serde_json::json!({ "approved": true, "result": view })
            } else {
                serde_json::json!({
                    "approved": false,
                    "preview": view,
                    "next_step": "Show the human the files that change, then call ummp_feature again with approve=true and this plan_token."
                })
            }
        }))
    }
}

/// An approved write must carry the token of the preview the human saw, and the plan must
/// not have changed since.
fn check_plan_token(given: Option<&str>, current: &str, tool: &str) -> Result<(), AppError> {
    match given {
        None => Err(AppError::Input(format!(
            "approve=true needs the plan_token from a {tool} call with approve=false; preview first and show it to the human"
        ))),
        Some(t) if t == current => Ok(()),
        Some(_) => Err(AppError::Input(format!(
            "the plan changed since the preview; call {tool} with approve=false again and show the new plan"
        ))),
    }
}

#[tool_handler]
impl ServerHandler for McpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .build(),
        )
        .with_server_info(rmcp::model::Implementation::new(
            "ummp",
            env!("CARGO_PKG_VERSION"),
        ))
        .with_instructions(
            "UMMP local MCP server. Paths are restricted to allowed_roots. Porting, creating mods and changing features require approve=true; rollback requires confirm=true. To make a mod: ummp_mod_templates, ummp_mod_guide, ummp_create_mod, then ummp_feature.",
        )
    }

    async fn list_resource_templates(
        &self,
        _request: Option<rmcp::model::PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourceTemplatesResult, ErrorData> {
        Ok(ListResourceTemplatesResult::with_all_items(vec![
            ResourceTemplate::new("ummp://report/{job}", "job-report")
                .with_description("Markdown report for a UMMP job UUID.")
                .with_mime_type("text/markdown"),
        ]))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        let id = request
            .uri
            .strip_prefix("ummp://report/")
            .and_then(|value| Uuid::parse_str(value).ok())
            .ok_or_else(|| ErrorData::invalid_params("expected ummp://report/{job-uuid}", None))?;
        let job = self
            .services
            .job(id)
            .map_err(|_| ErrorData::resource_not_found("UMMP job report not found", None))?;
        Ok(ReadResourceResult::new(vec![ResourceContents::text(
            report_markdown(&job),
            &request.uri,
        )])
        .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_rejects_paths_outside_canonical_allowed_roots() {
        let allowed = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let services = Arc::new(
            AppServices::open(ummp_core::app::Settings::new(data.path().to_path_buf())).unwrap(),
        );
        let server = McpServer::new(services, vec![allowed.path().to_path_buf()]);

        assert!(server.path(allowed.path()).is_ok());
        assert!(server.path(outside.path()).is_err());
    }

    #[test]
    fn port_without_approval_returns_plan_and_writes_nothing() {
        let fixture =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/demo-fabric-mod");
        let fixtures_root = fixture.parent().unwrap();
        let descriptor = fixture.join("src/main/resources/fabric.mod.json");
        let before = std::fs::read(&descriptor).unwrap();
        let output = fixtures_root.join("ported-preview");
        let data = tempfile::tempdir().unwrap();

        let services = Arc::new(
            AppServices::open(ummp_core::app::Settings::new(data.path().to_path_buf())).unwrap(),
        );
        let server = McpServer::new(services, vec![fixtures_root.to_path_buf()]);
        let response = server
            .ummp_port(Parameters(PortArgs {
                path: fixture,
                to: "1.21.1".into(),
                loader: "fabric".into(),
                output: Some(output.clone()),
                zip: false,
                approve: false,
            }))
            .unwrap();

        let value = serde_json::to_value(response).unwrap();
        assert_ne!(value["isError"], true);
        assert_eq!(std::fs::read(&descriptor).unwrap(), before);
        assert!(!output.exists());
    }

    #[test]
    fn port_preview_rejects_output_outside_canonical_allowed_roots() {
        let fixture =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/demo-fabric-mod");
        let outside = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let output = outside.path().join("ported");
        let services = Arc::new(
            AppServices::open(ummp_core::app::Settings::new(data.path().to_path_buf())).unwrap(),
        );
        let server = McpServer::new(services, vec![fixture.parent().unwrap().to_path_buf()]);
        let response = server
            .ummp_port(Parameters(PortArgs {
                path: fixture,
                to: "1.21.1".into(),
                loader: "fabric".into(),
                output: Some(output.clone()),
                zip: false,
                approve: false,
            }))
            .unwrap();

        let value = serde_json::to_value(response).unwrap();
        assert!(value["isError"].as_bool().unwrap());
        assert!(!output.exists());
    }

    /// The confirm gate itself must be what stops the rollback. The project has a real
    /// checkpoint inside the allowed root, so without the gate the restore would succeed.
    #[test]
    fn rollback_with_real_checkpoint_needs_confirm() {
        use ummp_core::app::snapshots::{default_snapshots, save_store};
        use ummp_core::checkpoint::CheckpointStore;

        let allowed = tempfile::tempdir().unwrap();
        let project = allowed.path().join("demo");
        std::fs::create_dir_all(&project).unwrap();
        let file = project.join("DemoWidget.java");
        std::fs::write(&file, "class DemoWidget {}").unwrap();

        let snaps = default_snapshots(&project);
        let mut store = CheckpointStore::new();
        store
            .snapshot(Uuid::new_v4(), "before-edit", &project, &snaps)
            .unwrap();
        save_store(&snaps, &store).unwrap();
        std::fs::write(&file, "class DemoGadget {}").unwrap();

        let data = tempfile::tempdir().unwrap();
        let services = Arc::new(
            AppServices::open(ummp_core::app::Settings::new(data.path().to_path_buf())).unwrap(),
        );
        let server = McpServer::new(services, vec![allowed.path().to_path_buf()]);
        let call = |confirm| {
            serde_json::to_value(
                server
                    .ummp_rollback(Parameters(RollbackArgs {
                        project: project.clone(),
                        checkpoint: None,
                        confirm,
                    }))
                    .unwrap(),
            )
            .unwrap()
        };

        let refused = call(false);
        assert_eq!(refused["isError"], true);
        assert!(refused.to_string().contains("confirm=true"));
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "class DemoGadget {}",
            "confirm=false must not restore the checkpoint"
        );

        let restored = call(true);
        assert_ne!(restored["isError"], true, "{restored}");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "class DemoWidget {}"
        );
    }

    #[test]
    fn rollback_without_confirmation_is_refused_before_path_access() {
        let data = tempfile::tempdir().unwrap();
        let services = Arc::new(
            AppServices::open(ummp_core::app::Settings::new(data.path().to_path_buf())).unwrap(),
        );
        let server = McpServer::new(services, Vec::new());
        let response = server
            .ummp_rollback(Parameters(RollbackArgs {
                project: PathBuf::from("not-accessed"),
                checkpoint: None,
                confirm: false,
            }))
            .unwrap();
        let value = serde_json::to_value(response).unwrap();
        assert!(value["isError"].as_bool().unwrap());
    }

    #[test]
    fn report_contains_job_identity_and_state() {
        let value = serde_json::json!({
            "id": Uuid::nil(),
            "session": Uuid::nil(),
            "step": "port",
            "state": "Succeeded",
            "progress": null,
            "log": [],
            "result": null,
            "error": null
        });
        let job: JobView = serde_json::from_value(value).unwrap();
        let report = report_markdown(&job);
        assert!(report.contains(&Uuid::nil().to_string()));
        assert!(report.contains("port"));
    }

    #[test]
    fn report_contains_only_job_view_data() {
        let value = serde_json::json!({
            "id": Uuid::nil(),
            "session": Uuid::nil(),
            "step": "scan",
            "state": "Succeeded",
            "progress": null,
            "log": ["scan complete"],
            "result": { "clean": true },
            "error": null
        });
        let job: JobView = serde_json::from_value(value).unwrap();
        let report = report_markdown(&job);
        assert!(!report.contains("credentials.json"));
        assert!(!report.contains("api_key"));
    }
}

/// Fuzz-only entry point for the actual MCP tool argument DTOs.
#[cfg(feature = "fuzzing")]
#[doc(hidden)]
pub fn fuzz_decode_mcp_request(tool: u8, input: &[u8]) {
    if input.len() > 1024 * 1024 {
        return;
    }
    match tool % 6 {
        0 => {
            let _ = serde_json::from_slice::<PathArgs>(input);
        }
        1 => {
            let _ = serde_json::from_slice::<PlanArgs>(input);
        }
        2 => {
            let _ = serde_json::from_slice::<PortArgs>(input);
        }
        3 => {
            let _ = serde_json::from_slice::<BuildArgs>(input);
        }
        4 => {
            let _ = serde_json::from_slice::<JobArgs>(input);
        }
        _ => {
            let _ = serde_json::from_slice::<RollbackArgs>(input);
        }
    }
}
