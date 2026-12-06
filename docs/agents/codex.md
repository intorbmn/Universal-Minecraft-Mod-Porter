# Make Minecraft mods with Codex and UMMP

Codex can create a mod through UMMP's MCP server: UMMP writes a skeleton that builds and
the standard content (blocks, items, recipes, creative tabs, commands), and gives Codex a
guide with the exact APIs for your loader and Minecraft version. Codex writes the rest of
the code in its own classes.

## 1. Set up (once)
1. Install UMMP so `ummp` runs in a terminal (see the [user guide](../USER_GUIDE.md)).
2. Choose the folder where mods may be created and write it in a config file, for example
   `D:/Claude/ummp.toml`:
   ```toml
   allowed_roots = ["D:/Claude/ummp-mods"]
   ```
   Pass that file with `--config` below: the client starts UMMP from its own working folder,
   so an explicit path is the reliable choice (lookup order: [CLI.md](../CLI.md)).
3. Add the server to Codex:
   ```sh
   codex mcp add ummp -- ummp --config D:/Claude/ummp.toml mcp
   ```
   or add it to `~/.codex/config.toml` yourself:
   ```toml
   [mcp_servers.ummp]
   command = "ummp"
   args = ["--config", "D:/Claude/ummp.toml", "mcp"]
   ```
   Use the full path to `ummp` (`ummp.exe` on Windows) if it is not on `PATH`. The CLI, the
   IDE extension and the desktop app share this file. In the Codex TUI, `/mcp` lists it.
4. Install the JDK the guide asks for (Java 17 for 1.20–1.20.4, Java 21 for 1.20.5–1.21.x,
   Java 25 for 26.x). UMMP does not install Java.

## 2. Ask for a mod
Open Codex in the folder from step 2 and ask, for example:

> Make a NeoForge 1.21.1 mod called "Demo Widget" (mod id `demo_widget`, package
> `com.example.demowidget`) with a block, an epic gem item, a shapeless recipe and a
> `/demo_hello` command. Use the UMMP MCP tools and read the UMMP guide first. Build it.

Codex will call `ummp_mod_templates` and `ummp_mod_guide`, then `ummp_create_mod` and
`ummp_feature` with `approve=false`, and show you what will be written.

## 3. What you approve
- **Creating the mod** and **each feature change**: Codex shows the file list from the
  preview; approve it and Codex calls the tool again with `approve=true` and the preview's
  `plan_token`. If anything changed in between, UMMP refuses and Codex must preview again.
- **`force=true`**: only when you want UMMP to replace a generated file that was edited by
  hand.
- Codex's own file edits and build commands follow your Codex approval mode.

## 4. Good to know
- **Keep the client's permission prompt on for `ummp_create_mod` and `ummp_feature`.**
  `approve` is a value the agent sends; UMMP cannot tell whether you really approved. Do not
  "always allow" these two tools.
- Without `--config`, `allowed_roots` defaults to your whole home folder; keep the explicit
  config from step 3.
- Generated files (`<Main>Content.java`, lang, models, recipes, …) belong to UMMP; custom
  code goes in other classes. The guide tells Codex the same.
- The jar is in `build/libs/` after `sh gradlew build` (Windows: `gradlew.bat build`).
- Supported: Forge 1.20+, NeoForge 1.20.4+, Fabric 1.20+. Textures are placeholders.
- Everything UMMP writes stays inside `allowed_roots`.

Tool reference: [MCP.md](../MCP.md).
