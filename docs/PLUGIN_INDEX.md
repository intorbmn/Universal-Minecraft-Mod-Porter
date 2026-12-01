# Plugin index (`plugins.toml`)

The index tells `ummp plugins search` and `ummp plugins install` which plugins exist and which
exact release asset is the real one. The default index is read from
`https://raw.githubusercontent.com/intorbmn/ummp-knowledge/main/plugins.toml` (that repository is
created by the maintainer later; until then use `--index <url|file>` or `UMMP_PLUGIN_INDEX`).
Trust model: [ADR 0024](decisions/0024-plugin-index-trust-model.md).

```toml
schema = 1

[[plugin]]
name        = "demo-gadget"                        # same as the plugin manifest
version     = "0.1.0"                              # same as the plugin manifest
repo        = "https://github.com/example/demo-gadget"
url         = "https://github.com/example/demo-gadget/releases/download/v0.1.0/demo-gadget.zip"
sha256      = "<64 hex characters of the release asset>"
ummp_api    = 1                                    # plugin API version this build must offer
description = "Detects DemoGadget mods"
```

## Rules

- Unknown keys, duplicate names, a `sha256` that is not 64 hex characters, and `url` values that
  are not `https://` are errors. (`http://127.0.0.1`, `localhost` and `[::1]` are allowed so tests
  can serve a file locally.)
- The release asset is a `.zip` with `ummp-plugin.toml` at its root plus the files it names. It must be
  at most 64 MiB, 256 MiB unpacked and 2,000 entries, and may not contain symlinks or paths that
  leave the folder.
- `ummp-plugin.toml` inside the archive must repeat the index entry's name, version and `ummp_api`.

## What install checks, in order

1. `ummp_api` matches this build (before any download).
2. Download size cap, then SHA-256 against the index.
3. Archive structure and manifest match; the manifest's command exists in the archive.
4. You confirm (or pass `--yes`; the checks above still run).

The files are copied to `<data>/plugins/<name>`; an existing plugin is never overwritten. Nothing
in the archive is run during install. Plugins are not sandboxed (see
[SECURITY.md](SECURITY.md)); install only plugins you trust.

## For a plugin author

Build the zip, upload it as a release asset, compute `sha256sum demo-gadget.zip`, and open a
pull request to the index repository with one `[[plugin]]` entry. The maintainer reviews it.
