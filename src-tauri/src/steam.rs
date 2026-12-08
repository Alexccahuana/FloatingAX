use crate::config::GameEntry;
use crate::covers::{
    cache_cover_from_file, cache_cover_from_url, fetch_steam_vertical_cover_urls,
};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[cfg(windows)]
use winreg::{enums::*, RegKey};

const IGNORED_STEAM_APPIDS: &[u32] = &[
    228980, // Steamworks Common Redistributables
    250820, // SteamVR
    1070560, // Steam Linux Runtime
    1391110, // Steam Linux Runtime - Soldier
    1628350, // Steam Linux Runtime - Sniper
];

/// Locates the root Steam installation path on Windows via Registry + standard fallbacks.
pub fn find_steam_root() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Ok(hkcu) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam") {
            if let Ok(p) = hkcu.get_value::<String, _>("SteamPath") {
                let pb = PathBuf::from(p.replace('/', "\\"));
                if pb.exists() {
                    return Some(pb);
                }
            }
        }
        if let Ok(hklm) =
            RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey("SOFTWARE\\WOW6432Node\\Valve\\Steam")
        {
            if let Ok(p) = hklm.get_value::<String, _>("InstallPath") {
                let pb = PathBuf::from(p.replace('/', "\\"));
                if pb.exists() {
                    return Some(pb);
                }
            }
        }
    }

    for candidate in [
        r"C:\Program Files (x86)\Steam",
        r"C:\Program Files\Steam",
        r"D:\Steam",
    ] {
        let pb = PathBuf::from(candidate);
        if pb.exists() {
            return Some(pb);
        }
    }
    None
}

/// Extracts quoted string tokens from Valve VDF / ACF files.
fn tokenize_vdf_strings(content: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = content.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '"' {
            let mut val = String::new();
            while let Some(nc) = chars.next() {
                if nc == '\\' {
                    if let Some(esc) = chars.next() {
                        match esc {
                            '\\' => val.push('\\'),
                            '"' => val.push('"'),
                            'n' => val.push('\n'),
                            't' => val.push('\t'),
                            other => {
                                val.push('\\');
                                val.push(other);
                            }
                        }
                    }
                } else if nc == '"' {
                    break;
                } else {
                    val.push(nc);
                }
            }
            tokens.push(val);
        }
    }
    tokens
}

fn discover_library_folders(steam_root: &Path) -> Vec<PathBuf> {
    let mut libs = Vec::new();
    let mut seen = HashSet::new();

    let mut push_unique = |p: PathBuf| {
        let key = p.to_string_lossy().to_lowercase();
        if p.exists() && seen.insert(key) {
            libs.push(p);
        }
    };

    push_unique(steam_root.to_path_buf());

    let vdf_path = steam_root.join("steamapps").join("libraryfolders.vdf");
    if let Ok(raw) = fs::read_to_string(&vdf_path) {
        let tokens = tokenize_vdf_strings(&raw);
        let mut i = 0;
        while i + 1 < tokens.len() {
            if tokens[i].eq_ignore_ascii_case("path") {
                push_unique(PathBuf::from(&tokens[i + 1]));
                i += 2;
                continue;
            }
            i += 1;
        }
    }

    libs
}

fn parse_acf_manifest(acf_path: &Path) -> Option<(u32, String)> {
    let raw = fs::read_to_string(acf_path).ok()?;
    let tokens = tokenize_vdf_strings(&raw);

    let mut app_id: Option<u32> = None;
    let mut name: Option<String> = None;

    let mut i = 0;
    while i + 1 < tokens.len() {
        let key = &tokens[i];
        let val = &tokens[i + 1];
        if key.eq_ignore_ascii_case("appid") && app_id.is_none() {
            app_id = val.parse::<u32>().ok();
            i += 2;
            continue;
        } else if key.eq_ignore_ascii_case("name") && name.is_none() {
            name = Some(val.trim().to_string());
            i += 2;
            continue;
        }
        i += 1;
    }

    let id = app_id?;
    let title = name.filter(|s| !s.is_empty())?;
    if IGNORED_STEAM_APPIDS.contains(&id) {
        return None;
    }
    let lower = title.to_lowercase();
    if lower.contains("steamworks common redistributables") || lower.starts_with("proton ") {
        return None;
    }

    Some((id, title))
}

/// Searches local Steam `userdata/*/config/grid` and `appcache/librarycache` (both legacy flat
/// and modern nested `<appid>/<hash>/library_600x900*.jpg` layouts) before falling back to Steam CDN.
fn resolve_steam_cover(steam_root: &Path, app_id: u32) -> Option<String> {
    let cache_key = format!("steam_app_{}", app_id);

    // 1. Custom user grid `<SteamPath>/userdata/*/config/grid/<appid>p.{png,jpg,webp}`
    let userdata_dir = steam_root.join("userdata");
    if userdata_dir.exists() {
        if let Ok(users) = fs::read_dir(&userdata_dir) {
            for user in users.flatten() {
                let grid_dir = user.path().join("config").join("grid");
                for ext in ["png", "jpg", "jpeg", "webp"] {
                    let custom = grid_dir.join(format!("{}p.{}", app_id, ext));
                    if custom.exists() {
                        if let Ok(saved) = cache_cover_from_file(&custom, Some(&cache_key)) {
                            return Some(saved);
                        }
                    }
                }
            }
        }
    }

    let libcache = steam_root.join("appcache").join("librarycache");
    if libcache.exists() {
        // 2. Classic flat path `<appid>_library_600x900.jpg`
        for suffix in ["_library_600x900.jpg", "_library_600x900.png"] {
            let flat = libcache.join(format!("{}{}", app_id, suffix));
            if flat.exists() {
                if let Ok(saved) = cache_cover_from_file(&flat, Some(&cache_key)) {
                    return Some(saved);
                }
            }
        }

        // 3. Modern nested folder `<SteamPath>/appcache/librarycache/<appid>/**/library_600x900*.{jpg,png}`
        let app_cache_dir = libcache.join(app_id.to_string());
        if app_cache_dir.exists() {
            let mut best_match: Option<PathBuf> = None;
            for entry in WalkDir::new(&app_cache_dir)
                .max_depth(3)
                .into_iter()
                .filter_map(Result::ok)
            {
                let p = entry.path();
                if !p.is_file() {
                    continue;
                }
                let fname = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if fname == "library_600x900.jpg"
                    || fname == "library_600x900.png"
                    || fname == "library_capsule.jpg"
                    || fname == "library_capsule.png"
                {
                    best_match = Some(p.to_path_buf());
                    break;
                }
                if (fname.contains("library_600x900") || fname.contains("library_capsule"))
                    && !fname.contains("_2x")
                {
                    best_match = Some(p.to_path_buf());
                }
            }
            if let Some(found) = best_match {
                if let Ok(saved) = cache_cover_from_file(&found, Some(&cache_key)) {
                    return Some(saved);
                }
            }
        }
    }

    // 4. Fallback to official Steam CDN (hashed modern assets + classic fallback)
    resolve_steam_cdn_cover(app_id, &cache_key)
}

fn resolve_steam_cdn_cover(app_id: u32, cache_key: &str) -> Option<String> {
    if let Some(hashed_url) = fetch_steam_vertical_cover_urls(&[app_id]).remove(&app_id) {
        if let Ok(saved) = cache_cover_from_url(&hashed_url, Some(cache_key)) {
            return Some(saved);
        }
    }
    for cdn_url in [
        format!(
            "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{}/library_600x900.jpg",
            app_id
        ),
        format!(
            "https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/{}/library_600x900.jpg",
            app_id
        ),
        format!(
            "https://steamcdn-a.akamaihd.net/steam/apps/{}/library_600x900.jpg",
            app_id
        ),
    ] {
        if let Ok(saved) = cache_cover_from_url(&cdn_url, Some(cache_key)) {
            return Some(saved);
        }
    }
    None
}

/// Resolves a Steam vertical cover (`library_600x900.jpg` / `library_capsule.jpg`) using local
/// Steam cache if installed, or directly via Steam's official CDN (used when importing Steam `.url` shortcuts manually).
pub fn resolve_steam_cover_standalone(app_id: u32) -> Option<String> {
    if let Some(root) = find_steam_root() {
        return resolve_steam_cover(&root, app_id);
    }
    let cache_key = format!("steam_app_{}", app_id);
    resolve_steam_cdn_cover(app_id, &cache_key)
}

/// Scans all installed Steam libraries on Windows and returns normalized `GameEntry` items.
pub fn scan_installed_steam_games() -> Vec<GameEntry> {
    let Some(steam_root) = find_steam_root() else {
        return Vec::new();
    };

    let mut games = Vec::new();
    let mut seen_ids = HashSet::new();

    for lib in discover_library_folders(&steam_root) {
        let steamapps = lib.join("steamapps");
        let Ok(entries) = fs::read_dir(&steamapps) else {
            continue;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            let fname = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
                continue;
            }

            if let Some((app_id, name)) = parse_acf_manifest(&path) {
                if !seen_ids.insert(app_id) {
                    continue;
                }
                let cover_path = resolve_steam_cover(&steam_root, app_id);
                games.push(GameEntry {
                    id: format!("steam_{}", app_id),
                    name,
                    category_id: "steam".to_string(),
                    badge: "STEAM".to_string(),
                    sub_badge: None,
                    target: format!("steam://rungameid/{}", app_id),
                    args: None,
                    rom_path: None,
                    emulator_preset: None,
                    steam_app_id: Some(app_id),
                    cover_path,
                    back_cover_path: None,
                    spine_cover_path: None,
                    box3d_cover_path: None,
                    banner_path: None,
                    launchbox_slug: None,
                    icon_path: None,
                    cover_manual: false,
                    metadata: None,
                });
            }
        }
    }

    games.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    games
}
