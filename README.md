# CurseForge

Lists your [CurseForge](https://www.curseforge.com/download/app) Minecraft instances (modpacks and
custom profiles) in [Questkeep](https://github.com/questkeep/questkeep), one game per instance, and
starts them through the CurseForge app.

A Questkeep plugin: store. Needs Questkeep 0.8.0 or newer.

## What it does

- **Games:** every Minecraft instance in CurseForge's Minecraft folder, with its name, folder,
  running time and last played date (the app's own playtime is merged with Questkeep's).
- **Play:** Questkeep opens the app's launch link for the instance
  (`curseforge://launch-game?instanceId=…&gameId=432`, the same link the app's "Create Desktop
  Shortcut" writes), so CurseForge starts Minecraft with your account and settings. The session is
  the Java process that runs in the instance's folder, so other Java programs (or a second
  instance) don't count.
- **Details** from the instance itself, no web access needed: the modpack's authors, categories,
  loader and Minecraft version, links (CurseForge page, issues, wiki), and its image on CurseForge
  (or the image you gave a custom profile) as icon.
- **Add game menu:** **New CurseForge profile** opens the app (Minecraft, Create Custom Profile);
  **Modpack from CurseForge** opens the modpacks on curseforge.com, whose Install button hands the
  pack to the app. Either way Questkeep watches for the new instance and adds it by itself.
- **Open launcher** starts CurseForge, and **Close launcher after playing** can close it again
  (Windows).

Where it looks: the Minecraft folder set in CurseForge's settings (read from the app's
`storage.json`), else `~/curseforge/minecraft` (or `~/Documents/curseforge/minecraft`).

### Permissions

- `filesystem: "read"` and `registry: "read"`: to find the app, its settings and the instance
  folders (read-only).
- `http: ["media.forgecdn.net"]`: only for the modpack images, which Questkeep loads from CurseForge's
  CDN. CurseForge's API needs a key, so everything else comes from files on your PC.
- `launcher.uriSchemes: ["curseforge"]`: to start an instance through the app's `curseforge://` link.
- `launcher.processNames: ["CurseForge.exe"]`: to close the app after playing, when you ask for it.

## Install

- **From the plugin browser** (once the plugin is listed in the registry): Questkeep, Settings,
  Plugins, Browse plugins…, search for "CurseForge", Install.
- **From a zip:** download `curseforge-<version>.zip` from the
  [releases](https://github.com/questkeep/plugin-curseforge/releases), then Settings, Plugins,
  "Install from file…".

## Develop

Needs [Node.js](https://nodejs.org) 26 or newer, [Rust](https://rustup.rs) and
`rustup target add wasm32-wasip2` (or just `mise install`).

- `pnpm build` writes `provider.wasm` next to `plugin.json`.
- In Questkeep: Settings, Plugins, **Install from folder…**, choose this folder, and turn on
  **Reload on change** in the plugin's row; build again after each change.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` check the Rust
  code; `pnpm test` the release tooling and the manifest rules. `node scripts/pack.mjs` writes
  `dist/curseforge-<version>.zip`, exactly what a release contains.

More in [`AGENTS.md`](AGENTS.md).

## Changes and releases

Every user-visible change adds a changeset (`pnpm changeset add minor "What changed."`).
**Actions, Release** turns the pending ones into a version, the zip and a GitHub release.
See [`docs/RELEASING.md`](docs/RELEASING.md), which also covers listing the plugin in the
[registry](https://github.com/questkeep/plugins).

## License

MIT, see [`LICENSE`](LICENSE) and [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). This plugin
is not affiliated with or endorsed by CurseForge or Overwolf.
