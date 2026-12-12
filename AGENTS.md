# AGENTS.md

Guide for humans and coding agents working on the Questkeep plugin CurseForge (`curseforge`).

## Commands

| Task | Command |
|---|---|
| Format check / clippy / tests | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` |
| Build `provider.wasm` (needs `rustup target add wasm32-wasip2`) | `pnpm build`, `./build.sh` or `./build.ps1` |
| Script tests (release tooling, zip, manifest rules) | `pnpm test` |
| Pack `dist/curseforge-<version>.zip` (checks `plugin.json`, prints sha256 and size) | `node scripts/pack.mjs` |
| Add a changeset (every user-visible PR) | `pnpm changeset add <major\|minor\|patch> "summary"` |
| Version, pending changesets, next version | `pnpm changeset status` |

CI (`.github/workflows/ci.yml`) and the release build run on `ubuntu-latest`.
Locally on Windows run cargo from PowerShell or cmd, not Git Bash (its `link` shadows MSVC's
`link.exe`); `build.ps1` is the Windows convenience script next to `build.sh`.
Never invoke `python` in scripts: on stock Windows it is a Microsoft Store stub that hangs.

## Layout

- `src/lib.rs`: the `Provider` (finding CurseForge through the SDK: `known_folder`, the "Apps"
  list; scan, metadata, images, add-game options, launcher).
- `src/detect.rs`: where CurseForge is on Windows, Linux and macOS (program, settings folder with
  `storage.json`, the Minecraft folder it names or the defaults); pure logic over the paths the SDK
  gives, tested natively.
- `src/instances.rs`: reading `Instances/*/minecraftinstance.json`, the launch link
  (`curseforge://launch-game?instanceId=<guid>&gameId=432`), images, metadata, category names
  (from the app's `elerium-api-query-cache.json`, else a built-in list); no SDK calls, tested
  natively against real folders.
- `plugin.json`: manifest and permissions (`filesystem: "read"`, `registry: "read"`, `http: ["media.forgecdn.net"]` (the image host; the plugin requests nothing itself),
  `launcher.uriSchemes: ["curseforge"]`, `launcher.processNames: ["CurseForge.exe"]` for "Close launcher after playing").
  `scripts/manifest.mjs` checks it with the plugin host's rules. `icon.svg`: the plugin's icon
  (Settings > Plugins and the registry listing); `store-icon.svg`: the one-colour (`currentColor`)
  icon compiled in as `icon_svg()`. Both are drawn for this plugin (not CurseForge's logo: it has no
  free license).
- `Cargo.toml`: the SDK is a git dependency pinned to a Questkeep release tag (how to bump it, and how
  to build against a local Questkeep checkout, is explained there).
- `registry/meta.json` and `registry/min-app`: the registry listing and the lowest Questkeep
  version that runs the plugin. `scripts/`: `pack.mjs`, `manifest.mjs`, `zip.mjs`, `release/`
  (changesets, registry entry). `docs/RELEASING.md` describes the release.

## How CurseForge works (what the plugin relies on)

- Settings in `storage.json` (`%APPDATA%\CurseForge`, `~/.config/CurseForge`,
  `~/Library/Application Support/CurseForge`): `minecraft-settings` is a JSON text with
  `minecraftRoot` (default `~/curseforge/minecraft`).
- `<root>/Instances/<folder>/minecraftinstance.json`: `guid` (the instance id), `name`,
  `gameTypeID` (432), `lastPlayed` (ISO date, `0001-01-01T00:00:00` for never), `timePlayed`
  (**milliseconds**: the app shows it with `timeInMs` and adds session run times in ms),
  `profileImagePath`, `gameVersion`, `baseModLoader.name`, `installedModpack` (authors,
  `webSiteURL`, `issuesURL`, `wikiURL`, `thumbnailUrl`, `categoryIds`). The file is large
  (every installed mod); only these fields are parsed.
- The app's deep links are parsed in `dist/background/background.js` of its `app.asar`:
  `launch-game` takes `instanceId` (the instance's `guid`, mapped as `id: e.guid`) and `gameId`;
  `createShortcut` writes exactly that link.

## Conventions

- **Game ids are the instances' `guid`s.** Never change them: a change turns existing games into
  new ones and loses their playtime, categories and launch profiles.
- Paths reported to Questkeep are paths below `/host` (`/host/c/Users/...`), never with a `..`
  part (it is not translated). Paths read from the app's files go through `host_path`.
- **Add game menu:** the options are `add` entries ("Add" submenu, quick access ids
  `add:curseforge/<option>`). The pinned SDK also has "Buy from" and "Activate on" sections
  (`AddGameOption::buy`, `::activate`, see `docs/superpowers/specs/2026-11-27-title-bar-menu-design.md`
  in Questkeep);
  CurseForge sells nothing and has no product keys, so the plugin needs neither. Option ids
  (`new-profile`, `browse-modpacks`) are stored in users' quick-access settings: never rename them.
- **Toolchain pins:** `mise.toml` pins exact versions; `.github/workflows/update-toolchain.yml`
  (calls `questkeep/workflows`) lists every pinned tool in its `tools` input with a version label.
  **When you add or remove a tool in `mise.toml`, update that list in the same change.**
- No `unwrap()`/`expect()` outside tests.
- Conventional Commits. Every user-visible change adds a changeset; docs/CI-only changes do not.
- The plugin `id` never changes. The plugin needs Questkeep 0.8.0 (`registry/min-app`): the add-game
  options that open the launcher or a web page are new there.
- Declare the minimum permissions: the only web host is the image host `media.forgecdn.net` (Questkeep fetches image URLs only from declared hosts); every URI scheme a play/install action opens goes into `launcher.uriSchemes`. See
  [PLUGINS.md](https://github.com/questkeep/questkeep/blob/main/docs/PLUGINS.md) and the wiki's
  [Plugin Manifest Reference](https://github.com/questkeep/questkeep/wiki/Plugin-Manifest-Reference).
- Never commit `provider.wasm`, `dist/` or `target/`: they are build output.
