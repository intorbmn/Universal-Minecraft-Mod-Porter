# Phase 15.H — Create mods from Claude Code and Codex: design

Date: 2026-12-02. Status: decided by the implementer under the user's delegation ("làm theo
ý bạn"; ask only when a test or an undecidable choice needs the user).

## Intent
A user asks Claude Code or Codex to make a mod. The agent creates it through UMMP's MCP
server instead of writing a project from scratch: a verified skeleton (15.A), verified
feature templates (15.B), and a knowledge guide for the exact loader and version, so the
agent's own code follows the APIs that actually compile there.

Goals: MCP tools for templates, guide, create, feature list/change; approval gates like
`ummp_port`; client docs for Claude Code and Codex. Non-goals: a new build tool (the existing
`ummp_build` builds any project; 15.D adds the in-app build), AI-written features (15.F).

## Decisions
1. **Tools** (all paths inside `allowed_roots`, all work via `AppServices`):
   - `ummp_mod_templates()` — read-only: skeleton eras (loader, from, Java), feature eras,
     every feature kind with its properties (type, bounds, default).
   - `ummp_mod_guide(loader, minecraft)` — read-only Markdown guide (see 2).
   - `ummp_create_mod(loader, minecraft, mod_id, name, package, output, offline?, approve)` —
     `approve=false` validates and returns what would be created, writes nothing;
     `approve=true` creates it (same as `ummp new`). `output` is required.
   - `ummp_features(project)` — read-only feature list with defaults.
   - `ummp_feature(project, action, kind, id, props?, force?, approve)` — `action` is add, set
     or remove; `props` is a JSON object (`{"stack_size": 16}`). `approve=false` returns the
     files that would be written or deleted; `approve=true` applies.
2. **Knowledge guides are assembled, not hand-copied per version.** `core/features/guides/`
   holds `common.md` (workflow and rules for agents) and one file per loader (registration,
   events, resources, build, pitfalls). `feature::guide::mod_guide(loader, mc)` adds the
   era-specific part generated from the same data CI builds: Java version, the data-folder
   layout for that version, and an example `Content` class and resource files rendered from
   a synthetic manifest. The examples therefore always match what compiles.
3. **Preview without writing:** `AppServices::feature_apply` gains a `dry_run` flag that
   returns the planned writes and deletes without applying; `create_mod` preview validates
   the spec and lists the files from the bundled versions (no network), touching nothing.
4. **Client docs:** `docs/agents/claude-code.md`, `docs/agents/codex.md` (MCP setup, example
   prompts, what the user approves), linked from `docs/MCP.md` and the book.

## Verification
- MCP stdio test: templates list, guide per loader, create gate (no files without approve,
  project with `ummp-mod.toml` with approve, refused outside roots), feature gate (preview
  writes nothing, approve writes), feature list.
- Guide test per feature era: contains the Java version, the rendered example content class
  verbatim, and the data layout paths for that version; unsupported versions refused.
- Manual (user): from Claude Code and Codex, create and build a small mod.
