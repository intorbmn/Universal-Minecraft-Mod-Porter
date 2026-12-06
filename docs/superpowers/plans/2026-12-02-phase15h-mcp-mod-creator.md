# Phase 15.H MCP Mod Creator Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Claude Code and Codex create and extend mods through UMMP's MCP server, guided by version-exact knowledge guides.

**Architecture:** Core gains `feature::guide::mod_guide` (hand-written loader guides + era parts rendered from the CI-verified templates), a templates view and dry-run previews; `server/src/mcp.rs` adds five tools that only call `AppServices`; docs for both clients.

**Tech Stack:** Rust, rmcp (existing), serde_json.

**Spec:** `docs/superpowers/specs/2026-12-02-phase15h-mcp-mod-creator-design.md`

## Global Constraints
- Every MCP path inside `allowed_roots` (`resolve_allowed_path`); writes only with `approve=true`; all writes via `AppServices` → `MigrationEngine`.
- Synthetic names in guides and fixtures; no Mojang code.
- Four CI commands pass before every commit (`RUSTUP_TOOLCHAIN=stable`).

## Review Focus
1. `ummp_create_mod` / `ummp_feature` with `approve` missing or false: nothing written. → Task 3 test.
2. Output or project outside `allowed_roots` (including `..`): refused. → Task 3 test.
3. `props` JSON with nested objects, nulls or wrong types: clear error, no panic. → Task 2 test.
4. Guide for an unsupported loader/version: clear error naming the supported range. → Task 1 test.
5. Guide example drifting from what CI builds: impossible by construction (rendered). → Task 1 test.

### Task 1: Knowledge guides
**Files:** `core/features/guides/{common,forge,neoforge,fabric}.md`, `core/src/feature/guide.rs`, test `core/tests/feature_guide.rs`.
**Produces:** `pub fn mod_guide(loader: ModLoader, mc: &str) -> Result<String, FeatureError>`.
- [ ] Tests `guide_matches_rendered_example_per_era` (Java version from the skeleton era, the rendered example `Content` class verbatim, the recipe/loot folder for that version), `guide_refuses_unsupported_versions`.
- [ ] RED → implement → GREEN; commit `feat(feature): knowledge guides for agents`.

### Task 2: Templates view and previews
**Files:** `core/src/feature/mod.rs` (`property_specs()`, `props_from_json`), `core/src/app/mod.rs` (`ModTemplatesView`, `AppServices::mod_templates`, `FeatureRequest.dry_run`, `AppServices::create_mod_preview`), tests in `core/tests/feature_apply.rs`.
- [ ] Tests `dry_run_writes_nothing_and_lists_files`, `create_preview_writes_nothing`, `templates_view_lists_eras_and_properties`, `props_from_json_types_and_errors`.
- [ ] RED → implement → GREEN; commit `feat(app): mod templates view and previews`.

### Task 3: MCP tools
**Files:** `server/src/mcp.rs`, `docs/MCP.md`, test `cli/tests/mcp_mod_creator.rs`.
- [ ] Test `mcp_creates_and_extends_a_mod`: templates, guide, create without approve (no files) then with approve (manifest exists), outside roots refused, feature preview then approve, features list.
- [ ] RED → implement → GREEN; commit `feat(mcp): mod creator tools`.

### Task 4: Agent docs, ADR and status
**Files:** `docs/agents/claude-code.md`, `docs/agents/codex.md`, `docs/SUMMARY.md`, `docs/decisions/0028-mcp-mod-creator.md`, decisions README, `CLAUDE.md` (next 0029), `PROJECT_STATUS.md`, phase file, `CHANGELOG.md`, `KNOWN_LIMITATIONS.md`, `USER_GUIDE.md`/`.vi.md`.
- [ ] `cargo test --all` (docs_book) → PASS; commit `docs: Phase 15.H`.
