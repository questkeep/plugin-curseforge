//! Finding the CurseForge app and its Minecraft folder, per platform. No SDK calls here: the caller
//! hands in the uninstall entries and the known folders (paths as the plugin sees them) and a path
//! mapper, so this is tested natively against real folders.
//!
//! - **Program (Windows):** the app's entry in the "Apps" list (a name starting with
//!   `CurseForge`; its install location is empty, so the program comes from its icon or uninstall
//!   command), else the per-user default `%LOCALAPPDATA%\Programs\CurseForge Windows`.
//!   **macOS:** the app bundle in `/Applications`. **Linux:** the AppImage has no fixed place;
//!   instances still start through the `curseforge://` link the app registers.
//! - **Settings:** `storage.json` in the app's settings folder (`%APPDATA%\CurseForge`,
//!   `~/.config/CurseForge`, `~/Library/Application Support/CurseForge`). Its
//!   `minecraft-settings` entry (a JSON text) names the Minecraft folder (`minecraftRoot`).
//! - **Minecraft folder:** that setting, else `~/curseforge/minecraft` (also
//!   `~/Documents/curseforge/minecraft`, the macOS default). Instances are its `Instances`
//!   folders.

use std::path::Path;

use questkeep_plugin_sdk::registry::UninstallEntry;
use serde_json::Value;

/// The program on Windows.
pub const WINDOWS_EXE: &str = "CurseForge.exe";
/// The settings folder's name (below the user's app-data or config folder).
pub const SETTINGS_DIR: &str = "CurseForge";
/// The app bundle's program on macOS.
pub const MACOS_APP: &str = "/Applications/CurseForge.app/Contents/MacOS/CurseForge";

/// Turns a path written by the app (a path of this PC) into one the plugin can read. In
/// Questkeep this is the SDK's `host_path`.
pub type PathMapper = fn(&str) -> Option<String>;

/// Where CurseForge lives on this machine.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppPaths {
    /// The program, as the plugin sees it.
    pub program: Option<String>,
    /// The Minecraft folder (holds `Instances`), as the plugin sees it.
    pub minecraft_dir: Option<String>,
    /// The app's settings folder (holds `storage.json`), as the plugin sees it.
    pub settings_dir: Option<String>,
}

fn is_file(path: &String) -> bool {
    Path::new(path).is_file()
}

fn is_dir(path: &String) -> bool {
    Path::new(path).is_dir()
}

/// A program path out of an icon (`"C:\x\CurseForge.exe",0`) or uninstall command
/// (`"C:\x\Uninstall CurseForge.exe" /currentuser`) value.
fn program_in(value: &str) -> Option<String> {
    let value = value.trim();
    let path = if let Some(quoted) = value.strip_prefix('"') {
        quoted.split('"').next()?
    } else {
        value.split(',').next()?
    };
    let path = path.trim();
    let dir = path.rsplit_once(['\\', '/'])?.0;
    (!dir.is_empty()).then(|| format!("{dir}\\{WINDOWS_EXE}"))
}

/// The program (a path of this PC) named by the app's "Apps" entry.
pub fn program_location(entries: &[UninstallEntry]) -> Option<String> {
    let entry = entries.iter().find(|e| {
        e.display_name
            .as_deref()
            .is_some_and(|n| n == "CurseForge" || n.starts_with("CurseForge "))
    })?;
    entry
        .install_location
        .as_deref()
        .map(str::trim)
        .map(|l| l.trim_matches('"'))
        .filter(|l| !l.is_empty())
        .map(|l| format!("{}\\{WINDOWS_EXE}", l.trim_end_matches(['\\', '/'])))
        .or_else(|| entry.display_icon.as_deref().and_then(program_in))
        .or_else(|| entry.uninstall_string.as_deref().and_then(program_in))
}

/// The Minecraft folder `storage.json` names (a path of this PC), if any.
pub fn minecraft_root_setting(storage_json: &str) -> Option<String> {
    let storage: Value = serde_json::from_str(storage_json.trim_start_matches('\u{feff}')).ok()?;
    let settings = storage.get("minecraft-settings")?;
    // The value is JSON kept as text; take it as an object too.
    let settings: Value = match settings {
        Value::String(text) => serde_json::from_str(text).ok()?,
        other => other.clone(),
    };
    settings
        .get("minecraftRoot")?
        .as_str()
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .map(str::to_string)
}

/// The Minecraft folder: the setting in `<settings_dir>/storage.json` when the plugin can see it,
/// else the first default that exists.
pub fn minecraft_dir(
    settings_dir: Option<&str>,
    home: Option<&str>,
    visible: PathMapper,
) -> Option<String> {
    let configured = settings_dir
        .and_then(|d| std::fs::read_to_string(format!("{d}/storage.json")).ok())
        .and_then(|text| minecraft_root_setting(&text))
        .and_then(|root| visible(&root))
        .map(|root| root.trim_end_matches('/').to_string())
        .filter(is_dir);
    configured.or_else(|| {
        let home = home?;
        [
            format!("{home}/curseforge/minecraft"),
            format!("{home}/Documents/curseforge/minecraft"),
        ]
        .into_iter()
        .find(is_dir)
    })
}

/// Windows. `program`: the "Apps" entry's program as the plugin sees it.
pub fn windows(
    program: Option<&str>,
    local_app_data: Option<&str>,
    app_data: Option<&str>,
    home: Option<&str>,
    visible: PathMapper,
) -> AppPaths {
    let program = program.map(str::to_string).filter(is_file).or_else(|| {
        local_app_data
            .map(|d| format!("{d}/Programs/CurseForge Windows/{WINDOWS_EXE}"))
            .filter(is_file)
    });
    let settings_dir = app_data
        .map(|d| format!("{d}/{SETTINGS_DIR}"))
        .filter(is_dir);
    AppPaths {
        minecraft_dir: minecraft_dir(settings_dir.as_deref(), home, visible),
        program,
        settings_dir,
    }
}

/// Linux and macOS. `root` is the file system root as the plugin sees it (`/host`); `config` is
/// the user's config folder (Linux) and `data` the data folder (`~/Library/Application Support`
/// on macOS).
pub fn unix(
    root: &str,
    home: Option<&str>,
    config: Option<&str>,
    data: Option<&str>,
    macos: bool,
    visible: PathMapper,
) -> AppPaths {
    let settings_base = if macos { data } else { config };
    let settings_dir = settings_base
        .map(|d| format!("{d}/{SETTINGS_DIR}"))
        .filter(is_dir);
    let program = macos.then(|| format!("{root}{MACOS_APP}")).filter(is_file);
    AppPaths {
        minecraft_dir: minecraft_dir(settings_dir.as_deref(), home, visible),
        program,
        settings_dir,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    struct Temp(String);

    impl Temp {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("curseforge-detect-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir.to_string_lossy().replace('\\', "/"))
        }

        fn file(&self, rel: &str, text: &str) -> String {
            let path = format!("{}/{rel}", self.0);
            fs::create_dir_all(Path::new(&path).parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }

        fn dir(&self, rel: &str) -> String {
            let path = format!("{}/{rel}", self.0);
            fs::create_dir_all(&path).unwrap();
            path
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn same(path: &str) -> Option<String> {
        Some(path.replace('\\', "/"))
    }

    #[test]
    fn the_program_comes_from_the_apps_entry() {
        let entry = UninstallEntry {
            key: "ca0e291c-abd4-5fc3-b6a0-3d4333eccbd7".into(),
            display_name: Some("CurseForge 1.328.0-43478".into()),
            install_location: Some(String::new()),
            display_icon: Some(
                r"C:\Users\me\AppData\Local\Programs\CurseForge Windows\CurseForge.exe,0".into(),
            ),
            uninstall_string: Some(
                r#""C:\Users\me\AppData\Local\Programs\CurseForge Windows\Uninstall CurseForge.exe" /currentuser"#
                    .into(),
            ),
            ..UninstallEntry::default()
        };
        let expected = r"C:\Users\me\AppData\Local\Programs\CurseForge Windows\CurseForge.exe";
        assert_eq!(
            program_location(std::slice::from_ref(&entry)).as_deref(),
            Some(expected)
        );
        let by_uninstaller = UninstallEntry {
            display_icon: None,
            ..entry.clone()
        };
        assert_eq!(
            program_location(&[by_uninstaller]).as_deref(),
            Some(expected)
        );
        let other = UninstallEntry {
            display_name: Some("CurseForgery".into()),
            ..entry
        };
        assert_eq!(program_location(&[other]), None);
    }

    #[test]
    fn reads_the_minecraft_root_setting() {
        let storage =
            r#"{"minecraft-settings":"{\"minecraftRoot\":\"D:\\\\MC\\\\curseforge\",\"x\":1}"}"#;
        assert_eq!(
            minecraft_root_setting(storage).as_deref(),
            Some(r"D:\MC\curseforge")
        );
        assert_eq!(
            minecraft_root_setting(r#"{"minecraft-settings":{"minecraftRoot":"/mc"}}"#).as_deref(),
            Some("/mc")
        );
        assert_eq!(minecraft_root_setting("{}"), None);
        assert_eq!(minecraft_root_setting("not json"), None);
    }

    #[test]
    fn windows_setting_then_default() {
        let t = Temp::new("win");
        let exe = t.file("Local/Programs/CurseForge Windows/CurseForge.exe", "");
        let moved = t.dir("Games/mc");
        let storage = serde_json::json!({
            "minecraft-settings": serde_json::json!({ "minecraftRoot": moved }).to_string()
        });
        t.file("Roaming/CurseForge/storage.json", &storage.to_string());
        let found = windows(
            None,
            Some(&format!("{}/Local", t.0)),
            Some(&format!("{}/Roaming", t.0)),
            None,
            same,
        );
        assert_eq!(found.program, Some(exe));
        assert_eq!(found.minecraft_dir, Some(moved));
        assert_eq!(
            found.settings_dir,
            Some(format!("{}/Roaming/CurseForge", t.0))
        );

        // A setting the plugin can't see, or a missing folder: the default.
        let home = t.dir("home");
        let default = t.dir("home/curseforge/minecraft");
        let found = windows(
            None,
            None,
            Some(&format!("{}/Roaming", t.0)),
            Some(&home),
            |_| None,
        );
        assert_eq!(found.minecraft_dir, Some(default));
        assert!(found.program.is_none());
    }

    #[test]
    fn macos_bundle_and_documents_folder() {
        let t = Temp::new("mac");
        let home = t.dir("Users/me");
        let docs = t.dir("Users/me/Documents/curseforge/minecraft");
        let app = t.file("Applications/CurseForge.app/Contents/MacOS/CurseForge", "");
        let found = unix(&t.0, Some(&home), None, None, true, same);
        assert_eq!(found.program, Some(app));
        assert_eq!(found.minecraft_dir, Some(docs));
        let linux = unix(&t.0, Some(&home), None, None, false, same);
        assert!(linux.program.is_none());
    }
}
