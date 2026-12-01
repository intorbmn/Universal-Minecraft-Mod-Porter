//! `ummp plugins search|install` and `ummp report-issue` (Phase 14.E/14.F, ADR 0024/0025),
//! run against the real binary and a fake HTTP server on this machine.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use ummp_core::plugin_index::sha256_hex;

const MANIFEST: &str = "name = \"demo-renamer\"\nversion = \"0.1.0\"\nkind = \"adapter\"\ncommand = [\"./run.sh\"]\nummp_api = 1\n";

fn plugin_zip() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(&mut out));
        let opts = zip::write::SimpleFileOptions::default().unix_permissions(0o755);
        w.start_file("ummp-plugin.toml", opts).unwrap();
        w.write_all(MANIFEST.as_bytes()).unwrap();
        w.start_file("run.sh", opts).unwrap();
        w.write_all(b"#!/bin/sh\n").unwrap();
        w.finish().unwrap();
    }
    out
}

struct Server {
    base: String,
    hits: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn hits_for(&self, path: &str) -> usize {
        self.hits
            .lock()
            .unwrap()
            .iter()
            .filter(|p| *p == path)
            .count()
    }
}

/// Serves `routes` (path -> body) on 127.0.0.1 until the test process ends.
fn serve(routes: Vec<(&'static str, Vec<u8>)>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let hits = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&hits);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request_line = String::new();
            reader.read_line(&mut request_line).unwrap();
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 0 && line != "\r\n" {
                line.clear();
            }
            let path = request_line.split(' ').nth(1).unwrap_or("/").to_string();
            seen.lock().unwrap().push(path.clone());
            let body = routes.iter().find(|(p, _)| *p == path).map(|(_, b)| b);
            let (status, body) =
                body.map_or(("404 Not Found", Vec::new()), |b| ("200 OK", b.clone()));
            let head = format!(
                "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    Server { base, hits }
}

fn index_for(base: &str, sha256: &str, api: u32) -> String {
    format!(
        "schema = 1\n[[plugin]]\nname = \"demo-renamer\"\nversion = \"0.1.0\"\n\
         repo = \"https://example.invalid/demo-renamer\"\nurl = \"{base}/demo.zip\"\n\
         sha256 = \"{sha256}\"\nummp_api = {api}\ndescription = \"Renames DemoWidget to DemoGadget\"\n"
    )
}

fn ummp(data: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ummp"))
        .env("UMMP_DATA_DIR", data)
        .env_remove("UMMP_PLUGIN_INDEX")
        .stdin(Stdio::null())
        .args(args)
        .output()
        .unwrap()
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

/// Index served over HTTP plus the plugin zip, with the right hash unless `sha256` is given.
fn setup(sha256: Option<String>, api: u32) -> (Server, String) {
    let zip = plugin_zip();
    let hash = sha256.unwrap_or_else(|| sha256_hex(&zip));
    // The index needs the asset server's own address, so serve in two steps.
    let server = serve(vec![("/demo.zip", zip)]);
    let index = index_for(&server.base, &hash, api);
    let index_server = serve(vec![("/plugins.toml", index.into_bytes())]);
    let url = format!("{}/plugins.toml", index_server.base);
    (server, url)
}

#[test]
fn search_finds_a_plugin_by_description() {
    let data = tempfile::tempdir().unwrap();
    let (_server, index) = setup(None, 1);
    let out = ummp(
        data.path(),
        &["plugins", "search", "gadget", "--index", &index],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(text(&out).contains("demo-renamer 0.1.0"), "{}", text(&out));
    let none = ummp(
        data.path(),
        &["plugins", "search", "nothing-like-it", "--index", &index],
    );
    assert!(text(&none).contains("No plugins match"));
}

// ★ Installing asks first. With nobody to ask, nothing is written.
#[test]
fn install_requires_confirmation() {
    let data = tempfile::tempdir().unwrap();
    let (server, index) = setup(None, 1);
    let out = ummp(
        data.path(),
        &["plugins", "install", "demo-renamer", "--index", &index],
    );
    assert_eq!(out.status.code(), Some(5), "{}", text(&out));
    let shown = text(&out);
    assert!(
        shown.contains("demo-renamer 0.1.0"),
        "the manifest is shown first: {shown}"
    );
    assert!(shown.contains("not sandboxed"), "{shown}");
    assert!(shown.contains("nobody to ask"), "{shown}");
    assert!(
        !data.path().join("plugins").join("demo-renamer").exists(),
        "nothing may be installed without a yes"
    );
    assert_eq!(server.hits_for("/demo.zip"), 1);
}

#[test]
fn install_with_yes_installs_and_the_plugin_is_listed() {
    let data = tempfile::tempdir().unwrap();
    let (_server, index) = setup(None, 1);
    let args = [
        "plugins",
        "install",
        "demo-renamer",
        "--index",
        &index,
        "--yes",
    ];
    let out = ummp(data.path(), &args);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let dir = data.path().join("plugins").join("demo-renamer");
    assert!(dir.join("ummp-plugin.toml").is_file());
    let list = ummp(data.path(), &["plugins", "list"]);
    assert!(
        text(&list).contains("demo-renamer 0.1.0"),
        "{}",
        text(&list)
    );
    // A second install refuses instead of overwriting.
    let again = ummp(data.path(), &args);
    assert_eq!(again.status.code(), Some(2), "{}", text(&again));
}

// ★ A download whose hash is not the one in the index is refused, even with --yes.
#[test]
fn hash_mismatch_is_refused_even_with_yes() {
    let data = tempfile::tempdir().unwrap();
    let (_server, index) = setup(Some("0".repeat(64)), 1);
    let out = ummp(
        data.path(),
        &[
            "plugins",
            "install",
            "demo-renamer",
            "--index",
            &index,
            "--yes",
        ],
    );
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(text(&out).contains("sha256 mismatch"), "{}", text(&out));
    assert!(!data.path().join("plugins").join("demo-renamer").exists());
}

// ★ A plugin for another plugin API is refused before anything is downloaded.
#[test]
fn incompatible_api_is_refused_before_download() {
    let data = tempfile::tempdir().unwrap();
    let (server, index) = setup(None, 2);
    let out = ummp(
        data.path(),
        &[
            "plugins",
            "install",
            "demo-renamer",
            "--index",
            &index,
            "--yes",
        ],
    );
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(text(&out).contains("plugin API 2"), "{}", text(&out));
    assert_eq!(server.hits_for("/demo.zip"), 0, "must not download first");
}

#[test]
fn report_issue_dry_run_prints_a_redacted_report_and_sends_nothing() {
    let data = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let log = work.path().join("run.log");
    std::fs::write(
        &log,
        "opened /home/alice/mods/demo.jar\nkey sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789\nport failed\n",
    )
    .unwrap();
    let out = ummp(
        data.path(),
        &[
            "report-issue",
            "--log",
            log.to_str().unwrap(),
            "--command",
            "ummp port /home/alice/mods/demo --to 1.21.4",
            "--dry-run",
        ],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let shown = text(&out);
    assert!(!shown.contains("sk-ant-api03"), "{shown}");
    assert!(!shown.contains("alice"), "{shown}");
    assert!(
        shown.contains("[REDACTED]") && shown.contains("~/mods/demo.jar"),
        "{shown}"
    );
    assert!(shown.contains("port failed"));
}

// ★ Without a terminal nobody can say yes, so neither the browser nor `gh` is started.
#[cfg(unix)]
#[test]
fn report_issue_without_a_terminal_sends_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let data = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let marker = bin.path().join("called");
    for tool in ["gh", "xdg-open", "open"] {
        let path = bin.path().join(tool);
        std::fs::write(&path, format!("#!/bin/sh\ntouch '{}'\n", marker.display())).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    for extra in [&[][..], &["--gh"][..]] {
        let path_var = format!("{}:/usr/bin:/bin", bin.path().display());
        let out = Command::new(env!("CARGO_BIN_EXE_ummp"))
            .env("UMMP_DATA_DIR", data.path())
            .env("PATH", path_var)
            .stdin(Stdio::null())
            .args(["report-issue", "--command", "ummp port x"])
            .args(extra)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(5), "{}", text(&out));
        assert!(text(&out).contains("nobody to ask"), "{}", text(&out));
        assert!(!marker.exists(), "a tool was started without a yes");
    }
}
