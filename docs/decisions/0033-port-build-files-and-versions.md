# ADR 0033: Port build files from skeletons, versions from the lookup

- Status: Accepted
- Date: 2026-12-11
- Phase: 15 (follow-up to the conversion tests on real mods)

## Context
Converting a mod to another loader replaces its build files from `loader_templates.toml`,
which had rows only for NeoForge and Fabric 1.21.1. Every other target (all Forge targets,
NeoForge 1.21.4, ...) kept the old loader's build with a "convert by hand" note. Separately,
`port` took loader versions only from the knowledge base, so an empty KB left
`loader_version` and `fabric_version` for the user, while `ummp new` already knew them from
its online lookup and its bundled table.

## Decision
- When no template row matches, the build files come from the `ummp new` skeleton of the era
  that covers the target (ADR 0026/0032). The template rows stay and win: they are pinned to
  the official MDKs. Old dependencies are carried as commented lines in an extra
  `dependencies` block, as with the template rows.
- Target versions, first match wins: online lookup (CLI, unless `--offline`), the KB
  compatibility table, the bundled `skeletons/versions.toml`. `DescriptorTarget` gains
  `api_version` (Fabric API), used for `fabric_version`/`fabric_api_version`.
- A version nobody knows is written as `UNSET` and reported as a manual step, so the build
  fails loudly instead of resolving a wrong version.
- The lookup is injected (`AppServices::set_loader_lookup`, `PortOptions::lookup`) because
  `providers` depends on `core`. The desktop app, the REST/MCP server and modpack ports do
  not set it and use the offline sources.

## Consequences
- Fabric -> Forge and NeoForge -> Forge conversions now get a Forge build.
- Descriptors declare the known loader version (`>=0.16.5`, `[21.1.77,)`) instead of "any".
- Skeletons use Mojang mappings; a Fabric mod that keeps Yarn names needs its mappings line
  changed by hand (Yarn sources are only converted when they stay on Fabric, where the build
  is not replaced).
