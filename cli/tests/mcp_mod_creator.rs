//! Phase 15.H: create and extend a mod through the MCP server, as Claude Code or Codex would.

use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdout, Command, Stdio},
};

fn start_server(root: &Path, data: &Path) -> (Child, BufReader<ChildStdout>) {
    std::fs::create_dir_all(data).unwrap();
    let config = data.join("ummp.toml");
    let allowed_root = serde_json::to_string(&root.display().to_string()).unwrap();
    std::fs::write(&config, format!("allowed_roots = [{allowed_root}]\n")).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ummp"))
        .arg("--config")
        .arg(config)
        .arg("mcp")
        .env("UMMP_DATA_DIR", data)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = BufReader::new(child.stdout.take().unwrap());
    (child, stdout)
}

fn send(child: &mut Child, message: &serde_json::Value) {
    let input = child.stdin.as_mut().unwrap();
    serde_json::to_writer(&mut *input, message).unwrap();
    input.write_all(b"\n").unwrap();
    input.flush().unwrap();
}

fn response(
    child: &mut Child,
    stdout: &mut BufReader<ChildStdout>,
    id: u64,
    method: &str,
    params: &serde_json::Value,
) -> serde_json::Value {
    send(
        child,
        &serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }),
    );
    loop {
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        assert!(
            !line.is_empty(),
            "MCP server closed stdout before response {id}"
        );
        let value: serde_json::Value = serde_json::from_str(&line)
            .unwrap_or_else(|error| panic!("stdout contained non-JSON MCP data: {error}: {line}"));
        if value.get("id") == Some(&serde_json::json!(id)) {
            return value;
        }
    }
}

fn call_tool(
    child: &mut Child,
    stdout: &mut BufReader<ChildStdout>,
    id: u64,
    name: &str,
    arguments: &serde_json::Value,
) -> serde_json::Value {
    response(
        child,
        stdout,
        id,
        "tools/call",
        &serde_json::json!({ "name": name, "arguments": arguments }),
    )
}

fn ok(v: &serde_json::Value) -> &serde_json::Value {
    assert_ne!(v["result"]["isError"], true, "tool failed: {v}");
    &v["result"]["structuredContent"]
}

fn is_error(v: &serde_json::Value) -> bool {
    v["result"]["isError"] == true || v.get("error").is_some()
}

#[test]
fn mcp_creates_and_extends_a_mod() {
    let root = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let (mut child, mut stdout) = start_server(root.path(), data.path());
    let init = response(
        &mut child,
        &mut stdout,
        1,
        "initialize",
        &serde_json::json!({
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": { "name": "ummp-mod-creator-test", "version": "0.1.0" }
        }),
    );
    assert!(init.get("result").is_some());
    send(
        &mut child,
        &serde_json::json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
    );

    let tools = response(
        &mut child,
        &mut stdout,
        2,
        "tools/list",
        &serde_json::json!({}),
    );
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    for t in [
        "ummp_mod_templates",
        "ummp_mod_guide",
        "ummp_create_mod",
        "ummp_features",
        "ummp_feature",
    ] {
        assert!(names.contains(&t), "missing tool {t}: {names:?}");
    }

    let templates = call_tool(
        &mut child,
        &mut stdout,
        3,
        "ummp_mod_templates",
        &serde_json::json!({}),
    );
    assert!(ok(&templates)["skeletons"].as_array().unwrap().len() >= 9);
    assert!(ok(&templates)["features"]["item"]["rarity"].is_object());

    let guide = call_tool(
        &mut child,
        &mut stdout,
        4,
        "ummp_mod_guide",
        &serde_json::json!({"loader": "fabric", "minecraft": "1.21.1"}),
    );
    let text = ok(&guide)["guide"].as_str().unwrap();
    assert!(
        text.contains("ummp_feature") && text.contains("Java 21"),
        "{text}"
    );
    let bad_guide = call_tool(
        &mut child,
        &mut stdout,
        5,
        "ummp_mod_guide",
        &serde_json::json!({"loader": "neoforge", "minecraft": "1.20.2"}),
    );
    assert!(is_error(&bad_guide));

    let out = root.path().join("demo_widget");
    let create = |approve: bool, output: &Path| {
        serde_json::json!({
            "loader": "fabric", "minecraft": "1.21.1", "mod_id": "demo_widget", "name": "Demo Widget",
            "package": "com.example.demowidget", "output": output, "offline": true, "approve": approve
        })
    };
    let preview = call_tool(
        &mut child,
        &mut stdout,
        6,
        "ummp_create_mod",
        &create(false, &out),
    );
    assert_eq!(ok(&preview)["approved"], false);
    assert!(ok(&preview)["preview"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f == "ummp-mod.toml"));
    assert!(!out.exists(), "preview wrote files");
    let escape = call_tool(
        &mut child,
        &mut stdout,
        7,
        "ummp_create_mod",
        &create(true, &outside.path().join("x")),
    );
    assert!(is_error(&escape), "{escape}");
    assert!(!outside.path().join("x").exists());
    let dotdot = call_tool(
        &mut child,
        &mut stdout,
        8,
        "ummp_create_mod",
        &create(true, &root.path().join("../escaped")),
    );
    assert!(is_error(&dotdot), "{dotdot}");
    let created = call_tool(
        &mut child,
        &mut stdout,
        9,
        "ummp_create_mod",
        &create(true, &out),
    );
    assert_eq!(ok(&created)["approved"], true);
    assert!(out.join("ummp-mod.toml").is_file());

    let feature = |approve: bool| {
        serde_json::json!({
            "project": out, "action": "add", "kind": "item", "id": "demo_gem",
            "props": {"rarity": "epic", "stack_size": 16}, "approve": approve
        })
    };
    let texture = out.join("src/main/resources/assets/demo_widget/textures/item/demo_gem.png");
    let fp = call_tool(&mut child, &mut stdout, 10, "ummp_feature", &feature(false));
    assert_eq!(ok(&fp)["approved"], false);
    assert!(ok(&fp)["preview"]["written"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p.as_str().unwrap().ends_with("demo_gem.png")));
    assert!(!texture.exists(), "preview wrote files");
    let fa = call_tool(&mut child, &mut stdout, 11, "ummp_feature", &feature(true));
    assert_eq!(ok(&fa)["approved"], true);
    assert!(texture.is_file());
    let bad = call_tool(
        &mut child,
        &mut stdout,
        12,
        "ummp_feature",
        &serde_json::json!({
            "project": out, "action": "add", "kind": "item", "id": "demo_x",
            "props": {"stack_size": 500}, "approve": true
        }),
    );
    assert!(is_error(&bad), "{bad}");

    let list = call_tool(
        &mut child,
        &mut stdout,
        13,
        "ummp_features",
        &serde_json::json!({"project": out}),
    );
    assert_eq!(ok(&list)["features"][0]["id"], "demo_gem");
    let outside_list = call_tool(
        &mut child,
        &mut stdout,
        14,
        "ummp_features",
        &serde_json::json!({"project": outside.path()}),
    );
    assert!(is_error(&outside_list));

    child.kill().ok();
}
