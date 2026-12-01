//! Issue reports (Phase 14.F, ADR 0025): build a bug report that is safe to paste into a public
//! GitHub issue, and send it only after the user has seen the full text and said yes.
//!
//! The report holds the UMMP version, the OS, the command, the Markdown report the user points
//! at, and the tail of a log the user points at. Nothing else: no project file is ever read, so
//! no mod source can end up in it. Home folders are shortened to `~` and token-like strings are
//! replaced before the text is built, so the text the user confirms is the text that is sent.

use std::fmt::Write as _;

pub const REDACTED: &str = "[REDACTED]";
/// Log lines kept from the end of a log.
pub const LOG_TAIL_LINES: usize = 80;
/// Longest Markdown report kept, in characters.
pub const MAX_REPORT_CHARS: usize = 12_000;
/// GitHub refuses very long URLs; the encoded `issues/new` URL is kept under this.
const MAX_URL_LEN: usize = 7_000;

pub const DEFAULT_REPO: &str = "intorbmn/Universal-Minecraft-Mod-Porter";

/// Words that mark a value as a secret when followed by `=` or `:`.
const SECRET_KEYS: [&str; 9] = [
    "api_key",
    "api-key",
    "apikey",
    "token",
    "secret",
    "password",
    "passwd",
    "authorization",
    "x-api-key",
];

/// Prefixes of well-known token formats. A token with one of these and 16+ characters is secret.
const TOKEN_PREFIXES: [&str; 13] = [
    "sk-",
    "sk_",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "xoxb-",
    "xoxp-",
    "AKIA",
    "AIza",
];

const fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// Shorten home folders: the one given, plus the `/home/<user>`, `/Users/<user>` and
/// `C:\Users\<user>` shapes so other users' paths in a log are anonymous too.
fn anonymize_paths(text: &str, home: Option<&str>) -> String {
    let mut out = text.to_string();
    if let Some(home) = home.map(str::trim_end).filter(|h| h.len() > 1) {
        for variant in [home.to_string(), home.replace('\\', "/")] {
            out = out.replace(&variant, "~");
        }
    }
    for marker in ["/home/", "/Users/", "\\Users\\"] {
        let mut result = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find(marker) {
            // `C:\Users\x` becomes `~`: the drive letter goes with it.
            let mut before = &rest[..at];
            if marker.starts_with('\\') {
                if let Some(b) = before.strip_suffix(':') {
                    if let Some(drive) = b.chars().next_back().filter(char::is_ascii_alphabetic) {
                        before = &b[..b.len() - drive.len_utf8()];
                    }
                }
            }
            result.push_str(before);
            let after = &rest[at + marker.len()..];
            let user_len = after
                .find(|c: char| matches!(c, '/' | '\\' | '"' | '\'') || c.is_whitespace())
                .unwrap_or(after.len());
            if user_len == 0 {
                result.push_str(marker);
            } else {
                result.push('~');
            }
            rest = &after[user_len..];
        }
        result.push_str(rest);
        out = result;
    }
    out
}

/// Byte ranges of secret values in one line.
fn secret_ranges(line: &str) -> Vec<(usize, usize)> {
    let lower = line.to_ascii_lowercase();
    let bytes = line.as_bytes();
    let mut ranges = Vec::new();
    let mut value_after = |from: usize, need_sep: bool| {
        let mut i = from;
        let mut saw_sep = !need_sep;
        while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'=' | b':' | b'"' | b'\'') {
            if matches!(bytes[i], b'=' | b':') {
                saw_sep = true;
            }
            i += 1;
        }
        if !saw_sep || i >= bytes.len() {
            return;
        }
        let end = line[i..]
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ',' | '&' | ';' | '}'))
            .map_or(line.len(), |n| i + n);
        if end > i {
            ranges.push((i, end));
        }
    };
    for key in SECRET_KEYS {
        for (at, _) in lower.match_indices(key) {
            value_after(at + key.len(), true);
        }
    }
    for scheme in ["bearer", "basic"] {
        for (at, _) in lower.match_indices(scheme) {
            let end = at + scheme.len();
            // Only the HTTP header shape `Bearer <token>`, not the word inside another word.
            if bytes.get(end) == Some(&b' ') {
                value_after(end, false);
            }
        }
    }
    ranges
}

/// Byte ranges of tokens that look like credentials: known prefixes, or 40+ opaque characters.
fn token_ranges(line: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut start: Option<usize> = None;
    let mut push = |s: usize, e: usize| {
        let tok = &line[s..e];
        let known = tok.len() >= 16 && TOKEN_PREFIXES.iter().any(|p| tok.starts_with(p));
        let opaque = tok.len() >= 40
            && tok.chars().any(|c| c.is_ascii_digit())
            && tok.chars().any(|c| c.is_ascii_alphabetic());
        if known || opaque {
            ranges.push((s, e));
        }
    };
    for (i, c) in line.char_indices() {
        match (is_token_char(c), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                push(s, i);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        push(s, line.len());
    }
    ranges
}

fn redact_line(line: &str) -> String {
    let mut ranges = secret_ranges(line);
    ranges.extend(token_ranges(line));
    if ranges.is_empty() {
        return line.to_string();
    }
    ranges.sort_unstable();
    let mut out = String::with_capacity(line.len());
    let mut cursor = 0;
    for (s, e) in ranges {
        if e <= cursor {
            continue;
        }
        let s = s.max(cursor);
        out.push_str(&line[cursor..s]);
        out.push_str(REDACTED);
        cursor = e;
    }
    out.push_str(&line[cursor..]);
    out
}

/// Remove what must not leave the machine: home paths and credential-like values.
#[must_use]
pub fn redact(text: &str, home: Option<&str>) -> String {
    anonymize_paths(text, home)
        .lines()
        .map(redact_line)
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Debug, Clone, Copy)]
pub struct ReportInput<'a> {
    pub version: &'a str,
    pub os: &'a str,
    pub command: Option<&'a str>,
    /// Contents of a Markdown report file the user chose (for example `UMMP_PACK_REPORT.md`).
    pub report: Option<&'a str>,
    /// Contents of a log file the user chose; only the last [`LOG_TAIL_LINES`] lines are kept.
    pub log: Option<&'a str>,
}

fn cap_chars(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        None => text.to_string(),
        Some((at, _)) => format!("{}\n[... cut at {max} characters]", &text[..at]),
    }
}

/// Build the issue body. Every part that came from the user's files goes through [`redact`].
#[must_use]
pub fn build_report(input: &ReportInput<'_>, home: Option<&str>) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "**UMMP:** {}", input.version);
    let _ = writeln!(out, "**OS:** {}", input.os);
    if let Some(cmd) = input.command.filter(|c| !c.trim().is_empty()) {
        let _ = writeln!(out, "**Command:** `{}`", redact(cmd.trim(), home));
    }
    if let Some(report) = input.report.filter(|r| !r.trim().is_empty()) {
        let _ = write!(
            out,
            "\n## Report\n\n{}\n",
            cap_chars(&redact(report.trim(), home), MAX_REPORT_CHARS)
        );
    }
    if let Some(log) = input.log.filter(|l| !l.trim().is_empty()) {
        let lines: Vec<&str> = log.lines().collect();
        let tail = &lines[lines.len().saturating_sub(LOG_TAIL_LINES)..];
        let _ = write!(
            out,
            "\n## Log (last {} line(s))\n\n```text\n{}\n```\n",
            tail.len(),
            redact(&tail.join("\n"), home).replace("```", "'''")
        );
    }
    out
}

fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// A pre-filled `issues/new` URL. A body too long for a URL is cut and says so; the full text is
/// what the user saw and confirmed in the terminal.
#[must_use]
pub fn issue_url(repo: &str, title: &str, body: &str) -> String {
    let base = format!(
        "https://github.com/{repo}/issues/new?title={}&body=",
        percent_encode(title)
    );
    let note = "\n\n[cut: the full report did not fit in a link; paste the rest here]";
    let mut encoded = percent_encode(body);
    if base.len() + encoded.len() > MAX_URL_LEN {
        let mut kept = String::new();
        let mut size = base.len() + percent_encode(note).len();
        for c in body.chars() {
            let piece = percent_encode(c.encode_utf8(&mut [0; 4]));
            if size + piece.len() > MAX_URL_LEN {
                break;
            }
            size += piece.len();
            kept.push(c);
        }
        kept.push_str(note);
        encoded = percent_encode(&kept);
    }
    format!("{base}{encoded}")
}

/// How a confirmed report leaves the machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Open this pre-filled URL in the browser; the user still presses "Submit new issue".
    Browser { url: String },
    /// Create the issue with the GitHub CLI.
    Gh {
        repo: String,
        title: String,
        body: String,
    },
}

pub trait Opener {
    fn perform(&self, action: &Action) -> std::io::Result<()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Declined,
    Sent,
}

/// Show `body` through `confirm`, and only on a yes hand the action to `opener`.
/// On a no (or when `confirm` cannot ask) nothing is opened and nothing is created.
pub fn send_report(
    repo: &str,
    title: &str,
    body: &str,
    use_gh: bool,
    confirm: impl FnOnce(&str) -> std::io::Result<bool>,
    opener: &dyn Opener,
) -> std::io::Result<Outcome> {
    if !confirm(body)? {
        return Ok(Outcome::Declined);
    }
    let action = if use_gh {
        Action::Gh {
            repo: repo.to_string(),
            title: title.to_string(),
            body: body.to_string(),
        }
    } else {
        Action::Browser {
            url: issue_url(repo, title, body),
        }
    };
    opener.perform(&action)?;
    Ok(Outcome::Sent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    // ★ Credentials and home paths do not survive redaction; ordinary text does.
    #[test]
    fn redaction_removes_tokens_and_home_paths() {
        let anthropic = "sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789ABCD";
        let github = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";
        let text = format!(
            "key {anthropic} and {github}\n\
             Authorization: Bearer abc.def-ghi\n\
             api_key=hunter2 password: \"p4ss w0rd\" ok\n\
             opened /home/alice/mods/demo.jar and C:\\Users\\Bob\\AppData\\x.log\n\
             /srv/custom/me/work/file.txt\n\
             DemoWidget -> DemoGadget at core/src/lib.rs:12"
        );
        let out = redact(&text, Some("/srv/custom/me"));
        for secret in [
            anthropic,
            github,
            "abc.def-ghi",
            "hunter2",
            "p4ss",
            "alice",
            "Bob",
            "/srv/custom/me",
        ] {
            assert!(!out.contains(secret), "`{secret}` leaked:\n{out}");
        }
        assert!(out.contains("~/mods/demo.jar"), "{out}");
        assert!(out.contains("~\\AppData\\x.log"), "{out}");
        assert!(out.contains("~/work/file.txt"), "{out}");
        assert!(out.contains("DemoWidget -> DemoGadget at core/src/lib.rs:12"));
        assert!(out.contains("password: \"[REDACTED]"), "{out}");
    }

    #[test]
    fn long_opaque_strings_are_redacted_but_short_words_are_not() {
        let opaque = "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3";
        let out = redact(&format!("hash {opaque} done, token limit reached"), None);
        assert!(!out.contains(opaque));
        assert!(out.contains("token limit reached"));
    }

    #[test]
    fn report_has_version_os_command_and_a_redacted_log_tail() {
        let log = (1..=200).fold(String::new(), |mut s, i| {
            let _ = writeln!(s, "line {i} token=secret{i}");
            s
        });
        let body = build_report(
            &ReportInput {
                version: "1.0.0-rc.2",
                os: "linux x86_64",
                command: Some("ummp port /home/alice/mod --to 1.21.4"),
                report: Some("# Report\nport failed"),
                log: Some(&log),
            },
            None,
        );
        assert!(body.contains("**UMMP:** 1.0.0-rc.2"));
        assert!(body.contains("ummp port ~/mod --to 1.21.4"));
        assert!(body.contains("port failed"));
        assert!(body.contains("line 200"));
        assert!(!body.contains("line 120 "), "only the tail is kept");
        assert!(!body.contains("secret200"));
        assert!(body.contains("last 80 line(s)"));
    }

    #[test]
    fn long_bodies_make_a_short_valid_url() {
        let body = "é ".repeat(20_000);
        let url = issue_url(DEFAULT_REPO, "Port fails", &body);
        assert!(url.len() <= MAX_URL_LEN, "{}", url.len());
        assert!(url.starts_with(
            "https://github.com/intorbmn/Universal-Minecraft-Mod-Porter/issues/new?title=Port%20fails&body="
        ));
        assert!(url.contains("%5Bcut"));
        assert!(url.is_ascii());
    }

    struct Recorder(RefCell<Vec<Action>>);
    impl Opener for Recorder {
        fn perform(&self, action: &Action) -> std::io::Result<()> {
            self.0.borrow_mut().push(action.clone());
            Ok(())
        }
    }

    // ★ Nothing is opened or created unless the user said yes to the text that was shown.
    #[test]
    fn nothing_is_sent_without_confirmation() {
        let opener = Recorder(RefCell::new(Vec::new()));
        let shown = RefCell::new(String::new());
        let outcome = send_report(
            DEFAULT_REPO,
            "t",
            "the body",
            false,
            |text| {
                *shown.borrow_mut() = text.to_string();
                Ok(false)
            },
            &opener,
        )
        .unwrap();
        assert_eq!(outcome, Outcome::Declined);
        assert!(
            opener.0.borrow().is_empty(),
            "declined, but something was sent"
        );
        assert_eq!(
            *shown.borrow(),
            "the body",
            "the user must see the full text"
        );

        // A confirmation that cannot be asked (no terminal) is an error, not a yes.
        let err = send_report(
            DEFAULT_REPO,
            "t",
            "b",
            true,
            |_| Err(std::io::Error::other("no terminal")),
            &opener,
        );
        assert!(err.is_err());
        assert!(opener.0.borrow().is_empty());

        let outcome =
            send_report(DEFAULT_REPO, "t", "the body", false, |_| Ok(true), &opener).unwrap();
        assert_eq!(outcome, Outcome::Sent);
        let calls = opener.0.borrow();
        assert_eq!(calls.len(), 1);
        assert!(matches!(&calls[0], Action::Browser { url } if url.contains("the%20body")));
    }

    #[test]
    fn gh_route_sends_the_same_confirmed_text() {
        let opener = Recorder(RefCell::new(Vec::new()));
        send_report("o/r", "title", "body text", true, |_| Ok(true), &opener).unwrap();
        assert_eq!(
            *opener.0.borrow(),
            vec![Action::Gh {
                repo: "o/r".into(),
                title: "title".into(),
                body: "body text".into()
            }]
        );
    }
}
