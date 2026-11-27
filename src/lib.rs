//! Questkeep store plugin for the CurseForge app (<https://www.curseforge.com/download/app>): every
//! Minecraft instance (modpack or custom profile) is a game.
//!
//! - [`detect`] finds the app, its settings and the Minecraft folder; [`instances`] reads the
//!   instance files and turns them into games, metadata and images; both are tested natively. This
//!   file is the [`Provider`] that wires them to what the SDK offers.
//! - Instances are started with the app's own launch link
//!   (`curseforge://launch-game?instanceId=<guid>&gameId=432`, the one its "Create Desktop
//!   Shortcut" writes) and tracked by Minecraft's Java process; the app records the playtime too,
//!   which Questkeep merges.
//! - Everything comes from files on this PC (no web access: CurseForge's API needs a key): the
//!   modpack's authors, categories (names from the app's own cache), loader, Minecraft version,
//!   links and its image on CurseForge's CDN.
//! - "Add game" offers a new profile (opens the app, where "Create Custom Profile" is) and a
//!   modpack from the website (whose Install button hands the pack to the app); Questkeep then
//!   imports the new instance by itself.
#![cfg_attr(test, allow(clippy::unwrap_used))]

pub mod detect;
pub mod instances;

use std::cell::RefCell;
use std::collections::HashMap;

use questkeep_plugin_sdk::model::{
    AddGameOption, GameMetadata, ImportedGame, LauncherClose, LauncherProcess, PlayAction,
};
use questkeep_plugin_sdk::{
    HOST_ROOT, ImageCandidate, Platform, Provider, ProviderError, export_provider, host_path,
    known_folder, log, platform, registry,
};

use detect::AppPaths;
use instances::Instance;

/// The store id and the plugin's id (`plugin.json`); games are stored with it, so it never
/// changes.
pub const ID: &str = "curseforge";
const NAME: &str = "CurseForge";
/// The store's logo: a monochrome SVG drawn with `currentColor`.
const ICON: &str = include_str!("../store-icon.svg");
/// Add-game option ids.
const NEW_PROFILE: &str = "new-profile";
const BROWSE_MODPACKS: &str = "browse-modpacks";
const MODPACKS_URL: &str = "https://www.curseforge.com/minecraft/search?class=modpacks";
/// The app's cache of CurseForge's categories, in its settings folder.
const CATEGORY_CACHE: &str = "elerium-api-query-cache.json";

/// Looks for CurseForge in the usual places for this platform.
fn find() -> AppPaths {
    let home = known_folder("home");
    if platform() == Platform::Windows {
        let program = match registry::uninstall_entries() {
            Ok(entries) => detect::program_location(&entries).and_then(|p| host_path(&p)),
            Err(err) => {
                log::warn(format!("could not read the Apps list: {err}"));
                None
            }
        };
        detect::windows(
            program.as_deref(),
            known_folder("local-app-data").as_deref(),
            known_folder("app-data").as_deref(),
            home.as_deref(),
            host_path,
        )
    } else {
        detect::unix(
            HOST_ROOT,
            home.as_deref(),
            known_folder("config").as_deref(),
            known_folder("data").as_deref(),
            platform() == Platform::MacOs,
            host_path,
        )
    }
}

#[derive(Default)]
struct CurseForgeStore {
    /// CurseForge, found once: `configure`, which Questkeep calls before every scan, looks again.
    found: RefCell<Option<AppPaths>>,
}

impl CurseForgeStore {
    fn app(&self) -> AppPaths {
        self.found.borrow_mut().get_or_insert_with(find).clone()
    }

    fn instances(&self) -> Result<Vec<Instance>, ProviderError> {
        let Some(dir) = self.app().minecraft_dir else {
            return Err(ProviderError::NotFound(
                "CurseForge's Minecraft folder was not found".into(),
            ));
        };
        instances::read_instances(&dir).map_err(|err| {
            ProviderError::Io(format!(
                "Could not read the CurseForge instances in {dir}/Instances: {err}"
            ))
        })
    }

    fn instance(&self, guid: &str) -> Option<Instance> {
        if !instances::valid_guid(guid) {
            return None;
        }
        self.instances()
            .ok()?
            .into_iter()
            .find(|i| i.file.guid.eq_ignore_ascii_case(guid))
    }

    /// Category names from the app's cache.
    fn category_names(&self) -> HashMap<u32, String> {
        self.app()
            .settings_dir
            .and_then(|d| std::fs::read_to_string(format!("{d}/{CATEGORY_CACHE}")).ok())
            .map(|text| instances::cached_categories(&text))
            .unwrap_or_default()
    }

    /// The custom image, then the modpack's image on CurseForge.
    fn images(&self, guid: &str) -> Vec<ImageCandidate> {
        let Some(instance) = self.instance(guid) else {
            return Vec::new();
        };
        instance
            .image_file(host_path)
            .map(ImageCandidate::File)
            .into_iter()
            .chain(instance.image_urls().into_iter().map(ImageCandidate::Url))
            .collect()
    }
}

impl Provider for CurseForgeStore {
    fn id(&self) -> String {
        ID.into()
    }

    fn name(&self) -> String {
        NAME.into()
    }

    fn icon_svg(&self) -> String {
        ICON.into()
    }

    /// Looks for CurseForge again (it may have been installed or moved since the last sync).
    fn configure(&self, _config: &serde_json::Value) {
        *self.found.borrow_mut() = None;
    }

    fn can_scan(&self) -> bool {
        self.app().minecraft_dir.is_some()
    }

    /// Installed means the program or its Minecraft folder is there: instances start through the
    /// app's link, which works wherever the program is (the Linux AppImage has no fixed place).
    fn is_installed(&self) -> bool {
        let app = self.app();
        app.program.is_some() || app.minecraft_dir.is_some()
    }

    fn launcher(&self) -> Option<PlayAction> {
        self.app().program.map(PlayAction::file)
    }

    /// The app's window on Windows (declared in `permissions.launcher.processNames`).
    fn launcher_process(&self) -> Option<LauncherProcess> {
        (platform() == Platform::Windows).then(|| LauncherProcess {
            process_names: vec![detect::WINDOWS_EXE.into()],
            close: LauncherClose::CloseWindows {
                process_names: Vec::new(),
            },
        })
    }

    /// "New CurseForge profile" opens the app (Minecraft > Create Custom Profile); "Modpack from
    /// CurseForge" opens the modpacks on curseforge.com, whose Install button hands the pack to
    /// the app. Questkeep then watches for the new instance and imports it.
    fn add_game_options(&self) -> Vec<AddGameOption> {
        let mut options = Vec::new();
        if self.app().program.is_some() {
            options.push(
                AddGameOption::new(NEW_PROFILE, "New CurseForge profile").opening_launcher(""),
            );
        }
        options.push(
            AddGameOption::new(BROWSE_MODPACKS, "Modpack from CurseForge")
                .opening_browser(MODPACKS_URL),
        );
        options
    }

    fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
        let windows = platform() == Platform::Windows;
        let games: Vec<ImportedGame> = self
            .instances()?
            .iter()
            .map(|i| i.to_game(windows))
            .collect();
        log::info(format!("found {} CurseForge instances", games.len()));
        Ok(games)
    }

    fn metadata(&self, source_game_id: &str) -> Result<Option<GameMetadata>, ProviderError> {
        Ok(self
            .instance(source_game_id)
            .and_then(|i| i.metadata(&self.category_names())))
    }

    fn icon_candidates(&self, source_game_id: &str) -> Vec<ImageCandidate> {
        self.images(source_game_id)
    }

    /// The square modpack image: a stand-in until a real cover is found.
    fn cover_candidates(&self, source_game_id: &str) -> Vec<ImageCandidate> {
        self.images(source_game_id)
    }

    fn covers_are_low_quality(&self, _source_game_id: &str) -> bool {
        true
    }
}

export_provider!(CurseForgeStore);

#[cfg(test)]
mod tests {
    use questkeep_plugin_sdk::model::{AddGameSection, AddGameTarget};

    use super::*;

    #[test]
    fn describes_itself() {
        let store = CurseForgeStore::default();
        assert_eq!(store.id(), "curseforge");
        assert_eq!(store.name(), "CurseForge");
        assert!(store.icon_svg().starts_with("<svg"));
        assert!(store.icon_svg().contains("currentColor"));
        assert!(!store.has_account());
        assert!(store.covers_are_low_quality("x"));
    }

    #[test]
    fn natively_curseforge_is_not_found() {
        // Native tests see no known folders.
        let store = CurseForgeStore::default();
        assert!(!store.can_scan() && !store.is_installed());
        assert!(store.launcher().is_none());
        assert!(matches!(
            store.scan_installed(),
            Err(ProviderError::NotFound(_))
        ));
        assert!(store.icon_candidates("f92bec02").is_empty());
        assert_eq!(store.metadata("f92bec02"), Ok(None));
        let options = store.add_game_options();
        assert_eq!(options.len(), 1);
        assert_eq!(
            options[0].section,
            AddGameSection::Add,
            "no shop, no product keys"
        );
        assert_eq!(
            options[0].opens,
            AddGameTarget::Browser {
                url: MODPACKS_URL.into()
            }
        );
        store.configure(&serde_json::Value::Null);
        assert!(store.found.borrow().is_none());
    }
}
