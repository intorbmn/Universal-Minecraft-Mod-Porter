; UMMP installer hooks (Phase 15.C). UMMP never downloads or installs Java; this page only
; tells the user which JDKs building mods needs and offers the official download page.

!macro NSIS_HOOK_POSTINSTALL
  MessageBox MB_YESNO|MB_ICONINFORMATION "Building Minecraft mods needs a JDK (Java Development Kit) for each Minecraft version:$\r$\n$\r$\n  Java 17  for Minecraft 1.18 - 1.20.4$\r$\n  Java 21  for Minecraft 1.20.5 - 1.21.x$\r$\n  Java 25  for Minecraft 26.1 and newer$\r$\n$\r$\nUMMP finds installed JDKs by itself (Settings > Java). It does not download Java.$\r$\n$\r$\nOpen the official Eclipse Temurin download page now?" /SD IDNO IDNO ummp_jdk_done
  ExecShell "open" "https://adoptium.net/temurin/releases/"
  ummp_jdk_done:
!macroend
