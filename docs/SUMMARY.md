# Summary

[UMMP documentation](index.md)

# Use it

- [User guide](USER_GUIDE.md)
- [Hướng dẫn sử dụng (tiếng Việt)](USER_GUIDE.vi.md)
- [Command line](CLI.md)
- [REST API](API.md)
- [MCP server](MCP.md)
  - [Claude Code: make mods](agents/claude-code.md)
  - [Codex: make mods](agents/codex.md)

# Extend it

- [Plugin SDK](PLUGIN_SDK.md)
- [Plugin protocol](PLUGIN_PROTOCOL.md)
- [Plugin index](PLUGIN_INDEX.md)
- [Adapter SDK](ADAPTER_SDK.md)
- [Community rules and recipes](COMMUNITY_RULES.md)

# How it works

- [Architecture (SAD)](SAD.md)
- [Modules](MODULES.md)
- [Migration pipeline](MIGRATION_PIPELINE.md)
- [AI architecture](AI_ARCHITECTURE.md)
- [Database schema](DATABASE_SCHEMA.md)
- [Dependency graph](DEPENDENCY_GRAPH.md)
- [Diagrams](architecture/diagrams.md)
- [Tech stack](TECH_STACK.md)
- [Performance](PERFORMANCE.md)

# Trust and quality

- [Security](SECURITY.md)
- [Testing strategy](TESTING_STRATEGY.md)
- [Fuzzing](FUZZING.md)
- [Risk register](RISK_REGISTER.md)
- [Known limitations](KNOWN_LIMITATIONS.md)

# Project

- [Product requirements](PRD.md)
- [Roadmap](ROADMAP.md)
- [Project status](PROJECT_STATUS.md)
- [Backlog](BACKLOG.md)

# Decisions

- [Decision records](decisions/README.md)
  - [Rust as the primary language](decisions/0001-rust-primary-language.md)
  - [Modular monolith with layered dependencies](decisions/0002-modular-monolith.md)
  - [SQLite for structured knowledge and job state](decisions/0003-sqlite-knowledge-store.md)
  - [Tauri for the desktop UI](decisions/0004-tauri-desktop-ui.md)
  - [AI never writes to a project directly](decisions/0005-ai-write-gate.md)
  - [File-copy snapshots for checkpoint/rollback](decisions/0006-filesystem-snapshot-checkpoints.md)
  - [Token-aware text rewriting for the first source transformer](decisions/0007-token-level-source-transform.md)
  - [Rename simple names after a package path](decisions/0008-rename-after-package-path.md)
  - [Remap class names in-process instead of running an external remapper](decisions/0009-in-process-class-remapping.md)
  - [AI agents return validated search/replace proposals through structured output](decisions/0010-ai-structured-search-replace.md)
  - [Build on disposable GitHub runners by default; gate local builds on a static risk scan](decisions/0011-build-isolation-and-risk-gate.md)
  - [Technology adapters (data rules + trait) and structural loader conversion](decisions/0012-technology-adapters-and-loader-conversion.md)
  - [Pack model, opt-in online index, hashing crates](decisions/0013-modpack-model-online-index-hashing.md)
  - [Desktop application boundary, credential storage, and workflow UI](decisions/0014-desktop-ui-boundary-and-keyring.md)
  - [Interim file-backed AI API key storage](decisions/0015-ai-key-file-storage.md)
  - [Local REST API and async boundary](decisions/0016-local-rest-api.md)
  - [MCP server over stdio](decisions/0017-mcp-stdio-server.md)
  - [Project license — Apache-2.0 core, separate proprietary Pro](decisions/0018-project-license.md)
  - [Out-of-process plugin protocol and trust boundary](decisions/0019-plugin-protocol.md)
  - [SQLite cache for deterministic per-JAR analysis](decisions/0020-sqlite-analysis-cache.md)
  - [Durable pre-transform checkpoint recovery](decisions/0021-crash-recovery-protocol.md)
  - [Plugin SDK crate and golden-file protocol contract](decisions/0022-plugin-sdk-protocol-contract.md)
  - [Community rule files and port recipes](decisions/0023-community-rules-and-recipes.md)
  - [Plugin index and install trust model](decisions/0024-plugin-index-trust-model.md)
  - [Issue reporting and privacy](decisions/0025-report-issue-privacy.md)
  - [Mod skeletons as bundled data](decisions/0026-mod-skeletons.md)
  - [Feature templates and owned generated files](decisions/0027-feature-templates.md)
  - [Mod creation over MCP with generated knowledge guides](decisions/0028-mcp-mod-creator.md)
  - [JDK manager without downloads](decisions/0029-jdk-manager.md)
  - [Mod Creator screen and file editor](decisions/0030-mod-creator-editor.md)
  - [Features written by AI](decisions/0031-ai-written-features.md)
  - [Older Minecraft versions in the Mod Creator](decisions/0032-older-minecraft-versions.md)
  - [Port build files from skeletons, versions from the lookup](decisions/0033-port-build-files-and-versions.md)
