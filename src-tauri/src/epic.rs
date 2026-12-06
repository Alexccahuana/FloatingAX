use crate::config::{normalize_path_string, GameEntry};
use crate::icons::get_or_extract_icon;
use serde::Deserialize;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct EpicItemManifest {
    #[serde(rename = "bIsIncompleteInstall", default)]
    b_is_incomplete_install: bool,
    #[serde(rename = "bIsExecutable", default)]
    b_is_executable: bool,
    #[serde(default)]
    launch_executable: String,
    #[serde(default)]
    install_location: String,
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    app_name: String,
    #[serde(default)]
    catalog_namespace: String,
    #[serde(default)]
    catalog_item_id: String,
    #[serde(default)]
    main_game_app_name: String,
    #[serde(default)]
    app_categories: Vec<String>,
}

fn epic_manifests_dir() -> PathBuf {
    let base = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    base.join("Epic")
        .join("EpicGamesLauncher")
        .join("Data")
        .join("Manifests")
}

/// Scans installed Epic Games `.item` manifests on Windows and returns normalized `GameEntry` items.
pub fn scan_installed_epic_games() -> Vec<GameEntry> {
    let manifests_dir = epic_manifests_dir();
    if !manifests_dir.exists() {
        return Vec::new();
    }

    let Ok(rd) = fs::read_dir(&manifests_dir) else {
        return Vec::new();
    };

    let mut games = Vec::new();
    let mut seen_apps = HashSet::new();

    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_item = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("item"))
            .unwrap_or(false);
        if !is_item {
            continue;
        }

        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(item) = serde_json::from_str::<EpicItemManifest>(&raw) else {
            continue;
        };

        if item.b_is_incomplete_install || !item.b_is_executable {
            continue;
        }
        let launch_exe = item.launch_executable.trim();
        let app_name = item.app_name.trim();
        let display_name = item.display_name.trim();
        if launch_exe.is_empty() || app_name.is_empty() || display_name.is_empty() {
            continue;
        }
        if item.catalog_namespace.eq_ignore_ascii_case("ue") {
            continue;
        }

        let has_games_cat = item
            .app_categories
            .iter()
            .any(|c| c.eq_ignore_ascii_case("games"));
        let has_engine_or_plugin = item.app_categories.iter().any(|c| {
            let l = c.to_lowercase();
            l.contains("plugins") || l.contains("engines")
        });
        if !has_games_cat || has_engine_or_plugin {
            continue;
        }

        // Skip DLCs referencing another base app
        let main_app = item.main_game_app_name.trim();
        if !main_app.is_empty() && !main_app.eq_ignore_ascii_case(app_name) {
            continue;
        }

        let install_loc = item.install_location.trim();
        if install_loc.is_empty() || !Path::new(install_loc).exists() {
            continue;
        }

        if !seen_apps.insert(app_name.to_lowercase()) {
            continue;
        }

        let ns = item.catalog_namespace.trim();
        let cat_item_id = item.catalog_item_id.trim();
        let target = if !ns.is_empty() && !cat_item_id.is_empty() {
            format!(
                "com.epicgames.launcher://apps/{}%3A{}%3A{}?action=launch&silent=true",
                ns, cat_item_id, app_name
            )
        } else {
            format!(
                "com.epicgames.launcher://apps/{}?action=launch&silent=true",
                app_name
            )
        };

        let exe_path = Path::new(install_loc).join(launch_exe.replace('/', "\\"));
        let icon_path = if exe_path.exists() {
            get_or_extract_icon(&normalize_path_string(&exe_path))
        } else {
            None
        };

        games.push(GameEntry {
            id: format!("epic_{}", app_name),
            name: display_name.to_string(),
            category_id: "steam".to_string(),
            badge: "EPIC".to_string(),
            sub_badge: None,
            target,
            args: None,
            rom_path: None,
            emulator_preset: None,
            steam_app_id: None,
            cover_path: None,
            back_cover_path: None,
            spine_cover_path: None,
            box3d_cover_path: None,
            banner_path: None,
            launchbox_slug: None,
            icon_path,
            cover_manual: false,
            metadata: None,
        });
    }

    games.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    games
}
