# Make Minecraft mods with Claude Code and UMMP

Claude Code can create a mod through UMMP's MCP server: UMMP writes a skeleton that builds
and the standard content (blocks, items, recipes, creative tabs, commands), and gives
Claude a guide with the exact APIs for your loader and Minecraft version. Claude writes the
rest of the code in its own classes.

## 1. Set up (once)
1. Install UMMP so `ummp` runs in a terminal (see the [user guide](../USER_GUIDE.md)).
2. Choose the folder where mods may be created and write it in a config file, for example
   `D:/Claude/ummp.toml`:
   ```toml
   allowed_roots = ["D:/Claude/ummp-mods"]
   ```
   Pass that file with `--config` below: the client starts UMMP from its own working folder,
   so an explicit path is the reliable choice (lookup order: [CLI.md](../CLI.md)).
3. Add the server to Claude Code for all your projects:
   ```sh
   claude mcp add --scope user ummp -- ummp --config D:/Claude/ummp.toml mcp
   ```
   Use the full path to `ummp` (`ummp.exe` on Windows) if it is not on `PATH`. Inside
   Claude Code, `/mcp` shows whether `ummp` is connected.
4. Install the JDK the guide asks for (Java 17 for 1.20–1.20.4, Java 21 for 1.20.5–1.21.x,
   Java 25 for 26.x). UMMP does not install Java.

## 2. Ask for a mod
Open Claude Code in the folder from step 2 and ask, for example:

> Make a Fabric 1.21.1 mod called "Demo Widget" (mod id `demo_widget`, package
> `com.example.demowidget`) with a glowing block, a gem item, a recipe that turns 4 gems into
> the block, and a creative tab. Use the UMMP tools and read the UMMP guide first. Build it.

Claude will call `ummp_mod_templates` and `ummp_mod_guide`, then `ummp_create_mod` and
`ummp_feature` with `approve=false`, and show you what will be written.

## 3. What you approve
- **Creating the mod** and **each feature change**: Claude shows the file list from the
  preview; approve it and Claude calls the tool again with `approve=true` and the preview's
  `plan_token`. If anything changed in between, UMMP refuses and Claude must preview again.
- **`force=true`**: only when you want UMMP to replace a generated file that was edited by
  hand. Say no unless you know the edit can be lost.
- Claude's own file edits and `sh gradlew build` are normal Claude Code permissions.

## 4. Good to know
- **Keep the client's permission prompt on for `ummp_create_mod` and `ummp_feature`.**
  `approve` is a value the agent sends; UMMP cannot tell whether you really approved. Do not
  "always allow" these two tools.
- Without `--config`, `allowed_roots` defaults to your whole home folder; keep the explicit
  config from step 3.
- Generated files (`<Main>Content.java`, lang, models, recipes, …) belong to UMMP; ask
  Claude to put custom code in its own classes. The guide tells Claude the same.
- The jar is in `build/libs/` after `sh gradlew build` (Windows: `gradlew.bat build`).
- Supported: Forge 1.20+, NeoForge 1.20.4+, Fabric 1.20+. Textures are placeholders.
- Everything UMMP writes stays inside `allowed_roots`.

Tool reference: [MCP.md](../MCP.md).
