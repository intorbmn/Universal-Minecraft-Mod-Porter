# Community rules and recipes

Two kinds of shareable files, both TOML, both checked by `ummp` before they are used. Decision
record: [ADR 0023](decisions/0023-community-rules-and-recipes.md). Community data is released
under CC0; the code stays Apache-2.0.

## Rule files

A folder of `*.toml` files. Each file starts with `schema = 1`.

```toml
schema = 1

[[mapping]]
version = "1.21"          # the Minecraft version that introduced the rename
loader = "fabric"
from_api = "DemoWidget"
to_api = "DemoGadget"
kind = "rename"           # optional, default "rename"
source = "community"      # optional, default "community"
confidence = 0.9          # optional, 0.0 to 1.0, default 0.8

[[compatibility]]         # optional rows: which loader version fits which Minecraft version
minecraft_version = "1.21"
loader = "fabric"
loader_version = "0.16.0"
status = "supported"
notes = "optional"

[[case]]                  # every [[mapping]] needs one
rule = "DemoWidget"       # the from_api it covers
input = "class A { DemoWidget w; }"
expected = "class A { DemoGadget w; }"
# version = "1.21"        # optional: pick one row when from_api appears for several versions
# loader = "fabric"
```

### Check a folder

```sh
ummp kb validate rules/                 # format, duplicates, conflicts, and every case is run
ummp kb validate rules/ --kb my.sqlite  # also compare with your knowledge base
```

Exit code 0 when clean, 5 when there are errors. Errors are printed as `file:line: message`:

- the `schema` is missing or not 1;
- a key is not recognised (typos are errors, not ignored);
- a mapping has no `[[case]]`, or a case names a rule that does not exist;
- a case fails: the output of the real renamer differs from `expected`;
- two rows disagree, or a row is already in your knowledge base.

A warning (not an error) is printed when a case uses real-looking game names
(`net.minecraft.` or `com.mojang.`). They are allowed in community data. Do not copy them into
this repository's tests; those use synthetic names such as `DemoWidget -> DemoGadget`.

### Import into your knowledge base

```sh
ummp kb import rules/ --kb my.sqlite
```

Shows how many rows will be added and asks `Import these rules? [y/N]`. Without a terminal it
refuses unless you pass `--yes`. Nothing is written if validation finds errors, even with
`--yes`. Imported mappings keep `source = "community"`.

## Recipes

A recipe is a rule file plus the options of one migration. Save it as
`<data dir>/recipes/<name>.toml` (or keep it anywhere and pass the path).

```toml
schema = 1
name = "demo-fabric-1-21-4"       # lowercase letters, digits and "-" only
description = "Demo recipe"
from = "1.21.1"                   # optional
to = "1.21.4"                     # required
loader = "fabric"                 # optional target loader
min_confidence = 0.7              # optional

[[mapping]]
# ... same rows as a rule file, with their [[case]] rows
```

```sh
ummp recipe list                       # recipes in the data directory (or --dir)
ummp recipe validate demo-fabric-1-21-4
ummp port ./my-mod --recipe demo-fabric-1-21-4
```

`port --recipe` uses the recipe's `to`, `from`, `loader` and `min_confidence` for anything you
did not pass as a flag (flags win). Its rules are added to a copy of the knowledge base for that
run only; your knowledge base file is not changed. A recipe that fails its own cases is refused
before anything is copied.

## Nightly regression cases

A scheduled workflow (`.github/workflows/community-regression.yml`, not a required PR check)
ports every case and compares the outcome with what the case expects. Cases are one per line in
`cases/cases.txt` of the community repository (the fixture sources use
`tests/fixtures/regression/cases.txt`):

```text
# name | input (relative to the cases folder) | ummp port arguments | expect (ok|refuse)
demo-widget-to-1.21.4 | demo-widget | --to 1.21.4 | ok
```

`ok` means `ummp port` exits 0; `refuse` means it exits 1 to 5 (a clean refusal). Run locally with
`scripts/community-regression.sh <ummp> <cases.txt> <base-dir> <summary.md> [failures.txt]`.
The workflow opens or updates a tracking issue only when the repository variable
`UMMP_REGRESSION_ISSUE` is `true`, and reads the community repository only when
`UMMP_KNOWLEDGE_REPO` is set.

## Limits

Files over 1 MiB are refused; a folder is limited to 10,000 files; symlinks inside a rule folder
are skipped. See `docs/KNOWN_LIMITATIONS.md` for what is not importable yet.
