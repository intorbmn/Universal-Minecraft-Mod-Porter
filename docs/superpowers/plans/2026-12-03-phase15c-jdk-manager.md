# Phase 15.C JDK Manager Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** UMMP finds, lists, adds and hides JDKs and names the JDK to install for a Minecraft version, without downloading or deleting anything.
**Spec:** `docs/superpowers/specs/2026-12-03-phase15c-jdk-manager-design.md`

## Global Constraints
- No process spawn for detection; no download, install or delete. Remove only edits `jdks.json`.
- Exact major match for builds. Hint: Eclipse Temurin, `https://adoptium.net/temurin/releases/?version=<major>`.

## Review Focus
1. A folder that is a JRE (no `javac`) or not Java at all → refused with a clear reason. → Task 1.
2. `JAVA_HOME`/`PATH` pointing at a symlink or a `bin` folder → resolved to the JDK folder once. → Task 1.
3. Remove of a detected JDK hides it but never touches files. → Task 2.
4. Corrupt `jdks.json` → clear error, not a panic. → Task 2.

### Task 1: core `jdk` module — `inspect`, `detect(&DetectEnv)`, `majors()` table, `hint(major)`; tests `core/tests/jdk.rs`.
### Task 2: `AppServices::{jdk_list_in, jdk_list, jdk_add, jdk_remove, jdk_for_in, jdk_for}` with `jdks.json`; tests.
### Task 3: CLI `ummp jdk list|add|remove|which`; `cli/tests/jdk_cli.rs`; docs/CLI.md.
### Task 4: Tauri commands + Settings JDK section + i18n + Vitest; NSIS installer hook.
### Task 5: ADR 0029, status, phase file, changelog, limitations, user guides.
