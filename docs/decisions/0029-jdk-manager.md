# ADR 0029: JDK manager without downloads

- Status: Accepted
- Date: 2026-12-03
- Phase: 15.C

## Context
Each Minecraft version builds with exactly one Java major. Users asked that UMMP never
download or uninstall a JDK, but find the ones they have and name the one to install.

## Decision
- `core::jdk` recognises a JDK folder by its `release` file (`JAVA_VERSION`, `IMPLEMENTOR`)
  plus `bin/java` and `bin/javac`; a JRE is refused. Nothing is executed.
- Detection: `JAVA_HOME`, `java` on `PATH` (symlinks followed to the JDK), standard folders
  per OS and `~/.jdks`; `UMMP_JDK_ROOTS` replaces the standard folders.
- UMMP's own list lives in `jdks.json` (added folders, hidden detected folders), apart from
  `settings.json` so an older UI saving settings cannot wipe it. Remove edits only this list.
- Builds use the exact major from `required_java`; a missing one gives an error with Eclipse
  Temurin's official link (`https://adoptium.net/temurin/releases/?version=<major>`).
- Surfaces: `AppServices::jdk_*`, `ummp jdk`, a Settings section, and an NSIS post-install
  message (MSI has no equivalent without a custom WiX dialog; the Settings section covers it).

## Consequences
- 15.D: a local build picks its JDK with `AppServices::build_jdk_in` (explicit Java, else the
  Minecraft version in `ummp-mod.toml`, else the analysed mod) and passes it as `JAVA_HOME`
  (`BuildRequest.java_home`); a missing JDK refuses the build before the job starts, with the
  install link and a pointer to Settings > Java. The job result lists `build/libs` jars.
- An unusual JDK layout (no `release` file) must be added by a folder that has one.
