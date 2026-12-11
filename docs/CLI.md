# CLI contract

UMMP's CLI is intended for interactive use, scripts and CI. The contract is versioned so
external callers can detect incompatible output changes.

## MCP server (Phase 12.C)

Start the stdio MCP server for a compatible assistant with `ummp mcp`. The process uses the same `ummp.toml` and `allowed_roots` boundary as REST; stdout is protocol-only. Configure the MCP client to launch `ummp` with `mcp` as its argument. Porting is plan-only unless `approve=true`, rollback requires `confirm=true`, and local builds require Low risk. See [MCP.md](MCP.md) for tools, resource URI and client configuration. The long-running server cannot be combined with `--json`.

## Local REST API (Phase 12.B)

Start the localhost API with `ummp serve --port 7432`. The bearer token is printed once and stored in the shared data directory as `server-token`. See [API.md](API.md) for routes, authentication, path rules and remote-bind acknowledgement.

```sh
ummp serve
# Only when intentionally exposing a non-loopback interface:
ummp serve --listen 0.0.0.0 --i-understand-remote
```

## Shell completions

Generate a completion script and install it using your shell's normal completion mechanism:

```sh
ummp completions bash
ummp completions zsh
ummp completions fish
ummp completions powershell
```

## Configuration

Configuration is loaded in this order:

1. `--config PATH`, when explicitly supplied (a missing or invalid file is an error).
2. `./ummp.toml` in the current working directory.
3. `<data_dir>/ummp.toml` in UMMP's shared per-user data directory.
4. Built-in defaults.

The shared data directory can be overridden with `UMMP_DATA_DIR`. Otherwise it is:

- Windows: `%APPDATA%/io.github.intorbmn.ummp`
- macOS: `~/Library/Application Support/io.github.intorbmn.ummp`
- Linux: `$XDG_DATA_HOME/io.github.intorbmn.ummp`, or `~/.local/share/io.github.intorbmn.ummp`

Example:

```toml
output_root = "D:/Minecraft/ported"
kb = "D:/Minecraft/mappings.db"
sandbox_repo = "your-name/ummp-build-sandbox"
ai_provider = "anthropic"
openai_base_url = "http://localhost:11434/v1"
allowed_roots = ["D:/Minecraft/mods", "D:/Minecraft/projects"]
check_updates = true
```

Precedence is CLI flag > `UMMP_*` environment variable > TOML > built-in default.
Supported variables are `UMMP_OUTPUT_ROOT`, `UMMP_KB`, `UMMP_BUILD_REPO`,
`UMMP_AI_PROVIDER`, `UMMP_OPENAI_BASE_URL`, and `UMMP_CHECK_UPDATES`. The optional `allowed_roots` list controls the REST API's filesystem boundary; if omitted, only the user's home directory is allowed. The previous
`UMMP_OUTPUT_DIR` and `UMMP_PROVIDER` names remain accepted for compatibility.

API keys and other secrets are not valid TOML fields. Configure them with
`ummp ai-key set`, never in `ummp.toml`.

## Crash recovery (Phase 13.E)

`ummp migrate --apply` prints a `session: <UUID>` line before it changes any file. If the
process is killed or the machine loses power, restore the pre-transform checkpoint:

```sh
ummp recover ./path/to/mod --session <session-uuid> [--snapshots <dir>]
```

Recovery is rollback-only (the edit plan is not durable, so UMMP never continues a half-done
migration). The same command marks the interrupted job `Failed` with
`interrupted (app closed)`.

## Plugins (Phase 12.E)

```sh
ummp plugins list           # plugins installed in the UMMP data directory
ummp plugins check <dir>    # validate manifest, executable and the hello handshake
ummp plugins search <query> [--index <url|file>]   # search the plugin index (Phase 14.E)
ummp plugins install <name> [--index <url|file>] [--yes]
```

Plugins run as separate processes with the user's permissions; they are not OS-sandboxed.
See [PLUGIN_PROTOCOL.md](PLUGIN_PROTOCOL.md).

`install` shows name, version, source and hash, then asks. It checks the API version, downloads at
most 64 MiB, compares SHA-256 with the index, validates the archive and the manifest, and copies
into `<data>/plugins/<name>`. Nothing runs during install. `--yes` skips only the question;
without a terminal and without `--yes` it refuses (exit 5). Exit 2: hash or API mismatch, already
installed, or declined. The default index is `UMMP_PLUGIN_INDEX` or the `ummp-knowledge`
repository. Format and trust model: [PLUGIN_INDEX.md](PLUGIN_INDEX.md), ADR 0024.

## Report a problem (Phase 14.F)

```sh
ummp report-issue --dry-run [--report r.md] [--log ummp.log] [--command "ummp port ..."]
ummp report-issue [--gh] ...   # shows the text, asks, then opens the browser (or `gh issue create`)
```

The report holds the version, OS, the command you give, an optional Markdown file and the last 80
log lines, with home paths and key-like strings removed. UMMP never reads your project or mods.
Nothing is sent without a yes; with no terminal it sends nothing (exit 5). `--dry-run` only prints.
Details: ADR 0025.

## Community rules and recipes (Phase 14.C/14.D)

```sh
ummp kb validate <dir> [--kb <file>]   # check rule files and run every case; exit 5 on errors
ummp kb import <dir> --kb <file>       # show a summary, ask, then add to your knowledge base (--yes for CI)
ummp recipe list [--dir <dir>]         # recipes in the data directory
ummp recipe validate <name|file>       # check a recipe and run its cases
ummp port <input> --recipe <name|file> # recipe fills --to/--from/--loader/--min-confidence; flags win
ummp port <input> --to <mc> --offline  # no online loader/Fabric API version lookup (default: look up, like `ummp new`)
```

`port --to` is optional when a recipe gives `to`. Formats and rules: [COMMUNITY_RULES.md](COMMUNITY_RULES.md).

## Create a new mod (Phase 15.A)
`ummp new` writes an empty, buildable mod project from a bundled skeleton.
Supported: Forge 1.12.2 and 1.14.4+, Fabric 1.14.4+, NeoForge 1.20.4+.

```sh
ummp new --list
ummp new --loader fabric --mc 1.21.1 --mod-id demo_widget --name "Demo Widget" --package com.example.demowidget
```
- Loader versions come from the official sources (Fabric meta and Maven, Forge promotions,
  NeoForge Maven). With `--offline`, or when they cannot be reached, UMMP uses its bundled
  table and says so on stderr (`version_source` in `--json` is `fallback <date>`).
- `--out` must be missing or empty. The default is `D:\Claude\ummp-mods\<mod>-<mc>-<loader>-<time>`
  on Windows and `~/ummp-mods/...` elsewhere.
- Files are written through the migration engine after a checkpoint, like every other edit.
- Build it with the Java version the command prints: `sh gradlew build` (Windows: `gradlew.bat build`).
- Invalid mod ID, package or name exits with code 5 and writes nothing.

## Add features to a mod (Phase 15.B)
`ummp feature` adds, changes and removes features of a mod made by `ummp new`:
`block`, `item`, `recipe`, `creative_tab` and `command`. The list lives in `ummp-mod.toml`
at the project root; UMMP rebuilds the files it generated (the `<Main>Content` class, the
lang file, models, textures, loot tables and recipes) from that list.

```sh
ummp feature add item demo_gem --set rarity=epic --set stack_size=16
ummp feature add block demo_block --set hardness=3 --set light=7 --set requires_tool=true
ummp feature add recipe demo_gem_recipe --set kind=shaped --set pattern=XX,XX \
  --set keys="X=minecraft:dirt" --set result=demo_gem --set count=2
ummp feature add creative_tab demo_tab --set title="Demo Things"
ummp feature add command demo_hello --set reply="Hello!" --set permission=2
ummp feature set item demo_gem --set fire_resistant=true
ummp feature set item demo_gem --unset rarity   # back to the default
ummp feature remove recipe demo_gem_recipe
ummp feature list            # --json for scripts; --project DIR on every subcommand
```

| Feature | Properties (default) |
|---|---|
| block | `name`, `hardness` 0–50 (1.5), `resistance` 0–3600000 (6), `light` 0–15 (0), `requires_tool` (false), `color` placeholder texture (`#8a8a8a`) |
| item | `name`, `stack_size` 1–64, 1–99 from 1.20.5 (64), `durability` 0 = none, > 0 needs stack 1 (0), `rarity` common/uncommon/rare/epic, `fire_resistant` (false), `color` (`#b04040`) |
| recipe | `kind` shaped/shapeless, `pattern` 1–3 rows of the same width, `keys` `X=item;Y=item`, `ingredients` (shapeless, 1–9), `result`, `count` 1–64 (1) |
| creative_tab | `title`, `icon` (first block or item), `items` (all blocks and items of the mod, kept up to date) |
| command | `permission` 0–4 (0), `reply` text up to 256 characters ("Hello!") |

- Item references: `minecraft:<id>`, or a block or item of this mod (`demo_gem` or `demo_widget:demo_gem`). Creative tabs list only this mod's blocks and items.
- Invalid input (also in a hand-edited `ummp-mod.toml`) exits with code 5 and writes nothing.
- A generated file you edited by hand is never overwritten or deleted silently: the command stops and names it; add `--force` to replace it. Your own files are never touched.
- Removing a block or item that a recipe or a tab's explicit `items` list uses is refused until you remove those first. IDs cannot be renamed: remove and add instead.
- Supported: Forge 1.20+, NeoForge 1.20.4+, Fabric 1.20+. Textures are generated single-colour placeholders.

## Java (JDK) for building mods (Phase 15.C)
Each Minecraft version needs one Java version: 8 for 1.12–1.16.5, 16 for 1.17, 17 for
1.18–1.20.4, 21 for 1.20.5–1.21.x, 25 for 26.1 and newer. `ummp jdk` finds the JDKs you have
(`JAVA_HOME`, `PATH`, standard install folders) and never downloads, installs or deletes one.

```sh
ummp jdk list                      # found JDKs, and missing versions with the download link
ummp jdk add "C:/Tools/jdk-21"     # a folder that contains bin and release
ummp jdk remove "C:/Tools/jdk-21"  # only removes it from UMMP's list
ummp jdk which --mc 1.21.1         # the JDK a build of this version would use
```
- A folder without `release` or `bin/javac` (a JRE) is refused with the reason (exit 5).
- UMMP keeps its list in `jdks.json` in its data folder. Removing a detected JDK hides it.
- `UMMP_JDK_ROOTS` (a path list) replaces the standard install folders that are searched.

## Update checks

Run `ummp update --check` to query the latest stable GitHub Release. UMMP prints the release tag and URL but never downloads or installs an update. The check uses the GitHub Releases API and sends no telemetry.

Automatic checks are disabled by default. To opt in, set `check_updates = true` in `ummp.toml` or `UMMP_CHECK_UPDATES=true`. When enabled, UMMP checks at most once per 24 hours and only prints a message when a newer version exists. Network failures are silent for this background check. Disable it with `check_updates = false` or `UMMP_CHECK_UPDATES=false`.

## Exit codes

| Code | Meaning |
|---:|---|
| 0 | Success |
| 1 | General error |
| 2 | Refused by a safety/risk gate |
| 3 | Completed with items left for the user |
| 4 | Build failed |
| 5 | Invalid CLI input |

Help and version output return 0. Invalid command-line syntax returns 5.

## JSON

Use `--json` globally, before or after the subcommand. The envelope is versioned with
`schema: 1`; human-readable command logs are sent to stderr.

```sh
ummp --json scan ./my-mod
ummp analyze ./my-mod --json
```

Every executable subcommand except `completions` returns a versioned success or
error envelope. Command-specific result payloads are:

- `analyze` and `scan`: serializable application views.
- `migrate`: a plan view; with `--apply`, the reviewed plan and completed job result.
- `port` and `build`: application-job results (port can include its optional build result).
- `pack inspect`, `pack migrate`, and `pack export`: structured pack results.
- `ai-assist` and `ai-debug`: AI session reports.
- `ai-key`, `adapters`, `remap-jar`, and `rollback`: command-specific result objects.

Long-running application jobs forward human-readable logs to stderr in JSON mode. Invalid
input and runtime failures use the same versioned error envelope.

```json
{"schema":1,"error":{"kind":"invalid_input","message":"..."}}
```

Shell completion generation cannot be combined with `--json`.

## AI credentials

AI provider keys are shared by the desktop app and CLI through the interim credential
store. Enter a key through hidden terminal input, or pipe one line from stdin:

```sh
ummp ai-key set --provider anthropic
ummp ai-key set --provider openai --base-url http://localhost:11434/v1
printf '%s\n' "$MY_AI_KEY" | ummp ai-key set --provider openai
ummp ai-key status
ummp ai-key status --provider anthropic
ummp ai-key delete --provider openai
ummp ai-key delete
```

A key is never accepted as a command-line argument. Status shows only a masked value and
the credentials path. The full key is not printed. Environment variables
(`ANTHROPIC_API_KEY`, `OPENAI_API_KEY`) override saved credentials and are not copied
into the store. The OpenAI-compatible base URL is saved with the credential and can be
overridden with `--base-url` for an AI command.

The file-backed store is temporary and weaker than an OS keyring: another process running
as the same user can read it. On Unix the file is created with mode `0600`; on Windows it
is kept in the per-user application data directory. Do not place it in a repository or
share it.


### Application-service routing

The `migrate` command uses the application plan view for dry runs and starts an
application migration job only when `--apply` is supplied. The `pack migrate` command
also runs as an application job. Both commands preserve command-level KB/mappings
options; `migrate --snapshots` selects the checkpoint directory used by the job.

JSON results for `migrate` contain the versioned `PlanView`; applied migrations include
the completed job result alongside the reviewed plan. `pack migrate` returns the pack
job result and retains exit code 2 for a High-risk refusal and 3 for manual items.


## GitHub Action (Phase 12.D)

Use the composite action to run UMMP in another repository's workflow:

```yaml
- name: Scan mod
  id: ummp
  uses: intorbmn/Universal-Minecraft-Mod-Porter@master
  with:
    command: scan
    path: ./my-mod
    fail-on-risk: high
```

Supported commands are `analyze`, `scan`, `port` and `build`. The `port`
command also requires `to` and optionally accepts `loader`. Risk policy is
`high` (default), `medium` (fail on Medium or High), or `none`. For commands
other than `scan`, the action runs a risk scan first and skips the requested command
when the selected threshold is reached.

The action exposes `steps.ummp.outputs.exit-code` and
`steps.ummp.outputs.report-path`. It writes a concise entry to
`$GITHUB_STEP_SUMMARY` and uploads the result/report directory as an artifact.
Pin the action to a reviewed commit SHA for reproducible workflows.
