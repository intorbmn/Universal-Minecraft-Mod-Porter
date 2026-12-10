//! Official loader version lookup for new mod projects (Phase 15.A, ADR 0026).
//!
//! Reads only public metadata (Fabric meta, Forge promotions, Fabric and NeoForge Maven
//! metadata) through [`fetch_limited`]. An unexpected response is an error, never a guess:
//! the caller then uses its bundled fallback table and says so.

use crate::download::fetch_with_timeout;
use std::time::Duration;

/// Version metadata is small; a dead network should fall back to the bundled table quickly.
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(10);
use serde_json::Value;

const MAX_BYTES: usize = 2 * 1024 * 1024;

/// Where the metadata comes from; tests point this at a local server.
#[derive(Debug, Clone)]
pub struct Sources {
    pub fabric_meta: String,
    pub fabric_maven: String,
    pub forge_promotions: String,
    pub neoforge_maven: String,
}

impl Sources {
    #[must_use]
    pub fn official() -> Self {
        Self {
            fabric_meta: "https://meta.fabricmc.net".into(),
            fabric_maven: "https://maven.fabricmc.net".into(),
            forge_promotions:
                "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json"
                    .into(),
            neoforge_maven: "https://maven.neoforged.net/releases".into(),
        }
    }
}

/// Versions to put into a new project: the loader, and Fabric API for Fabric.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoaderVersions {
    pub loader: String,
    pub api: Option<String>,
}

/// Looks up the newest loader build for Minecraft `mc` from the official sources.
pub fn lookup(loader: &str, mc: &str) -> Result<LoaderVersions, String> {
    lookup_at(&Sources::official(), loader, mc)
}

/// [`lookup`] against `sources`.
pub fn lookup_at(sources: &Sources, loader: &str, mc: &str) -> Result<LoaderVersions, String> {
    match loader {
        "fabric" => fabric(sources, mc),
        "forge" => forge(sources, mc),
        "neoforge" => neoforge(sources, mc),
        other => Err(format!("unknown loader '{other}'")),
    }
}

fn get_json(url: &str, what: &str) -> Result<Value, String> {
    let body = fetch_with_timeout(url, MAX_BYTES, LOOKUP_TIMEOUT)?;
    serde_json::from_slice(&body).map_err(|e| format!("{what}: invalid JSON from {url}: {e}"))
}

/// `<version>` values of a Maven `maven-metadata.xml`, in file order.
fn maven_versions(url: &str, what: &str) -> Result<Vec<String>, String> {
    let body = fetch_with_timeout(url, MAX_BYTES, LOOKUP_TIMEOUT)?;
    let text =
        String::from_utf8(body).map_err(|_| format!("{what}: metadata at {url} is not text"))?;
    if !text.contains("<metadata") {
        return Err(format!("{what}: {url} is not Maven metadata"));
    }
    let mut out = Vec::new();
    let mut rest = text.as_str();
    while let Some(start) = rest.find("<version>") {
        let after = &rest[start + "<version>".len()..];
        let Some(end) = after.find("</version>") else {
            break;
        };
        out.push(after[..end].trim().to_string());
        rest = &after[end..];
    }
    Ok(out)
}

fn fabric(s: &Sources, mc: &str) -> Result<LoaderVersions, String> {
    let url = format!("{}/v2/versions/loader/{mc}", s.fabric_meta);
    let list = get_json(&url, "Fabric meta")?;
    let entries = list
        .as_array()
        .ok_or_else(|| format!("Fabric meta: {url} did not return a list"))?;
    let loader = entries
        .iter()
        .find(|e| e["loader"]["stable"].as_bool() == Some(true))
        .or_else(|| entries.first())
        .and_then(|e| e["loader"]["version"].as_str())
        .ok_or_else(|| format!("Fabric has no loader for Minecraft {mc}"))?
        .to_string();

    let maven = format!(
        "{}/net/fabricmc/fabric-api/fabric-api/maven-metadata.xml",
        s.fabric_maven
    );
    let all = maven_versions(&maven, "Fabric API")?;
    let newest = |suffix: String| all.iter().rfind(|v| v.ends_with(&suffix)).cloned();
    // Builds for 1.16.x and 1.17.x are tagged with the minor line only (`+1.16`).
    let minor = mc.split('.').take(2).collect::<Vec<_>>().join(".");
    let api = newest(format!("+{mc}"))
        .or_else(|| newest(format!("+{minor}")))
        .ok_or_else(|| format!("Fabric API has no build for Minecraft {mc}"))?;
    Ok(LoaderVersions {
        loader,
        api: Some(api),
    })
}

fn forge(s: &Sources, mc: &str) -> Result<LoaderVersions, String> {
    let promos = get_json(&s.forge_promotions, "Forge promotions")?;
    let promos = promos
        .get("promos")
        .and_then(Value::as_object)
        .ok_or_else(|| "Forge promotions: no 'promos' object".to_string())?;
    let loader = promos
        .get(&format!("{mc}-recommended"))
        .or_else(|| promos.get(&format!("{mc}-latest")))
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Forge has no build for Minecraft {mc}"))?;
    Ok(LoaderVersions {
        loader: loader.to_string(),
        api: None,
    })
}

/// NeoForge versions start with the Minecraft version without its leading `1.`
/// (`1.21.1` → `21.1.`, `1.21` → `21.0.`); from 26.x they start with the full three-part
/// Minecraft version (`26.1` → `26.1.0.`), so 26.1 never picks a 26.1.1 build.
fn neoforge_prefix(mc: &str) -> String {
    mc.strip_prefix("1.").map_or_else(
        || {
            if mc.matches('.').count() == 1 {
                format!("{mc}.0.")
            } else {
                format!("{mc}.")
            }
        },
        |rest| {
            let mut parts = rest.splitn(2, '.');
            let major = parts.next().unwrap_or_default();
            let minor = parts.next().unwrap_or("0");
            format!("{major}.{minor}.")
        },
    )
}

fn neoforge(s: &Sources, mc: &str) -> Result<LoaderVersions, String> {
    let url = format!(
        "{}/net/neoforged/neoforge/maven-metadata.xml",
        s.neoforge_maven
    );
    let prefix = neoforge_prefix(mc);
    let loader = maven_versions(&url, "NeoForge")?
        .into_iter()
        .filter(|v| v.starts_with(&prefix) && !v.contains('-'))
        .next_back()
        .ok_or_else(|| format!("NeoForge has no stable build for Minecraft {mc}"))?;
    Ok(LoaderVersions { loader, api: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// Serves `routes` (path → body) for `requests` connections; unknown paths get 404.
    fn serve(routes: &[(&str, &str)], requests: usize) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let routes: HashMap<String, String> = routes
            .iter()
            .map(|(p, b)| ((*p).to_string(), (*b).to_string()))
            .collect();
        std::thread::spawn(move || {
            for _ in 0..requests {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                reader.read_line(&mut request).unwrap();
                let path = request.split_whitespace().nth(1).unwrap_or("").to_string();
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap() > 0 && line != "\r\n" {
                    line.clear();
                }
                let (status, body) = routes
                    .get(&path)
                    .map_or(("404 Not Found", String::new()), |b| ("200 OK", b.clone()));
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        format!("http://{address}")
    }

    fn sources(base: &str) -> Sources {
        Sources {
            fabric_meta: base.into(),
            fabric_maven: base.into(),
            forge_promotions: format!("{base}/promotions_slim.json"),
            neoforge_maven: base.into(),
        }
    }

    fn metadata(versions: &[&str]) -> String {
        let items: String = versions.iter().fold(String::new(), |mut acc, v| {
            acc.push_str("<version>");
            acc.push_str(v);
            acc.push_str("</version>");
            acc
        });
        format!("<?xml version=\"1.0\"?><metadata><versioning><versions>{items}</versions></versioning></metadata>")
    }

    const FABRIC_API: &str = "/net/fabricmc/fabric-api/fabric-api/maven-metadata.xml";
    const NEOFORGE: &str = "/net/neoforged/neoforge/maven-metadata.xml";

    #[test]
    fn fabric_picks_stable_loader_and_newest_matching_api() {
        let meta = r#"[{"loader":{"version":"0.17.0-beta","stable":false}},{"loader":{"version":"0.16.9","stable":true}}]"#;
        let api = metadata(&["0.100.0+1.21.1", "0.101.0+1.21.2", "0.102.0+1.21.1"]);
        let base = serve(
            &[("/v2/versions/loader/1.21.1", meta), (FABRIC_API, &api)],
            2,
        );
        let v = lookup_at(&sources(&base), "fabric", "1.21.1").unwrap();
        assert_eq!(v.loader, "0.16.9");
        assert_eq!(v.api.as_deref(), Some("0.102.0+1.21.1"));
    }

    #[test]
    fn fabric_api_for_a_patch_release_falls_back_to_the_minor_line() {
        // Fabric API builds for 1.16.x and 1.17.x are tagged `+1.16` and `+1.17`.
        let meta = r#"[{"loader":{"version":"0.16.9","stable":true}}]"#;
        let api = metadata(&[
            "0.41.0+1.16",
            "0.42.0+1.16",
            "0.42.0+1.17",
            "0.43.0+1.16.5x",
        ]);
        let base = serve(
            &[("/v2/versions/loader/1.16.5", meta), (FABRIC_API, &api)],
            2,
        );
        let v = lookup_at(&sources(&base), "fabric", "1.16.5").unwrap();
        assert_eq!(v.api.as_deref(), Some("0.42.0+1.16"));
    }

    #[test]
    fn forge_prefers_recommended_then_latest() {
        let promos = r#"{"promos":{"1.20.1-latest":"47.4.9","1.20.1-recommended":"47.3.0","1.21.1-latest":"52.1.0"}}"#;
        let base = serve(&[("/promotions_slim.json", promos)], 2);
        assert_eq!(
            lookup_at(&sources(&base), "forge", "1.20.1")
                .unwrap()
                .loader,
            "47.3.0"
        );
        assert_eq!(
            lookup_at(&sources(&base), "forge", "1.21.1")
                .unwrap()
                .loader,
            "52.1.0"
        );
    }

    #[test]
    fn neoforge_skips_beta_versions() {
        let meta = metadata(&["21.1.76", "21.1.77", "21.1.78-beta", "21.4.1"]);
        let base = serve(&[(NEOFORGE, &meta)], 1);
        let v = lookup_at(&sources(&base), "neoforge", "1.21.1").unwrap();
        assert_eq!(v.loader, "21.1.77");
        assert_eq!(v.api, None);
    }

    #[test]
    fn neoforge_prefix_follows_minecraft_version() {
        assert_eq!(neoforge_prefix("1.21.1"), "21.1.");
        assert_eq!(neoforge_prefix("1.21"), "21.0.");
        assert_eq!(neoforge_prefix("1.20.4"), "20.4.");
        assert_eq!(neoforge_prefix("26.1"), "26.1.0.");
        assert_eq!(neoforge_prefix("26.1.1"), "26.1.1.");
    }

    #[test]
    fn missing_minecraft_version_is_an_error() {
        let promos = r#"{"promos":{"1.20.1-latest":"47.4.9"}}"#;
        let base = serve(&[("/promotions_slim.json", promos)], 1);
        let err = lookup_at(&sources(&base), "forge", "1.20.4").unwrap_err();
        assert!(err.contains("1.20.4"), "{err}");

        let api = metadata(&["0.92.2+1.20.1"]);
        let meta = r#"[{"loader":{"version":"0.16.9","stable":true}}]"#;
        let base = serve(
            &[("/v2/versions/loader/1.21.1", meta), (FABRIC_API, &api)],
            2,
        );
        let err = lookup_at(&sources(&base), "fabric", "1.21.1").unwrap_err();
        assert!(err.contains("Fabric API"), "{err}");
    }

    #[test]
    fn html_instead_of_data_is_an_error() {
        let html = "<html><body>maintenance</body></html>";
        let base = serve(&[("/promotions_slim.json", html), (NEOFORGE, html)], 2);
        assert!(lookup_at(&sources(&base), "forge", "1.20.1")
            .unwrap_err()
            .contains("invalid JSON"));
        assert!(lookup_at(&sources(&base), "neoforge", "1.21.1")
            .unwrap_err()
            .contains("not Maven metadata"));
    }

    #[test]
    fn unknown_loader_is_an_error() {
        assert!(lookup_at(&Sources::official(), "quilt", "1.21.1").is_err());
    }
}
