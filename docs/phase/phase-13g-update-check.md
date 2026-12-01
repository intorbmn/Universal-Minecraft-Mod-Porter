# Phase 13.G — Update check

## Behaviour
- `ummp update --check` queries the latest stable release at the project's GitHub Releases API endpoint.
- The CLI prints the newer tag and release URL; it never downloads, installs or replaces binaries.
- Automatic checks are opt-in via `check_updates = true` in `ummp.toml` or `UMMP_CHECK_UPDATES=true`.
- When enabled, the automatic check is throttled to once per 24 hours. Network and malformed-response errors are silent in the background.
- No telemetry or user identifiers are sent. The request uses a generic User-Agent and GitHub's public API.

## Tests
- Newer stable release is reported from a local fake HTTP server.
- Same and older releases are not reported.
- Stable 1.0.0 is newer than 1.0.0-rc.1.
- Unreachable endpoint returns an error for explicit checks.
- Configuration defaults to disabled and supports explicit opt-in.

## Acceptance
- [x] Stable CI passes provider tests, CLI tests, Clippy and formatting (latest integrated run [#971](https://github.com/intorbmn/Universal-Minecraft-Mod-Porter/actions/runs/45117075173)).
- [x] Verified against GitHub Releases on 2026-12-02: the user installed `v1.0.0-rc.2` on Windows; `ummp --version` printed `1.0.0-rc.2` and `ummp update --check` reported no newer release (no error). With `v1.0.0-rc.1` it had failed with HTTP 404 because `/releases/latest` ignores prereleases; fixed in PR #36 before rc.2.
- [x] Verified with `strace` on the release binary (2026-11-23): disabled = 0 `connect` calls and no state file; enabled first run connects and writes `last-update-check`; second run within 24 h = 0 `connect` calls.
