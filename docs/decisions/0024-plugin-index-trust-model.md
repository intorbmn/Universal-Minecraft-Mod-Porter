# ADR 0024: Plugin index and install trust model

**Status:** Accepted
**Date:** 2026-12-02
**Scope:** `core/src/plugin_index.rs`, `providers/src/download.rs`, `ummp plugins search|install`, `docs/PLUGIN_INDEX.md`

## Context

Phase 14.E lets a person find and install a plugin without copying files by hand. A plugin is an
executable that later runs with the user's OS permissions (ADR 0019), so installing one is a
supply-chain decision. The maintainer decided (2026-11-27) that the index lives in the separate
`ummp-knowledge` repository, which does not exist yet, and that a person reviews every entry.

Questions that needed an answer:

1. What does the index promise, and what does it not?
2. What does UMMP check before anything lands on disk, and what does it never do?
3. Who confirms, and what happens with no terminal?

## Decision

1. **Index format.** `plugins.toml`, `schema = 1`, one `[[plugin]]` per release asset with
   `name`, `version`, `repo`, `url`, `sha256`, `ummp_api`, `description`. Unknown keys, duplicate
   names, a malformed `sha256` and any URL that is not `https://` are errors. Plain `http://` is
   accepted only for `127.0.0.1`, `localhost` and `::1`, so tests can use a loopback server.
2. **The hash is the trust anchor.** The index pins the SHA-256 of the exact release asset. UMMP
   downloads at most 64 MiB, hashes the bytes, and refuses on any difference (exit 2). The
   download never reaches the plugin directory before the hash matches.
3. **Check order, cheapest and most decisive first:** `ummp_api` against this build (before any
   download) → size cap → SHA-256 → zip read → the archive's own manifest must match the index
   entry (name, version, API) → the manifest's command must exist in the archive.
4. **Archive limits.** 2,000 entries, 256 MiB unpacked, `enclosed_name` for every entry, symlink
   entries rejected. A path that would leave the plugin directory is an error, not a skip.
5. **Install is a copy, never an execution.** Files are written into a scratch directory next to
   the target and renamed into `<data>/plugins/<name>`; an existing plugin is never overwritten
   (exit 2, "already installed"). The executable bit is kept. Nothing runs during install; the
   first run is `ummp plugins check <name>` or a later job, after the user has seen the result.
6. **Confirmation.** The command prints name, version, source repository, URL, hash and the
   sentence that plugins are not sandboxed, then asks. With no terminal and no `--yes` it refuses
   (exit 5, "nobody to ask"). `--yes` skips only the question: every check above still runs, so a
   hash mismatch is refused even with `--yes`.
7. **Where the code lives.** `core::plugin_index` is pure (parse, search, verify, unpack to a
   plan). `providers` stays the only crate that does HTTP (`fetch_limited`). The CLI wires them.
8. **Default index.** `https://raw.githubusercontent.com/intorbmn/ummp-knowledge/main/plugins.toml`,
   overridable with `--index` or `UMMP_PLUGIN_INDEX`. The default does not resolve until the
   maintainer creates the repository; the error says so.

## Consequences

- A compromised release asset is caught by the hash. A compromised **index** is not: its
  integrity is the integrity of its https origin and of the maintainer's review. Signing the index
  is a backlog item (KNOWN_LIMITATIONS), deliberately not built now.
- A plugin that is installed is still unsandboxed software. The prompt says so every time.
- The `Component::Normal` path re-check in `apply` is redundant with `enclosed_name` (mutation M3
  survives). It stays as defence in depth; a test cannot prove a layer that another layer already
  covers.

## Rejected alternatives

- **Install from any URL.** Removes the review step the maintainer chose.
- **Run `plugins check` automatically after install.** It executes the plugin, which is exactly
  what install must not do before the person decides.
- **Signature verification now.** Needs key management the project does not have; the hash plus a
  reviewed index covers the threat the maintainer named (a swapped release asset).
