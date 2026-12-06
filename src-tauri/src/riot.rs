use crate::config::{normalize_path_string, GameEntry};
use crate::icons::get_or_extract_icon;
use serde::Deserialize;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct RiotClientInstalls {
    #[serde(default)]
    rc_default: Option<String>,
    #[serde(default)]
    rc_live: Option<String>,
}

fn riot_metadata_dir() -> PathBuf {
    let base = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    base.join("Riot Games").join("Metadata")
}

fn find_riot_client_exe(install_root: Option<&str>) -> Option<PathBuf> {
    if let Some(root) = install_root {
        let candidate = Path::new(root)
            .join("Riot Client")
            .join("RiotClientServices.exe");
        if candidate.exists() {
            return Some(candidate);
        }
    }

    let base = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    let installs_json = base.join("Riot Games").join("RiotClientInstalls.json");
    if let Ok(raw) = fs::read_to_string(&installs_json) {
        if let Ok(parsed) = serde_json::from_str::<RiotClientInstalls>(&raw) {
            for opt in [parsed.rc_default, parsed.rc_live].into_iter().flatten() {
                let pb = PathBuf::from(opt.replace('/', "\\"));
                if pb.exists() {
                    return Some(pb);
                }
            }
        }
    }

    for fallback in [
        r"C:\Riot Games\Riot Client\RiotClientServices.exe",
        r"D:\Riot Games\Riot Client\RiotClientServices.exe",
    ] {
        let pb = PathBuf::from(fallback);
        if pb.exists() {
            return Some(pb);
        }
    }

    None
}

fn extract_yaml_field(content: &str, key: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(&format!("{}:", key)) {
            let val = rest.trim().trim_matches('"').trim_matches('\'').trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn display_name_for_product(product_id: &str) -> String {
    match product_id.to_lowercase().as_str() {
        "valorant" => "VALORANT".to_string(),
        "league_of_legends" => "League of Legends".to_string(),
        "bacon" => "Legends of Runeterra".to_string(),
        "lion" => "2XKO".to_string(),
        other => other
            .split('_')
            .filter(|w| !w.is_empty())
            .map(|w| {
                let mut chars = w.chars();
                match chars.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// Scans `%ProgramData%\Riot Games\Metadata\*.live` for installed Riot Games titles
/// (VALORANT, League of Legends, Legends of Runeterra, 2XKO) and builds unified `TIENDAS` entries.
pub fn scan_installed_riot_games() -> Vec<GameEntry> {
    let meta_dir = riot_metadata_dir();
    if !meta_dir.exists() {
        return Vec::new();
    }

    let Ok(rd) = fs::read_dir(&meta_dir) else {
        return Vec::new();
    };

    let mut raw_candidates: Vec<(String, PathBuf, String, Option<String>)> = Vec::new();
    let mut installed_paths: HashSet<String> = HashSet::new();

    for entry in rd.flatten() {
        let dir_path = entry.path();
        if !dir_path.is_dir() {
            continue;
        }
        let Some(folder_name) = dir_path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if folder_name.eq_ignore_ascii_case("Riot Client")
            || folder_name.ends_with(".game_patch")
            || folder_name.ends_with(".pbe")
        {
            continue;
        }
        let Some(product_id) = folder_name.strip_suffix(".live") else {
            continue;
        };
        if product_id.is_empty() {
            continue;
        }

        let settings_file = dir_path.join(format!("{}.product_settings.yaml", folder_name));
        if !settings_file.exists() {
            continue;
        }
        let Ok(yaml_raw) = fs::read_to_string(&settings_file) else {
            continue;
        };

        let Some(full_path_str) = extract_yaml_field(&yaml_raw, "product_install_full_path") else {
            continue;
        };
        let win_install_path = full_path_str.replace('/', "\\");
        if !Path::new(&win_install_path).exists() {
            continue;
        }

        let install_root =
            extract_yaml_field(&yaml_raw, "product_install_root").map(|r| r.replace('/', "\\"));

        installed_paths.insert(format!("{}:{}", product_id.to_lowercase(), win_install_path.to_lowercase()));
        raw_candidates.push((
            product_id.to_string(),
            dir_path,
            win_install_path,
            install_root,
        ));
    }

    let mut games = Vec::new();
    let mut seen_ids = HashSet::new();

    for (product_id, meta_subdir, win_install_path, install_root) in raw_candidates {
        let pid_lower = product_id.to_lowercase();
        // Skip teamfighttactics if it shares League of Legends' exact install path
        if pid_lower == "teamfighttactics" {
            let lol_key = format!("league_of_legends:{}", win_install_path.to_lowercase());
            if installed_paths.contains(&lol_key) {
                continue;
            }
        }
        if !seen_ids.insert(pid_lower.clone()) {
            continue;
        }

        let Some(client_exe) = find_riot_client_exe(install_root.as_deref()) else {
            continue;
        };

        let ico_path = meta_subdir.join(format!("{}.live.ico", product_id));
        let icon_path = if ico_path.exists() {
            get_or_extract_icon(&normalize_path_string(&ico_path))
        } else {
            None
        }
        .or_else(|| get_or_extract_icon(&normalize_path_string(&client_exe)));

        games.push(GameEntry {
            id: format!("riot_{}", product_id),
            name: display_name_for_product(&product_id),
            category_id: "steam".to_string(),
            badge: "RIOT".to_string(),
            sub_badge: None,
            target: normalize_path_string(&client_exe),
            args: Some(format!(
                "--launch-product={} --launch-patchline=live",
                product_id
            )),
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
