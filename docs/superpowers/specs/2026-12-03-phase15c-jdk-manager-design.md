# Phase 15.C — JDK manager: design

Date: 2026-12-03. Status: decided by the implementer under the user's delegation.

## Intent
Building a mod needs the exact Java version for its Minecraft version. UMMP finds the JDKs a
user already has, lets them add or hide one, tells them which Minecraft versions each serves,
and for a missing version names the JDK to install with the official download link. UMMP
never downloads, installs or deletes a JDK (user decision).

## Decisions
- **Core module `core/src/jdk.rs`.** `inspect(path)` accepts a folder only if it has a
  `release` file with `JAVA_VERSION` and both `bin/java` and `bin/javac` (`.exe` on
  Windows): Gradle needs a JDK, not a JRE. Major version from `JAVA_VERSION` (`1.8.0_x` → 8),
  vendor from `IMPLEMENTOR`. No process is started.
- **Detection** from `JAVA_HOME`, `PATH` (`java` resolved to its JDK folder) and standard
  roots per OS (Windows `Program Files\{Java,Eclipse Adoptium,Microsoft,Zulu,Amazon
  Corretto,BellSoft}`, Linux `/usr/lib/jvm`, macOS `/Library/Java/JavaVirtualMachines/*/
  Contents/Home`, and `~/.jdks`). Roots are injected so tests use fake folders.
- **User list in `jdks.json`** (data folder, separate from `settings.json` so an older UI
  saving settings cannot wipe it): `added` folders and `ignored` detected folders. Remove
  only edits this list, never files.
- **Mapping:** `required_java(mc)` (existing) plus a table of the Minecraft range each major
  serves (8: 1.12–1.16.5, 16: 1.17.x, 17: 1.18–1.20.4, 21: 1.20.5–1.21.x, 25: 26.1+); a test
  checks the table against `required_java`. Missing major → hint: Eclipse Temurin `<major>`,
  `https://adoptium.net/temurin/releases/?version=<major>`.
- **Choice for a build:** exact major only (Minecraft toolchains reject others).
- **Surfaces:** `AppServices::{jdk_list, jdk_add, jdk_remove, jdk_for}`; CLI
  `ummp jdk list|add|remove|which --mc`; Tauri commands and a JDK section on the Settings
  screen; installer: an NSIS hook that shows which JDKs Minecraft modding needs with the
  download link (MSI has no equivalent without a custom WiX UI; the app's Settings screen
  covers it).

## Verification
Fake JDK folders (release file + bin stubs): detection from each source, JRE refused, non-JDK
refused, add/remove/ignore only change `jdks.json`, hints for missing majors, mapping table vs
`required_java`, CLI exit codes, UI unit test for the section.
