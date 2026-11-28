//! CurseForge's Minecraft instances and what Questkeep gets for each. No SDK calls in here (only
//! its model types), so `cargo test` covers it natively against real folders.
//!
//! Every folder in `<minecraft folder>/Instances` with a `minecraftinstance.json` is an instance
//! (a modpack or a custom profile). The file has the instance's `guid` (CurseForge's id for it),
//! `name`, `lastPlayed` (`0001-01-01T00:00:00` when never), `timePlayed` in **milliseconds**,
//! `profileImagePath` (a custom image), `gameVersion`, `baseModLoader`, and for modpacks
//! `installedModpack` (authors, website, categories, thumbnail).
//!
//! An instance is started with `curseforge://launch-game?instanceId=<guid>&gameId=432`, the link
//! the app's own "Create Desktop Shortcut" writes; Minecraft then runs in Java, which is what
//! Questkeep tracks.

use std::collections::HashMap;
use std::path::Path;

use chrono::{DateTime, NaiveDateTime, Utc};
use questkeep_plugin_sdk::model::{GameLink, GameMetadata, ImportedGame, PlayAction, TrackingMode};
use serde::Deserialize;

/// CurseForge's game id of Minecraft.
pub const MINECRAFT: u32 = 432;
/// The instance file in every instance folder.
pub const INSTANCE_FILE: &str = "minecraftinstance.json";

/// Turns a path written by the app (a path of this PC) into one the plugin can read. In
/// Questkeep this is the SDK's `host_path`.
pub type PathMapper = fn(&str) -> Option<String>;

/// The parts of `minecraftinstance.json` the plugin reads (the file has many more).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InstanceFile {
    pub guid: String,
    pub name: String,
    #[serde(rename = "gameTypeID")]
    pub game_type_id: Option<u32>,
    pub last_played: Option<String>,
    pub time_played: Option<u64>,
    pub profile_image_path: Option<String>,
    pub game_version: Option<String>,
    pub base_mod_loader: Option<ModLoader>,
    pub installed_modpack: Option<Modpack>,
    pub manifest: Option<Manifest>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModLoader {
    /// `neoforge-21.1.250`, `forge-47.3.0`, `fabric-0.16.9-1.21.1`.
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Modpack {
    #[serde(rename = "addonID")]
    pub addon_id: Option<u64>,
    pub name: String,
    pub authors: Vec<Author>,
    #[serde(rename = "webSiteURL")]
    pub website_url: Option<String>,
    #[serde(rename = "issuesURL")]
    pub issues_url: Option<String>,
    #[serde(rename = "wikiURL")]
    pub wiki_url: Option<String>,
    pub thumbnail_url: Option<String>,
    pub category_ids: Vec<u32>,
    pub primary_category_id: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Author {
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Manifest {
    pub author: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
}

/// One instance folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instance {
    /// The folder, as the plugin sees it.
    pub dir: String,
    pub file: InstanceFile,
}

/// The modpack categories of Minecraft (CurseForge's ids), for when the app's cache has none.
pub const CATEGORIES: [(u32, &str); 19] = [
    (4472, "Tech"),
    (4473, "Magic"),
    (4474, "Sci-Fi"),
    (4475, "Adventure and RPG"),
    (4476, "Exploration"),
    (4477, "Mini Game"),
    (4478, "Quests"),
    (4479, "Hardcore"),
    (4480, "Map Based"),
    (4481, "Small / Light"),
    (4482, "Extra Large"),
    (4483, "Combat / PvP"),
    (4484, "Multiplayer"),
    (4487, "FTB Official Pack"),
    (4736, "Skyblock"),
    (5128, "Vanilla+"),
    (7418, "Horror"),
    (9243, "Expert"),
    (10683, "RLCraft"),
];

/// Category id -> name of Minecraft's categories as the app cached them
/// (`elerium-api-query-cache.json` in its settings folder: a JSON text holding a query cache
/// whose `gameCats:432` entry lists them).
pub fn cached_categories(cache_json: &str) -> HashMap<u32, String> {
    let mut names = HashMap::new();
    let Ok(outer) =
        serde_json::from_str::<serde_json::Value>(cache_json.trim_start_matches('\u{feff}'))
    else {
        return names;
    };
    let inner = match outer.get("elerium-api-query-cache") {
        Some(serde_json::Value::String(text)) => serde_json::from_str(text).unwrap_or_default(),
        Some(other) => other.clone(),
        None => return names,
    };
    let queries = inner["clientState"]["queries"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let key = format!("gameCats:{MINECRAFT}");
    for query in queries {
        let is_minecraft = query["queryKey"]
            .as_array()
            .is_some_and(|k| k.iter().any(|part| part.as_str() == Some(key.as_str())));
        if !is_minecraft {
            continue;
        }
        let data = &query["state"]["data"];
        let list: Vec<&serde_json::Value> = match data {
            serde_json::Value::Array(items) => items.iter().collect(),
            serde_json::Value::Object(map) => map.values().collect(),
            _ => Vec::new(),
        };
        for category in list {
            if let (Some(id), Some(name)) = (category["id"].as_u64(), category["name"].as_str())
                && let Ok(id) = u32::try_from(id)
            {
                names.insert(id, name.to_string());
            }
        }
    }
    names
}

/// The name of a category: from the app's cache, else the built-in list.
pub fn category_name(id: u32, cached: &HashMap<u32, String>) -> Option<String> {
    cached.get(&id).cloned().or_else(|| {
        CATEGORIES
            .iter()
            .find(|(known, _)| *known == id)
            .map(|(_, name)| (*name).to_string())
    })
}

/// A date as CurseForge writes it (`2026-11-27T20:48:11.7205866Z`, or without a zone); `None`
/// for its "never" (`0001-01-01T00:00:00`) and anything before 2000.
pub fn parse_date(text: &str) -> Option<DateTime<Utc>> {
    let text = text.trim();
    let date = DateTime::parse_from_rfc3339(text)
        .map(|d| d.with_timezone(&Utc))
        .or_else(|_| {
            NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f").map(|d| d.and_utc())
        })
        .ok()?;
    (date.timestamp() > 946_684_800).then_some(date)
}

/// A CurseForge instance id: hex digits and dashes (a GUID).
pub fn valid_guid(guid: &str) -> bool {
    !guid.is_empty() && guid.len() <= 64 && guid.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// The link that starts the instance in the CurseForge app.
pub fn launch_url(guid: &str) -> String {
    format!("curseforge://launch-game?instanceId={guid}&gameId={MINECRAFT}")
}

/// The full-size image of a CurseForge thumbnail
/// (`.../avatars/thumbnails/1389/739/256/256/x.png` -> `.../avatars/1389/739/x.png`).
pub fn full_size(thumbnail: &str) -> Option<String> {
    let (base, rest) = thumbnail.split_once("/avatars/thumbnails/")?;
    let parts: Vec<&str> = rest.split('/').collect();
    let [a, b, _w, _h, file] = parts.as_slice() else {
        return None;
    };
    Some(format!("{base}/avatars/{a}/{b}/{file}"))
}

/// `neoforge-21.1.250` -> `NeoForge`.
pub fn loader_name(loader: &str) -> Option<String> {
    let kind = loader.split('-').next()?.to_ascii_lowercase();
    Some(
        match kind.as_str() {
            "neoforge" => "NeoForge",
            "forge" => "Forge",
            "fabric" => "Fabric",
            "quilt" => "Quilt",
            _ => return None,
        }
        .to_string(),
    )
}

/// Reads one instance folder; `None` without a readable instance file, a valid guid, or when it
/// is not Minecraft's.
pub fn read_instance(dir: &str) -> Option<Instance> {
    let text = std::fs::read_to_string(format!("{dir}/{INSTANCE_FILE}")).ok()?;
    let file: InstanceFile = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    if !valid_guid(&file.guid) || file.game_type_id.is_some_and(|g| g != MINECRAFT) {
        return None;
    }
    Some(Instance {
        dir: dir.trim_end_matches('/').to_string(),
        file,
    })
}

/// Every instance below `<minecraft_dir>/Instances`, sorted by name; the same guid only once.
pub fn read_instances(minecraft_dir: &str) -> std::io::Result<Vec<Instance>> {
    let root = format!("{minecraft_dir}/Instances");
    let entries = match std::fs::read_dir(&root) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    let mut instances: Vec<Instance> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| read_instance(&format!("{root}/{}", e.file_name().into_string().ok()?)))
        .collect();
    instances.sort_by_cached_key(|i| (i.name().to_lowercase(), i.file.guid.clone()));
    let mut seen = std::collections::HashSet::new();
    instances.retain(|i| seen.insert(i.file.guid.to_ascii_lowercase()));
    Ok(instances)
}

impl Instance {
    pub fn name(&self) -> String {
        let name = self.file.name.trim();
        if name.is_empty() {
            self.dir.rsplit('/').next().unwrap_or_default().to_string()
        } else {
            name.to_string()
        }
    }

    /// The play action: the app's launch link, tracked by the process that runs in the instance
    /// folder or names it (`--gameDir`). The app starts Minecraft's Java there; matching
    /// `javaw.exe` by name would count any Java program.
    pub fn play_action(&self) -> PlayAction {
        PlayAction {
            tracking: TrackingMode::CommandLine,
            tracking_path: Some(self.dir.clone()),
            ..PlayAction::uri(launch_url(&self.file.guid))
        }
    }

    pub fn to_game(&self) -> ImportedGame {
        ImportedGame {
            install_dir: Some(self.dir.clone()),
            play_action: Some(self.play_action()),
            playtime_seconds: self.file.time_played.map(|ms| ms / 1000).filter(|&s| s > 0),
            last_played: self.file.last_played.as_deref().and_then(parse_date),
            ..ImportedGame::installed(self.file.guid.clone(), self.name())
        }
    }

    /// The custom image the user gave the instance, when the plugin can see it.
    pub fn image_file(&self, visible: PathMapper) -> Option<String> {
        self.file
            .profile_image_path
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .and_then(visible)
            .filter(|p| Path::new(p).is_file())
    }

    /// The modpack's image on CurseForge: full size first, then the thumbnail.
    pub fn image_urls(&self) -> Vec<String> {
        let Some(thumbnail) = self
            .file
            .installed_modpack
            .as_ref()
            .and_then(|m| m.thumbnail_url.as_deref())
            .filter(|u| u.starts_with("https://"))
        else {
            return Vec::new();
        };
        full_size(thumbnail)
            .into_iter()
            .chain(std::iter::once(thumbnail.to_string()))
            .collect()
    }

    /// What the instance file tells about the modpack: authors, categories, loader and Minecraft
    /// version, links. `None` for an instance with nothing to tell.
    pub fn metadata(&self, categories: &HashMap<u32, String>) -> Option<GameMetadata> {
        let modpack = self.file.installed_modpack.as_ref();
        let manifest = self.file.manifest.as_ref();
        let mut developers: Vec<String> = modpack
            .map(|m| {
                m.authors
                    .iter()
                    .map(|a| a.name.trim().to_string())
                    .collect()
            })
            .unwrap_or_default();
        developers.retain(|d| !d.is_empty());
        if developers.is_empty()
            && let Some(author) = manifest.and_then(|m| m.author.as_deref()).map(str::trim)
            && !author.is_empty()
        {
            developers.push(author.to_string());
        }
        let mut genres: Vec<String> = Vec::new();
        if let Some(modpack) = modpack {
            let primary = modpack.primary_category_id.into_iter();
            for id in primary.chain(modpack.category_ids.iter().copied()) {
                if let Some(name) = category_name(id, categories)
                    && !genres.contains(&name)
                {
                    genres.push(name);
                }
            }
        }
        let mut tags: Vec<String> = Vec::new();
        if let Some(loader) = self
            .file
            .base_mod_loader
            .as_ref()
            .and_then(|l| loader_name(&l.name))
        {
            tags.push(loader);
        }
        if let Some(version) = self
            .file
            .game_version
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            tags.push(format!("Minecraft {version}"));
        }
        let mut links = Vec::new();
        if let Some(modpack) = modpack {
            for (name, url) in [
                ("CurseForge", &modpack.website_url),
                ("Issues", &modpack.issues_url),
                ("Wiki", &modpack.wiki_url),
            ] {
                if let Some(url) = url
                    .as_deref()
                    .map(str::trim)
                    .filter(|u| u.starts_with("https://"))
                {
                    links.push(GameLink::new(name, url));
                }
            }
        }
        let description = manifest
            .and_then(|m| m.description.as_deref())
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .map(str::to_string);
        let metadata = GameMetadata {
            description,
            developers,
            genres,
            tags,
            links,
            ..GameMetadata::default()
        };
        (metadata != GameMetadata::default()).then_some(metadata)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const ATM: &str = r#"{"baseModLoader":{"name":"neoforge-21.1.250","minecraftVersion":"1.21.1"},
      "lastPlayed":"2026-11-27T21:30:00.5Z","playedCount":3,"timePlayed":5400000,
      "manifest":{"name":"ATM10SKY","version":"2.4.0","author":"ATM Team","description":null},
      "installedModpack":{"addonID":1298402,"name":"All the Mods 10: To the Sky",
        "authors":[{"id":36387323,"name":"ATMTeam"}],
        "webSiteURL":"https://www.curseforge.com/minecraft/modpacks/all-the-mods-10-sky",
        "issuesURL":"https://github.com/AllTheMods/All-the-mods-10-Sky/issues","wikiURL":"",
        "thumbnailUrl":"https://media.forgecdn.net/avatars/thumbnails/1389/739/256/256/638901033593272382.png",
        "categoryIds":[4736,4473,4472],"primaryCategoryId":4736},
      "profileImagePath":null,"guid":"f92bec02-7539-421d-82c4-aa3f826bd593","gameTypeID":432,
      "installPath":"C:\\elsewhere\\","name":"All the Mods 10 To the Sky   ATM10SKY",
      "gameVersion":"1.21.1","installedAddons":[{"x":1}]}"#;

    struct Temp(String);

    impl Temp {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "curseforge-instances-{}-{name}",
                std::process::id()
            ));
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
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn reads_the_instances_folder() {
        let t = Temp::new("scan");
        t.file(
            "Instances/All the Mods 10 To the Sky   ATM10SKY/minecraftinstance.json",
            ATM,
        );
        t.file(
            "Instances/Custom/minecraftinstance.json",
            "\u{feff}{\"guid\":\"0a0b\",\"name\":\"\",\"lastPlayed\":\"0001-01-01T00:00:00\",\"timePlayed\":0}",
        );
        // Not Minecraft, no guid, a copy with the same guid, no file: skipped.
        t.file(
            "Instances/Wow/minecraftinstance.json",
            r#"{"guid":"0c","gameTypeID":1}"#,
        );
        t.file(
            "Instances/Broken/minecraftinstance.json",
            r#"{"guid":"../x"}"#,
        );
        t.file(
            "Instances/Copy/minecraftinstance.json",
            &ATM.replace("All the Mods 10 To", "Zz"),
        );
        t.file("Instances/Empty/readme.txt", "");

        let found = read_instances(&t.0).unwrap();
        let names: Vec<String> = found.iter().map(Instance::name).collect();
        assert_eq!(names, ["All the Mods 10 To the Sky   ATM10SKY", "Custom"]);
        assert!(
            read_instances(&format!("{}/missing", t.0))
                .unwrap()
                .is_empty()
        );

        let game = found[0].to_game();
        assert_eq!(game.source_game_id, "f92bec02-7539-421d-82c4-aa3f826bd593");
        assert_eq!(
            game.install_dir,
            Some(format!(
                "{}/Instances/All the Mods 10 To the Sky   ATM10SKY",
                t.0
            )),
            "the folder found, not the installPath written in the file"
        );
        assert_eq!(game.playtime_seconds, Some(5400));
        assert_eq!(
            game.last_played.unwrap().to_rfc3339(),
            "2026-11-27T21:30:00.500+00:00"
        );
        let action = game.play_action.unwrap();
        assert_eq!(
            action.target,
            "curseforge://launch-game?instanceId=f92bec02-7539-421d-82c4-aa3f826bd593&gameId=432"
        );
        assert_eq!(action.tracking, TrackingMode::CommandLine);
        assert_eq!(
            action.tracking_path, game.install_dir,
            "the instance folder"
        );

        let custom = found[1].to_game();
        assert_eq!(custom.name, "Custom", "the folder name stands in");
        assert_eq!(custom.playtime_seconds, None);
        assert_eq!(custom.last_played, None, "0001-01-01 is never");
        assert_eq!(
            custom.play_action.unwrap().tracking_path.as_deref(),
            Some(format!("{}/Instances/Custom", t.0).as_str())
        );
        assert!(found[1].metadata(&HashMap::new()).is_none());
        assert!(found[1].image_urls().is_empty());
    }

    #[test]
    fn metadata_and_images_of_a_modpack() {
        let instance = Instance {
            dir: "/x".into(),
            file: serde_json::from_str(ATM).unwrap(),
        };
        let cached = HashMap::from([(4736, "Skyblock (cached)".to_string())]);
        let m = instance.metadata(&cached).unwrap();
        assert_eq!(m.developers, ["ATMTeam"]);
        assert_eq!(m.genres, ["Skyblock (cached)", "Magic", "Tech"]);
        assert_eq!(m.tags, ["NeoForge", "Minecraft 1.21.1"]);
        let links: Vec<&str> = m.links.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(links, ["CurseForge", "Issues"]);
        assert!(m.description.is_none());
        assert_eq!(
            instance.image_urls(),
            [
                "https://media.forgecdn.net/avatars/1389/739/638901033593272382.png",
                "https://media.forgecdn.net/avatars/thumbnails/1389/739/256/256/638901033593272382.png"
            ]
        );
    }

    #[test]
    fn a_custom_image_the_plugin_can_see() {
        let t = Temp::new("image");
        let image = t.file("pic.png", "png");
        let mut file: InstanceFile = serde_json::from_str(ATM).unwrap();
        file.profile_image_path = Some(image.clone());
        let instance = Instance {
            dir: "/x".into(),
            file,
        };
        assert_eq!(instance.image_file(|p| Some(p.to_string())), Some(image));
        assert_eq!(instance.image_file(|_| None), None);
    }

    #[test]
    fn category_names_from_the_app_cache() {
        let inner = serde_json::json!({ "clientState": { "queries": [
            { "queryKey": ["elerium-api", "catClasses:432"], "state": { "data": { "categories": [] } } },
            { "queryKey": ["elerium-api", "gameCats:432"], "state": { "data": {
                "0": { "id": 4736, "name": "Skyblock" }, "1": { "id": 99999, "name": "New" } } } },
            { "queryKey": ["elerium-api", "gameCats:669"], "state": { "data": [ { "id": 1, "name": "Other game" } ] } }
        ] } });
        let cache = serde_json::json!({ "elerium-api-query-cache": inner.to_string() }).to_string();
        let names = cached_categories(&cache);
        assert_eq!(names.len(), 2);
        assert_eq!(category_name(99999, &names).as_deref(), Some("New"));
        assert_eq!(
            category_name(4473, &names).as_deref(),
            Some("Magic"),
            "built in"
        );
        assert_eq!(category_name(1, &names), None);
        assert!(cached_categories("nope").is_empty());
    }

    #[test]
    fn helpers() {
        assert!(valid_guid("f92bec02-7539-421d-82c4-aa3f826bd593"));
        assert!(!valid_guid("") && !valid_guid("x&y=1"));
        assert_eq!(
            full_size("https://media.forgecdn.net/avatars/1/2/x.png"),
            None
        );
        assert_eq!(
            loader_name("fabric-0.16.9-1.21.1").as_deref(),
            Some("Fabric")
        );
        assert_eq!(loader_name("vanilla"), None);
        assert!(parse_date("2026-11-27T20:48:11.7205866Z").is_some());
        assert!(parse_date("2026-11-27T20:48:11").is_some());
        assert!(parse_date("garbage").is_none());
    }
}
