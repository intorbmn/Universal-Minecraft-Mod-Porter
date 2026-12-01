//! Read-only GitHub Releases update checks. This module never downloads binaries.

use serde_json::Value;
use std::cmp::Ordering;
use std::time::Duration;

// `/releases/latest` skips prereleases and answers 404 while only release candidates exist,
// so the check reads the newest releases and filters them itself.
const RELEASES_API: &str =
    "https://api.github.com/repos/intorbmn/Universal-Minecraft-Mod-Porter/releases?per_page=30";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseUpdate {
    pub tag_name: String,
    pub html_url: String,
}

/// Return the newest published release that is newer than the running version. Stable builds
/// only consider stable releases; release-candidate builds also consider newer prereleases.
pub fn check_for_update(current_version: &str) -> Result<Option<ReleaseUpdate>, String> {
    check_for_update_at(RELEASES_API, current_version)
}

/// Injectable endpoint for deterministic tests and compatible GitHub Enterprise instances.
pub fn check_for_update_at(
    endpoint: &str,
    current_version: &str,
) -> Result<Option<ReleaseUpdate>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(5))
        .build();
    let response = agent
        .get(endpoint)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", "Universal-Minecraft-Mod-Porter")
        .call()
        .map_err(|error| format!("GitHub Releases request failed: {error}"))?;
    let body = response
        .into_string()
        .map_err(|error| format!("could not read GitHub Releases response: {error}"))?;
    let value: Value = serde_json::from_str(&body)
        .map_err(|error| format!("GitHub Releases returned invalid JSON: {error}"))?;
    let releases = value
        .as_array()
        .ok_or_else(|| "GitHub Releases response is not a list".to_string())?;
    let wants_prereleases = parse_version(current_version).is_some_and(|(_, pre)| pre.is_some());

    let mut best: Option<ReleaseUpdate> = None;
    for release in releases {
        if release["draft"].as_bool().unwrap_or(true) {
            continue;
        }
        if release["prerelease"].as_bool().unwrap_or(true) && !wants_prereleases {
            continue;
        }
        let Some(tag_name) = release["tag_name"]
            .as_str()
            .filter(|t| !t.trim().is_empty())
        else {
            continue;
        };
        let Some(html_url) = release["html_url"]
            .as_str()
            .filter(|u| u.starts_with("https://"))
        else {
            continue;
        };
        let beats_best = best
            .as_ref()
            .is_none_or(|current_best| is_newer(tag_name, &current_best.tag_name));
        if is_newer(tag_name, current_version) && beats_best {
            best = Some(ReleaseUpdate {
                tag_name: tag_name.to_string(),
                html_url: html_url.to_string(),
            });
        }
    }
    Ok(best)
}

fn parse_version(value: &str) -> Option<(Vec<u64>, Option<String>)> {
    let value = value.trim();
    let value = value.strip_prefix('v').unwrap_or(value);
    let (core, prerelease) = value
        .split_once('-')
        .map_or((value, None), |(core, pre)| (core, Some(pre.to_string())));
    let parts = core
        .split('.')
        .map(str::parse::<u64>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    (parts.len() == 3).then_some((parts, prerelease))
}

fn is_newer(candidate: &str, current: &str) -> bool {
    let (Some((candidate_core, candidate_pre)), Some((current_core, current_pre))) =
        (parse_version(candidate), parse_version(current))
    else {
        return false;
    };
    match candidate_core.cmp(&current_core) {
        Ordering::Greater => true,
        Ordering::Less => false,
        Ordering::Equal => match (candidate_pre, current_pre) {
            (None, Some(_)) => true,
            (Some(_) | None, None) => false,
            (Some(candidate), Some(current)) => candidate > current,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    fn serve_once(body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 0 && line != "\r\n" {
                line.clear();
            }
            write!(
                stream,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        });
        format!("http://{address}/releases")
    }

    fn release(tag: &str, prerelease: bool, draft: bool) -> String {
        format!(
            r#"{{"tag_name":"{tag}","prerelease":{prerelease},"draft":{draft},"html_url":"https://github.com/intorbmn/Universal-Minecraft-Mod-Porter/releases/tag/{tag}"}}"#
        )
    }

    fn list(items: &[String]) -> &'static str {
        Box::leak(format!("[{}]", items.join(",")).into_boxed_str())
    }

    #[test]
    fn newer_release_is_returned_from_fake_github_server() {
        let endpoint = serve_once(list(&[release("v1.0.1", false, false)]));
        let update = check_for_update_at(&endpoint, "1.0.0-rc.1")
            .unwrap()
            .unwrap();
        assert_eq!(update.tag_name, "v1.0.1");
        assert!(update.html_url.ends_with("v1.0.1"));
    }

    #[test]
    fn same_or_older_release_is_not_an_update() {
        let same = serve_once(list(&[release("v1.0.0", false, false)]));
        assert!(check_for_update_at(&same, "1.0.0").unwrap().is_none());

        let older = serve_once(list(&[release("v0.9.9", false, false)]));
        assert!(check_for_update_at(&older, "1.0.0").unwrap().is_none());
    }

    #[test]
    fn only_prereleases_published_is_not_an_error() {
        // The state of the repository on 2026-12-01: `/releases/latest` answered 404.
        let endpoint = serve_once(list(&[release("v1.0.0-rc.1", true, false)]));
        assert_eq!(check_for_update_at(&endpoint, "1.0.0-rc.1"), Ok(None));
    }

    #[test]
    fn release_candidate_users_are_offered_a_newer_release_candidate() {
        let endpoint = serve_once(list(&[
            release("v1.0.0-rc.2", true, false),
            release("v1.0.0-rc.1", true, false),
        ]));
        let update = check_for_update_at(&endpoint, "1.0.0-rc.1")
            .unwrap()
            .unwrap();
        assert_eq!(update.tag_name, "v1.0.0-rc.2");
    }

    #[test]
    fn stable_users_are_not_offered_prereleases_or_drafts() {
        let endpoint = serve_once(list(&[
            release("v1.1.0", false, true),
            release("v1.0.1-rc.1", true, false),
            release("v1.0.0", false, false),
        ]));
        assert_eq!(check_for_update_at(&endpoint, "1.0.0"), Ok(None));
    }

    #[test]
    fn newest_matching_release_wins_whatever_the_list_order() {
        let endpoint = serve_once(list(&[
            release("v1.0.1", false, false),
            release("v1.2.0", false, false),
            release("v1.1.0", false, false),
        ]));
        let update = check_for_update_at(&endpoint, "1.0.0").unwrap().unwrap();
        assert_eq!(update.tag_name, "v1.2.0");
    }

    #[test]
    fn invalid_or_unreachable_endpoint_returns_an_error() {
        assert!(check_for_update_at("http://127.0.0.1:1/unreachable", "1.0.0").is_err());
    }

    #[test]
    fn stable_release_is_newer_than_its_release_candidate() {
        assert!(is_newer("1.0.0", "1.0.0-rc.1"));
        assert!(!is_newer("1.0.0-rc.1", "1.0.0"));
        assert!(is_newer("1.0.1", "1.0.0"));
    }
}
