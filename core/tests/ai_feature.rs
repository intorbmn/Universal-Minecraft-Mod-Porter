//! Phase 15.F: a feature written by AI. A scripted provider stands in for the model; the
//! checks are what reaches disk, what is refused, and that nothing is written without approval.

use std::collections::{BTreeSet, VecDeque};
use std::fs;
use std::path::Path;
use std::sync::Mutex;

use serde_json::json;
use ummp_core::ai::orchestrator::{AiSessionReport, ApplyTarget, Orchestrator};
use ummp_core::ai::{
    AiConfig, AiError, AiProvider, AiRequest, AiResponse, ApprovalGate, AuditLog, DenyAll, Usage,
};
use ummp_core::checkpoint::CheckpointStore;
use ummp_core::migration::MigrationEngine;
use ummp_core::project::{DefaultProjectManager, ProjectManager};

struct Scripted {
    replies: Mutex<VecDeque<serde_json::Value>>,
    prompts: Mutex<Vec<String>>,
}

impl AiProvider for Scripted {
    fn name(&self) -> &'static str {
        "scripted"
    }
    fn complete(&self, req: &AiRequest) -> Result<AiResponse, AiError> {
        self.prompts.lock().unwrap().push(req.user.clone());
        let v = self
            .replies
            .lock()
            .unwrap()
            .pop_front()
            .expect("extra model call");
        Ok(AiResponse {
            text: v.to_string(),
            usage: Usage {
                input_tokens: 10,
                output_tokens: 10,
            },
            model: req.model.clone(),
        })
    }
}

struct Yes;
impl ApprovalGate for Yes {
    fn approve(&mut self, _: &Path, _: &str, _: bool, _: &[String]) -> bool {
        true
    }
}

const MAIN: &str = "src/main/java/com/example/demowidget/DemoWidget.java";
const NEW: &str = "src/main/java/com/example/demowidget/block/SpeedPad.java";
const GEN: &str = "src/main/resources/assets/demo_widget/lang/en_us.json";

fn project() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let w = |p: &str, t: &str| {
        let f = d.path().join(p);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, t).unwrap();
    };
    w("ummp-mod.toml", "[mod]\nmod_id = \"demo_widget\"\n");
    w("build.gradle", "plugins {}\n");
    w(
        MAIN,
        "public class DemoWidget {\n    void init() {\n    }\n}\n",
    );
    w(GEN, "{\"generated\": true}\n");
    d
}

fn run(
    work: &Path,
    replies: Vec<serde_json::Value>,
    gate: &mut dyn ApprovalGate,
) -> (AiSessionReport, Vec<String>) {
    let provider = Scripted {
        replies: Mutex::new(replies.into()),
        prompts: Mutex::default(),
    };
    let snaps = tempfile::tempdir().unwrap();
    let p = DefaultProjectManager.open(work).unwrap();
    let engine = MigrationEngine::default();
    let mut store = CheckpointStore::new();
    let readonly: BTreeSet<String> = [GEN.to_string()].into();
    let mut orch = Orchestrator::new(
        &provider,
        AiConfig {
            retry_backoff_ms: 0,
            ..AiConfig::default()
        },
        AuditLog::new(None),
    );
    let report = orch
        .write_feature(
            "a pad that gives speed when walked on",
            "GUIDE: register blocks in init()",
            &readonly,
            gate,
            &mut ApplyTarget {
                project: &p,
                engine: &engine,
                store: &mut store,
                snapshot_root: snaps.path(),
            },
        )
        .unwrap();
    let prompts = provider.prompts.lock().unwrap().clone();
    (report, prompts)
}

fn e(path: &str, search: &str, replace: &str) -> serde_json::Value {
    json!({"path": path, "search": search, "replace": replace, "rationale": "r"})
}

fn proposal() -> serde_json::Value {
    json!({"edits": [
        e(NEW, "", "public class SpeedPad {}\n"),
        e(MAIN, "    void init() {\n", "    void init() {\n        SpeedPad.register();\n"),
        e("../outside.java", "", "x"),
        e(GEN, "{\"generated\": true}", "{\"pwned\": 1}"),
        e(GEN, "", "{}"),
        e("build.gradle", "plugins {}", "plugins { id 'x' }"),
        e("scripts/run.sh", "", "echo hi"),
        e("src/main/java/com/example/demowidget/Evil.class", "", "x"),
    ], "notes": []})
}

fn review() -> serde_json::Value {
    json!({"verdicts": [
        {"path": NEW, "approve": true, "concerns": []},
        {"path": MAIN, "approve": true, "concerns": []},
    ]})
}

#[test]
fn approved_feature_creates_new_files_and_edits_hand_written_code_only() {
    let work = project();
    let (report, prompts) = run(work.path(), vec![proposal(), review()], &mut Yes);

    assert_eq!(
        fs::read_to_string(work.path().join(NEW)).unwrap(),
        "public class SpeedPad {}\n"
    );
    assert!(fs::read_to_string(work.path().join(MAIN))
        .unwrap()
        .contains("SpeedPad.register();"));
    assert_eq!(
        fs::read_to_string(work.path().join(GEN)).unwrap(),
        "{\"generated\": true}\n",
        "generated files stay as UMMP wrote them"
    );
    assert_eq!(
        fs::read_to_string(work.path().join("build.gradle")).unwrap(),
        "plugins {}\n"
    );
    assert!(!work.path().join("scripts").exists());
    assert!(!work
        .path()
        .join("src/main/java/com/example/demowidget/Evil.class")
        .exists());
    assert!(report.checkpoint_id.is_some(), "applied after a checkpoint");
    assert_eq!(report.applied.len(), 2);
    assert_eq!(report.rejected.len(), 6, "{:?}", report.rejected);

    // The model sees the request, the guide and the hand-written code; generated files by name only.
    let first = &prompts[0];
    assert!(first.contains("speed when walked on"));
    assert!(first.contains("GUIDE: register blocks"));
    assert!(first.contains("void init()"));
    assert!(first.contains(GEN));
    assert!(
        !first.contains("\"generated\": true"),
        "generated content is not sent"
    );
}

#[test]
fn nothing_is_written_without_approval() {
    let work = project();
    let (report, _) = run(work.path(), vec![proposal(), review()], &mut DenyAll);
    assert!(!work.path().join(NEW).exists());
    assert!(!fs::read_to_string(work.path().join(MAIN))
        .unwrap()
        .contains("SpeedPad"));
    assert!(report.applied.is_empty());
    assert!(report.checkpoint_id.is_none());
    assert_eq!(
        report.proposed.len(),
        2,
        "both files were offered for approval"
    );
}
