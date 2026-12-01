# Phase 14 — Community & Ecosystem

**Status: IN_PROGRESS.** 14.A–14.F are merged (PR #34, #40, #41). 14.G and 14.H are implemented on
branch `phase-14gh-regression-docs` and wait for the maintainer's review.
Guide: `docs/guides/phase-14-community.md`.

## Decisions by the maintainer (2026-11-27)

| Question | Answer |
|---|---|
| Community data license | **CC0** (code stays Apache-2.0, ADR 0018) |
| Where the community KB lives | separate public repository `ummp-knowledge`, created only after the maintainer agrees |
| Who reviews contributions | the maintainer, with UMMP's automatic validation; no automatic merges |
| Documentation website | mdBook built from `docs/`, published with GitHub Pages |
| Protocol types in the SDK | two definitions plus golden JSON (ADR 0022) |

Phase 13 is COMPLETED (2026-12-02): `v1.0.0-rc.1` is published, so 14.E (plugin install from
release assets) and 14.G (nightly regression runs) are no longer blocked.

## Pull request plan

| PR | Milestones | State |
|---|---|---|
| 1 | 14.A contributor docs, 14.B plugin SDK | implemented, awaiting review |
| 2 | 14.C knowledge base, 14.D recipes | implemented, awaiting review (branch `phase-14cd-rules-recipes`, stacked on PR #35) |
| 3 | 14.E plugin index, 14.F issue reporting merged (PR #41) |
| 4 | 14.G community regression, 14.H docs website | implemented, awaiting review (branch `phase-14gh-regression-docs`) |

## 14.A Contributor docs

Delivered: `CONTRIBUTING.md` (setup, the four commands, TDD and mutation rule, real-format
fixtures, synthetic names, ADR process, PR flow), `.github/PULL_REQUEST_TEMPLATE.md`, issue forms
(bug, port request, rule contribution with a CC0 consent box) and `CODE_OF_CONDUCT.md`
(Contributor Covenant 2.1 by reference). The old `CONTRIBUTING.md` had a wrong repository URL and
a false line-limit rule; both are gone.

Verification: the commands written in the tutorial were run (see 14.B). Clean-clone review
(2026-11-27, done by the same agent that wrote the file, so not independent): a fresh `git clone`
of the branch from GitHub, then `cargo build --all` (1m18s), `cargo fmt --all -- --check`, the SDK
and template tests and `core/tests/plugin_template.rs` all passed exactly as `CONTRIBUTING.md`
says. An independent follow-through by the maintainer is still wanted.

## 14.B Plugin SDK

Delivered: crate `plugin-sdk/` (`ummp-plugin-sdk`), template `templates/plugin/` (`demo-renamer`),
golden files in `tests/fixtures/golden/plugin-protocol/`, host request builders in
`core/src/plugins.rs`, rewritten `docs/PLUGIN_SDK.md` (folds in the adapter notes; `ADAPTER_SDK.md`
is now a pointer), ADR 0022.

### Evidence

| Test | Result |
|---|---|
| `ummp-plugin-sdk` suite (7 tests, `plugin-sdk/tests/protocol.rs`) | pass |
| core `plugins::tests::core_requests_match_golden_protocol_files`, `core_parses_golden_plugin_responses` | pass |
| ★ `core/tests/plugin_template.rs` builds the template, `PluginManager::check`, applies its edit through `MigrationEngine`, rolls back | pass |
| template unit tests (3) | pass |

### Mutation checks (each test went red, then the source was restored)

| Mutation | Test that failed |
|---|---|
| SDK `Hello.ummp_api` renamed to `api` | `sdk_responses_equal_golden_core_responses` |
| core `edits_request` key `target` renamed to `targets` | `core_requests_match_golden_protocol_files` |
| template `TO` changed to another name | `template_plugin_passes_check_and_its_edit_is_applied_by_the_engine` (left/right mismatch) |
| template `id` differs from the manifest name | same test: "hello id does not match manifest name" |

## 14.C Community knowledge base

Delivered: `core/src/rulefile.rs` (parse, validate, plan/apply import), `ummp kb validate|import`
(`cli/src/community.rs`), `docs/COMMUNITY_RULES.md`, ADR 0023. Rule files are TOML with
`schema = 1` and the same rows as `knowledge::Mapping`/`Compatibility`; each mapping needs a
`[[case]]` that is run with the real `TokenRenameTransformer`.

Changed from the guide: no deny-list *error* for real names (the community KB is meant to hold
them), only a warning; `kb import` takes a folder, not a URL (needs 14.E's download rules);
`[[replacement]]`/`[[config_rule]]` are not importable yet. See KNOWN_LIMITATIONS.

## 14.D Recipes

Delivered: `core/src/recipe.rs` (`PortRecipe`), `ummp recipe list|validate`,
`ummp port --recipe <name|file>`, `PortRequest.recipe`, `KnowledgeBase::duplicate_in_memory`
(rusqlite `backup` feature). Recipe options fill the flags the user did not give; its rules go to
an in-memory copy of the KB, so a port never writes the user's KB file.

### Evidence

| Test | Result |
|---|---|
| `rulefile` unit tests (14, incl. ★ `validate_rejects_rule_without_case`, ★ `validate_runs_cases_and_reports_failure_with_file_line`, `schema_version_mismatch_is_refused`) | pass |
| `recipe` unit tests (6) | pass |
| core `app` ★ `port_with_recipe_applies_its_rules_and_refuses_an_invalid_recipe` | pass |
| `cli/tests/community_cli.rs` (7, incl. `import_requires_confirmation`) | pass |

### Mutation checks (each test went red, then the source was restored)

| Mutation | Test that failed |
|---|---|
| coverage check (`no [[case]]`) disabled | `validate_rejects_rule_without_case`, `plan_import_refuses_an_invalid_directory` |
| case result ignored (`if true \|\| out == expected`) | `validate_runs_cases_and_reports_failure_with_file_line` |
| schema check accepts any integer | `schema_version_mismatch_is_refused` |
| `plan_import` no longer refuses invalid folders | `plan_import_refuses_an_invalid_directory` |
| built-in conflict check disabled | `rule_that_conflicts_with_the_built_in_kb_is_an_error` |
| port job drops the recipe overlay | `port_with_recipe_applies_its_rules_...` |
| port job skips `validate_recipe` | same test (invalid recipe accepted) |
| `kb import` skips the confirmation | `import_requires_confirmation` |
| CLI ignores the recipe's `to` | `recipes_are_listed_validated_and_used_by_port` (first attempt survived: the test did not check the target version; it now asserts `minecraft_version=1.21.4`) |
| CLI does not pass the recipe to the job | `recipes_are_listed_validated_and_used_by_port`, `a_recipe_without_a_case_is_refused_...` |

Process note: `rulefile.rs` was written together with its tests, not test-first; the mutation
table above is the evidence that the tests can fail.

## 14.E Plugin index

Delivered: `core/src/plugin_index.rs` (parse, search, `prepare_install`), `providers/src/download.rs`
(`fetch_limited`), `ummp plugins search|install`, `docs/PLUGIN_INDEX.md`, ADR 0024.

### Evidence

| Test | Result |
|---|---|
| `plugin_index` unit tests (7, incl. ★ `hash_mismatch_is_refused`, ★ `incompatible_api_is_refused`, `archive_paths_cannot_escape`, `apply_writes_the_plugin_once_and_keeps_the_exec_bit`) | pass |
| `providers` `fetch_limited` (1: body over the cap is an error) | pass |
| `cli/tests/ecosystem_cli.rs` against a loopback HTTP server: `search_finds_a_plugin_by_description`, ★ `install_requires_confirmation`, `install_with_yes_installs_and_the_plugin_is_listed`, ★ `hash_mismatch_is_refused_even_with_yes`, ★ `incompatible_api_is_refused_before_download` | pass |

## 14.F Issue reporting

Delivered: `core/src/issue_report.rs` (`redact`, `build_report`, `issue_url`, `Opener`,
`send_report`), `ummp report-issue`, ADR 0025.

### Evidence

| Test | Result |
|---|---|
| `issue_report` unit tests (6, incl. ★ `redaction_removes_tokens_and_home_paths`, ★ `nothing_is_sent_without_confirmation`) | pass |
| CLI `report_issue_dry_run_prints_a_redacted_report_and_sends_nothing`, ★ `report_issue_without_a_terminal_sends_nothing` (fake `gh`/`xdg-open` marker scripts) | pass |

Full run on the branch: `cargo fmt --check` clean, `cargo build --all` OK, clippy `-D warnings`
clean, `cargo test --all` 438 passed, 0 failed.

### Mutation checks (each went red, then the source was restored)

| Mutation | Result |
|---|---|
| M1 hash check off (core) | red |
| M2 manifest API check off (core) | red |
| M3 `Component::Normal` check off | survives: `enclosed_name()` still guards (equivalent mutant, defence in depth) |
| M4 token scan off (redaction) | red |
| M5 named-value redaction off | red |
| M6 report confirmation skipped | red |
| M7 home-path anonymizing off | red |
| C1 install confirmation skipped (CLI) | red |
| C2 API checked only after download | red |
| C3 no-terminal refusal removed | red |
| C4 hash check off (seen from the CLI) | red |
| C5 hash/API failures lose the `Refused` exit code | red |

Process note: the mutation runner scripts were throwaway and are not in the repo.

## 14.G Community regression

Delivered: `scripts/community-regression.sh` (cases file `name | input | args | ok/refuse`, Markdown
summary, failures list), `tests/fixtures/regression/cases.txt` (3 fixture cases),
`.github/workflows/community-regression.yml` (nightly + manual; optional community repository via
`UMMP_KNOWLEDGE_REPO`; optional tracking issue via `UMMP_REGRESSION_ISSUE`; not a required check).
Builds on GitHub runners are not part of it (KNOWN_LIMITATIONS).

| Test (`cli/tests/regression_script.rs`) | Result |
|---|---|
| `the_shipped_fixture_cases_all_match` | pass |
| ★ `a_case_whose_outcome_changed_is_reported_and_fails_the_run` | pass |
| ★ `a_case_expected_to_be_refused_but_that_succeeds_is_flagged` | pass |

Mutation checks (all red, script restored): G1 `ok` accepts any exit code; G2 `refuse` accepts
exit 0; G3 the run never fails; G4 failing case names are not recorded.

## 14.H Documentation website

Delivered: `docs/SUMMARY.md`, `docs/index.md`, `book/book.toml` (mdBook, `src = ../docs`),
`.github/workflows/docs.yml` (builds on pull requests, publishes to GitHub Pages from master),
`core/tests/docs_book.rs`. One in-book link was fixed (`ROADMAP.md` -> `drafts/`).

| Test (`core/tests/docs_book.rs`) | Result |
|---|---|
| `every_page_in_the_summary_exists` | pass |
| ★ `every_decision_record_is_listed` | pass |
| ★ `links_between_pages_resolve_to_pages_in_the_book` | pass |

Mutation checks (all red, files restored): D1 an ADR dropped from the summary; D2 the summary
lists a missing page; D3 a page links to a page outside the book. `mdbook build` itself was not run
locally (a downloaded binary was not executed); CI builds the book.

## CI finding

The first CI run of PR #34 failed in `cargo deny check` (`bans`: wildcard dependency for
`ummp-plugin-template`, because its path dependency on the SDK had no `version`). Fixed by adding
`version = "1.0.0-rc.1"`, the same pattern `cli/Cargo.toml` uses for `ummp-core`. Lesson: new
workspace crates need versioned path dependencies; `cargo deny` is not installed in the sandbox,
so only CI catches this.

## Open items

- Clean-clone review of `CONTRIBUTING.md` (14.A) and the maintainer's review of all user-facing
  text (definition of done).
- The `ummp-knowledge` repository (default plugin index) is created only after the maintainer agrees.

## Completion (2026-12-02)
| Done criterion | Evidence |
|---|---|
| Contributor follows `CONTRIBUTING.md` from a clean clone | Fresh clone of `0b7e22c`: `cargo build --all`, `cargo test --all` (444 passed), clippy `-D warnings`, fmt check all pass |
| Template plugin works end to end | `core/tests/plugin_template.rs` in CI |
| `ummp kb validate` guards the community repo | **Deferred by the user**: no separate community repository for now; the command and its tests exist, the guard is added when the repository is created (BACKLOG) |
| Book is published | GitHub Pages enabled by the user; Documentation site run [46757828907](https://github.com/intorbmn/Universal-Minecraft-Mod-Porter/actions/runs/46757828907) deployed https://intorbmn.github.io/Universal-Minecraft-Mod-Porter/ (the first deploy failed with `Not Found` before Pages was enabled) |
| User reviewed user-facing text | User decision: publish `CONTRIBUTING.md`, the documentation site and the CLI messages for users to read |
