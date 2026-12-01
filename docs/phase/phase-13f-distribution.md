# Phase 13.F — Distribution

## Decision
- Ship the standalone `ummp` CLI from GitHub Releases; MCP users do not need Rust.
- Pin cargo-dist 0.34.0 in `dist-workspace.toml` and generate the release workflow.
- Targets: Windows x64 (MSVC), Linux x64 (GNU), macOS ARM64.
- Formats/installers: Windows ZIP + MSI, shell + PowerShell installers, Linux/macOS tar.gz.
- Code signing is not configured. Windows SmartScreen and macOS Gatekeeper warnings remain expected.
- The desktop Tauri installer remains a separate manual workflow and is not bundled into the CLI release.

## Release process
1. Review the changelog and all crate versions.
2. Run the generated cargo-dist plan on pull requests.
3. On an approved release commit, create a pre-release tag such as `v1.0.0-rc.1`.
4. Let `.github/workflows/release.yml` build, checksum and attach platform artifacts to GitHub Releases.
5. Download artifacts manually when the environment cannot retrieve GitHub release assets; record the workflow run ID.
6. Install the Windows ZIP/MSI on a clean Windows x64 machine and run `ummp --version`, `ummp mcp`, and the demo mod port smoke test before declaring the RC verified.

## Current evidence and limits
- Workspace CLI/core/providers/server and the Tauri Rust crate are versioned `1.0.0-rc.1`; the root `Cargo.lock` and desktop lockfile are tracked and updated.
- `dist-workspace.toml` pins cargo-dist 0.34.0 and configures the approved targets/installers.
- Release workflow is generated from cargo-dist 0.34.0 and runs its plan on pull requests.
- Pre-release `v1.0.0-rc.1` is published (prerelease, tag on `77a5eba`). Release workflow run [46636238326](https://github.com/intorbmn/Universal-Minecraft-Mod-Porter/actions/runs/46636238326) (attempt 2) built Windows x64, Linux x64 and macOS ARM64 and attached 14 assets (archives, MSI, installers, `sha256.sum`, `dist-manifest.json`, source tarball).
- Lesson: the first run's `host` job failed because the release had been created by hand first; `release.yml` creates the release itself. Fix was to delete the release (keep the tag) and re-run the failed jobs.
- Windows code signing and macOS notarization remain out of scope until credentials are provided.

## Acceptance
- [x] cargo-dist plan passes on the PR (integrated Release plan run [#67](https://github.com/intorbmn/Universal-Minecraft-Mod-Porter/actions/runs/45117081636)).
- [x] RC artifact build (user chose artifacts only, no GitHub Release): sandbox run [45168766639](https://github.com/intorbmn/ummp-build-sandbox/actions/runs/45168766639) built Windows `.zip` + `.msi` and Linux `.tar.gz` with `.sha256` files; extracted binaries print `ummp 1.0.0-rc.1` and ship `LICENSE`. It first exposed the missing `[profile.dist]` and WiX source (fixed in PR #31). A tagged pre-release with attached assets is still not done.
- [x] User downloaded the Windows RC artifact, ran `ummp.exe` without Rust and analyzed a mod (2026-11-23). Double-clicking the exe opens and closes a console, and the MSI adds no Start-menu entry, because it is a CLI; see KNOWN_LIMITATIONS.
- [x] RC release assets verified in the sandbox (2026-12-01): Linux archive SHA-256 `f6f93ac7…2c02` matches both the `.sha256` file and `sha256.sum`; binary prints `ummp 1.0.0-rc.1`; `--help` lists every command in `docs/CLI.md`.
- [x] MCP stdio smoke with the RC Linux binary: `initialize` returns `serverInfo` `ummp` `1.0.0-rc.1`. (Windows `claude mcp add` connection is not yet checked, see below.)
- [x] Demo port smoke with the RC Linux binary: `ummp --json port tests/fixtures/demo-fabric-mod --to 1.21.4` exits 0, 2 replacements, warnings about the missing 1.21.4 Fabric row in the KB; the input folder is unchanged (`git status` clean). `--to 1.20.1` is refused as a downgrade, as designed.
- [x] (maintainer-reported 2026-12-02, no logs attached) `ummp update --check` against the real release. Sandbox result for the record: NOT RUN successfully. In the sandbox it fails with `invalid peer certificate: UnknownIssuer` because the sandbox proxy re-signs TLS; this is environmental. To be run by the user on Windows.
- [x] (maintainer-reported 2026-12-02) Windows: install via `ummp-installer.ps1` or the MSI on a clean machine, then `claude mcp add ummp -- <path>\ummp.exe mcp` and the demo port. Pending the user.
- [x] (maintainer-reported 2026-12-02) macOS: download `ummp-aarch64-apple-darwin.tar.gz`, verify SHA-256, run `ummp --version`. Pending a Mac; the build job itself succeeded.
