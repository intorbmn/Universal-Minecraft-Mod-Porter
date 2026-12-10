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

/// End to end on a real Fabric 1.21.1 mod made by UMMP: the reply is what a model would send
/// for "a block that gives speed when walked on" (Mojang names for 1.21.1). With
/// `UMMP_AI_MOD_OUT` set, the mod is kept there so CI can build it with Gradle
/// (`.github/workflows/skeleton-build.yml`, job `ai-feature`).
#[test]
fn realistic_fabric_feature_applies_to_a_real_mod() {
    use ummp_core::app::CreateModRequest;
    use ummp_core::create_mod::ModSpec;
    use ummp_core::feature::guide::mod_guide;
    use ummp_core::feature::ModManifest;
    use ummp_core::skeleton::ModLoader;

    let tmp = tempfile::tempdir().unwrap();
    let out = std::env::var_os("UMMP_AI_MOD_OUT")
        .map_or_else(|| tmp.path().join("demo_widget"), std::path::PathBuf::from);
    let data = tempfile::tempdir().unwrap();
    let svc =
        ummp_core::app::AppServices::open(ummp_core::app::Settings::new(data.path().join("data")))
            .unwrap();
    let lookup = |_: ModLoader, _: &str| -> Result<(String, Option<String>), String> {
        Err("offline".into())
    };
    svc.create_mod(
        CreateModRequest {
            spec: ModSpec {
                loader: ModLoader::Fabric,
                minecraft: "1.21.1".into(),
                mod_id: "demo_widget".into(),
                name: "Demo Widget".into(),
                package: "com.example.demowidget".into(),
            },
            output: Some(out.clone()),
            offline: true,
            dry_run: false,
        },
        &lookup,
    )
    .unwrap();
    let manifest = ModManifest::load(&out).unwrap();
    let readonly: BTreeSet<String> = manifest.generated.keys().cloned().collect();
    let guide = mod_guide(manifest.loader, &manifest.minecraft).unwrap();

    let pkg = "src/main/java/com/example/demowidget";
    let block = format!("{pkg}/block/SpeedPadBlock.java");
    let blocks = format!("{pkg}/block/ModBlocks.java");
    let main = format!("{pkg}/DemoWidget.java");
    let assets = "src/main/resources/assets/demo_widget";
    let state = format!("{assets}/blockstates/speed_pad.json");
    let model = format!("{assets}/models/block/speed_pad.json");
    let item_model = format!("{assets}/models/item/speed_pad.json");
    let proposal = json!({"edits": [
        e(&block, "", r#"package com.example.demowidget.block;

import net.minecraft.core.BlockPos;
import net.minecraft.world.effect.MobEffectInstance;
import net.minecraft.world.effect.MobEffects;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;

/** Gives Speed II for three seconds to anything alive that walks on it. */
public class SpeedPadBlock extends Block {
    public SpeedPadBlock(Properties properties) {
        super(properties);
    }

    @Override
    public void stepOn(Level level, BlockPos pos, BlockState state, Entity entity) {
        if (!level.isClientSide && entity instanceof LivingEntity living) {
            living.addEffect(new MobEffectInstance(MobEffects.MOVEMENT_SPEED, 60, 1));
        }
        super.stepOn(level, pos, state, entity);
    }
}
"#),
        e(&blocks, "", r#"package com.example.demowidget.block;

import com.example.demowidget.DemoWidget;
import net.minecraft.core.Registry;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.ResourceLocation;
import net.minecraft.world.item.BlockItem;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockBehaviour;

public final class ModBlocks {
    public static final ResourceLocation SPEED_PAD_ID =
            ResourceLocation.fromNamespaceAndPath(DemoWidget.MOD_ID, "speed_pad");
    public static final Block SPEED_PAD = new SpeedPadBlock(
            BlockBehaviour.Properties.of().strength(1.5f).requiresCorrectToolForDrops());

    private ModBlocks() {}

    public static void register() {
        Registry.register(BuiltInRegistries.BLOCK, SPEED_PAD_ID, SPEED_PAD);
        Registry.register(BuiltInRegistries.ITEM, SPEED_PAD_ID, new BlockItem(SPEED_PAD, new Item.Properties()));
    }
}
"#),
        e(&main, "        DemoWidgetContent.register();\n",
          "        DemoWidgetContent.register();\n        com.example.demowidget.block.ModBlocks.register();\n"),
        e(&state, "", "{\n  \"variants\": {\n    \"\": { \"model\": \"demo_widget:block/speed_pad\" }\n  }\n}\n"),
        e(&model, "", "{\n  \"parent\": \"minecraft:block/cube_all\",\n  \"textures\": { \"all\": \"minecraft:block/gold_block\" }\n}\n"),
        e(&item_model, "", "{\n  \"parent\": \"demo_widget:block/speed_pad\"\n}\n"),
    ], "notes": ["The pad uses the gold block texture; add your own texture later."]});
    let paths = [&block, &blocks, &main, &state, &model, &item_model];
    let review = json!({"verdicts": paths.iter().map(|p| json!({"path": p, "approve": true, "concerns": []})).collect::<Vec<_>>()});

    let provider = Scripted {
        replies: Mutex::new(VecDeque::from([proposal, review])),
        prompts: Mutex::default(),
    };
    let snaps = tempfile::tempdir().unwrap();
    let p = DefaultProjectManager.open(&out).unwrap();
    let engine = MigrationEngine::default();
    let mut store = CheckpointStore::new();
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
            "a block that gives speed when walked on",
            &guide,
            &readonly,
            &mut Yes,
            &mut ApplyTarget {
                project: &p,
                engine: &engine,
                store: &mut store,
                snapshot_root: snaps.path(),
            },
        )
        .unwrap();

    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    assert_eq!(report.applied.len(), 6);
    assert!(fs::read_to_string(out.join(&main))
        .unwrap()
        .contains("ModBlocks.register();"));
    assert!(fs::read_to_string(out.join(&block))
        .unwrap()
        .contains("MobEffects.MOVEMENT_SPEED"));
    // The model was given the guide for this exact loader and version.
    assert!(provider.prompts.lock().unwrap()[0].contains(&guide));
    // UMMP's own files are untouched: a template feature added later still works.
    let lang = out.join("src/main/resources/assets/demo_widget/lang/en_us.json");
    assert!(readonly.iter().any(|r| out.join(r) == lang));
}
