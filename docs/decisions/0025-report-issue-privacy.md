# ADR 0025: Issue reporting and privacy

**Status:** Accepted
**Date:** 2026-12-02
**Scope:** `core/src/issue_report.rs`, `ummp report-issue`

## Context

Phase 14.F gives people a one-command way to report a problem. A report is text that leaves the
person's computer and becomes public on GitHub, and logs and reports routinely contain home
directories, user names and, by accident, keys. The product must never send anything the person
has not seen and approved.

## Decision

1. **What goes in.** UMMP version, OS and architecture, the command line the person says they ran
   (`--command`), an optional Markdown report file (`--report`), and the last 80 lines of an
   optional log (`--log`). Nothing else. UMMP does not read project files, mod JARs, the
   knowledge base, settings or credentials.
2. **Redaction runs on everything, before display.** Home paths become `~` (`/home/<u>`,
   `/Users/<u>`, `C:\Users\<u>`, and the current `$HOME`). Token shapes become `[redacted]`:
   known prefixes (`sk-`, `ghp_`, `github_pat_`, `AKIA…`), opaque strings of 40+ characters, the
   value after `api_key`, `token`, `secret`, `password`, `authorization` (with `=` or `:`), and
   `Bearer` / `Basic` credentials. The pass is deliberately aggressive: a false positive costs a
   word, a miss costs a secret.
3. **The person sees the whole text.** The full report is printed before any question. The size
   cap is 12,000 characters (older content is cut, with a marker).
4. **Sending needs a yes.** Two routes: open the browser on a pre-filled
   `issues/new?title=…&body=…` URL (capped at 7,000 characters; longer bodies are sent only with
   `--gh`), or `gh issue create --body-file -` with `--gh`. With no terminal the command refuses
   and sends nothing (exit 5). `--dry-run` prints the report and exits 0 without asking.
5. **Testable boundary.** `send_report` takes an `Opener` trait object and a `confirm` callback;
   a fake opener proves that a "no" opens nothing. The CLI's `SystemOpener` is the only code that
   starts `xdg-open`, `open`, `rundll32` or `gh`.
6. **Default repository** `intorbmn/universal-minecraft-mod-porter`, overridable with `--repo`.

## Consequences

- The report cannot contain a session id or a project path the person did not type or paste; a
  session-aware report would need `AppServices` and is left for later (KNOWN_LIMITATIONS).
- Redaction is pattern-based, not a guarantee. The confirmation step is the real control; the
  docs tell people to read the text.
- Browser mode hands the text to the browser's URL handling; very long reports must use `--gh`.

## Rejected alternatives

- **Silent telemetry or crash upload.** Contradicts the project's rule that network calls are
  explicit and opt-in (the same rule the update check follows).
- **Attach the project or the mod.** Mods are third-party copyrighted files and may be private.
- **Trust the person to redact by hand.** Redaction by default plus a visible preview is safer
  and costs nothing.
