use crate::config::{make_item_id, normalize_path_string, AppConfig, GameEntry};
use crate::covers::normalize_search_query;
use crate::icons::get_or_extract_icon;
use crate::steam::scan_installed_steam_games;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[cfg(windows)]
use windows::{
    core::{Interface, PCWSTR},
    Win32::{
        Foundation::HWND,
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ,
        },
        UI::Shell::{
            FileOpenDialog, IFileOpenDialog, IShellLinkW, ShellLink, FOS_FILEMUSTEXIST,
            FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
        },
    },
};

const JUNK_EXE_SUBSTRINGS: &[&str] = &[
    "unins",
    "uninstall",
    "desinstalar",
    "unitycrashhandler",
    "crashhandler",
    "crashreport",
    "crashsender",
    "bugreport",
    "ue4prereq",
    "ueprereq",
    "prereqsetup",
    "vcredist",
    "vc_redist",
    "dxsetup",
    "dxwebsetup",
    "directx",
    "dotnet",
    "oalinst",
    "physx",
    "redist",
    "setup",
    "installer",
    "updater",
    "patcher",
    "benchmark",
    "dedicatedserver",
    "eosbootstrapper",
    "easyanticheat",
    "battleye",
    "cefprocess",
    "subprocess",
    "steamerrorreporter",
];

/// Cleans raw executable, shortcut, folder, or ROM names into human-friendly game titles.
pub fn clean_game_title(path: &Path) -> String {
    let raw = if path.is_dir() {
        path.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Juego")
            .trim()
    } else {
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Juego")
            .trim()
    };

    let mut stripped = String::with_capacity(raw.len());
    let mut paren_depth = 0i32;
    let mut bracket_depth = 0i32;
    for ch in raw.chars() {
        match ch {
            '(' => paren_depth += 1,
            ')' => paren_depth = (paren_depth - 1).max(0),
            '[' => bracket_depth += 1,
            ']' => bracket_depth = (bracket_depth - 1).max(0),
            _ if paren_depth == 0 && bracket_depth == 0 => stripped.push(ch),
            _ => {}
        }
    }

    let spaced = stripped
        .replace('_', " ")
        .replace(" - Shortcut", "")
        .replace(" - Acceso directo", "")
        .replace(" — ", " ");

    let noise_tokens = [
        "x64",
        "x86",
        "win64",
        "win32",
        "dx11",
        "dx12",
        "shipping",
        "portable",
        "repack",
        "gog",
        "fitgirl",
    ];

    let words: Vec<&str> = spaced
        .split_whitespace()
        .filter(|w| {
            let lw = w.to_lowercase();
            if noise_tokens.contains(&lw.as_str()) {
                return false;
            }
            if lw.starts_with('v') && lw.len() <= 5 && lw[1..].chars().all(|c| c.is_ascii_digit())
            {
                return false;
            }
            true
        })
        .collect();

    let joined = words.join(" ");
    let base = if joined.trim().is_empty() {
        raw.to_string()
    } else {
        joined
    };

    // Expand known shorthand shortcut names like "Play SSBU" -> "Super Smash Bros. Ultimate"
    normalize_search_query(&base)
}

fn is_junk_executable(exe_path: &Path) -> bool {
    let stem = exe_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    if stem.is_empty() {
        return true;
    }
    if JUNK_EXE_SUBSTRINGS.iter().any(|junk| stem.contains(junk)) {
        return true;
    }
    let full_lower = exe_path.to_string_lossy().to_lowercase();
    if full_lower.contains("\\_commonredist\\")
        || full_lower.contains("\\redist\\")
        || full_lower.contains("\\__installer\\")
    {
        return true;
    }
    false
}

/// Reads target path + arguments + working directory inside a `.lnk` or `.bat` file to detect underlying emulators/ROMs!
fn inspect_shortcut_clues(path: &Path) -> String {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext == "bat" || ext == "cmd" || ext == "url" {
        return fs::read_to_string(path).unwrap_or_default().to_lowercase();
    }

    #[cfg(windows)]
    if ext == "lnk" {
        unsafe {
            let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let should_uninit = hr.is_ok();
            let mut combined = String::new();

            if let Ok(link) =
                CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER)
            {
                if let Ok(persist) = link.cast::<IPersistFile>() {
                    let wide: Vec<u16> = path
                        .to_string_lossy()
                        .encode_utf16()
                        .chain(std::iter::once(0))
                        .collect();
                    if persist.Load(PCWSTR(wide.as_ptr()), STGM_READ).is_ok() {
                        let mut buf = [0u16; 1024];
                        if link.GetPath(&mut buf, std::ptr::null_mut(), 0).is_ok() {
                            let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
                            combined.push_str(&String::from_utf16_lossy(&buf[..len]));
                            combined.push(' ');
                        }
                        let mut arg_buf = [0u16; 1024];
                        if link.GetArguments(&mut arg_buf).is_ok() {
                            let len = arg_buf.iter().position(|&c| c == 0).unwrap_or(0);
                            combined.push_str(&String::from_utf16_lossy(&arg_buf[..len]));
                            combined.push(' ');
                        }
                        let mut dir_buf = [0u16; 1024];
                        if link.GetWorkingDirectory(&mut dir_buf).is_ok() {
                            let len = dir_buf.iter().position(|&c| c == 0).unwrap_or(0);
                            combined.push_str(&String::from_utf16_lossy(&dir_buf[..len]));
                        }
                    }
                }
            }

            if should_uninit {
                CoUninitialize();
            }
            return combined.to_lowercase();
        }
    }

    String::new()
}

/// Infers `(top_right_badge, bottom_right_sub_badge)` for any game, port, emulator, or launcher!
pub fn infer_badges_for_entry(path: &Path, display_name: &str, category_id: &str) -> (String, Option<String>) {
    let fname = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let name_lower = display_name.to_lowercase();
    let clues = inspect_shortcut_clues(path);
    let hay = format!("{} {} {}", fname, name_lower, clues);

    if category_id == "steam" {
        let store_badge = if hay.contains("steam://") || hay.contains("steampowered") {
            "STEAM"
        } else if hay.contains("com.epicgames.launcher")
            || hay.contains("epicgames")
            || hay.contains("fortnite")
        {
            "EPIC"
        } else if hay.contains("riotclient")
            || hay.contains("valorant")
            || hay.contains("league_of_legends")
            || hay.contains("league of legends")
        {
            "RIOT"
        } else if hay.contains("ea desktop")
            || hay.contains("eadestiny")
            || hay.contains("origin")
            || hay.contains("ea sports")
            || hay.contains("link2ea")
        {
            "EA"
        } else if hay.contains("rockstar")
            || hay.contains("grand theft auto")
            || hay.contains("red dead")
        {
            "ROCKSTAR"
        } else if hay.contains("gog.com") || hay.contains("galaxyclient") {
            "GOG"
        } else if hay.contains("ubisoft") || hay.contains("uplay") {
            "UBISOFT"
        } else if hay.contains("xbox") || hay.contains("gamingservices") {
            "XBOX"
        } else if ext == "exe" {
            "PC"
        } else {
            "STEAM"
        };
        return (store_badge.to_string(), None);
    }

    // Detect specific console origin first
    let detected_console: Option<&str> = if name_lower.contains("crash")
        && name_lower.contains("team racing")
    {
        Some("PS4")
    } else if name_lower.contains("melee")
        || hay.contains("ssbm")
        || hay.contains("gamecube")
        || hay.contains(".gcm")
    {
        Some("GCN")
    } else if name_lower.contains("brawl")
        || hay.contains(".wbfs")
        || hay.contains("nintendo wii")
    {
        Some("WII")
    } else if hay.contains("ryujinx")
        || hay.contains("yuzu")
        || hay.contains("suyu")
        || hay.contains("sudachi")
        || hay.contains("citron")
        || hay.contains("eden")
        || hay.contains("squirrel")
        || hay.contains(".nsp")
        || hay.contains(".xci")
        || name_lower.contains("smash bros")
        || name_lower.contains("ssbu")
        || name_lower.contains("zelda")
        || name_lower.contains("mario")
    {
        Some("SWITCH 1")
    } else if hay.contains("shadps4") || hay.contains("fpps4") || hay.contains("ps4") {
        Some("PS4")
    } else if hay.contains("rpcs3") || hay.contains("ps3") {
        Some("PS3")
    } else if hay.contains("pcsx2") || hay.contains("ps2") {
        Some("PS2")
    } else if hay.contains("cemu") || hay.contains(".wua") || hay.contains(".rpx") || hay.contains("wiiu") {
        Some("WII U")
    } else if hay.contains("dolphin") || hay.contains(".rvz") {
        Some("GCN")
    } else if hay.contains("ppsspp") || hay.contains(".cso") {
        Some("PSP")
    } else if hay.contains("duckstation") {
        Some("PS1")
    } else if hay.contains("mgba") || hay.contains("visualboy") || ext == "gba" {
        Some("GBA")
    } else if hay.contains("xenia") {
        Some("X360")
    } else if hay.contains("retroarch") {
        Some("MULTI")
    } else {
        None
    };

    if category_id == "ports" {
        // In PORTS / PC: bottom-right is ALWAYS "PORT"; top-right is Console (colored!) or empty if pure PC game
        let top = detected_console.unwrap_or("").to_string();
        return (top, Some("PORT".to_string()));
    }

    if category_id == "emulators" {
        if let Some(console) = detected_console {
            return (console.to_string(), None);
        }
        // Detect PC Game Launchers vs Gaming Utilities (Photo 3!)
        let is_launcher = [
            "steam",
            "epic",
            "riot",
            "rockstar",
            "curseforge",
            "modrinth",
            "lunar",
            "gog",
            "ubisoft",
            "battle.net",
            "battlenet",
            "ea app",
            "playnite",
            "google play",
            "roblox",
        ]
        .iter()
        .any(|kw| hay.contains(kw));

        if is_launcher {
            return ("LAUNCHER".to_string(), None);
        }
        return ("APP".to_string(), None);
    }

    let fallback = detected_console
        .map(|s| s.to_string())
        .unwrap_or_else(|| category_id.to_uppercase().chars().take(6).collect());
    (fallback, None)
}

fn find_best_exe_in_game_folder(game_dir: &Path) -> Option<PathBuf> {
    let folder_title = clean_game_title(game_dir).to_lowercase();
    let folder_compact: String = folder_title
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();

    let mut best: Option<(i64, PathBuf)> = None;

    for entry in WalkDir::new(game_dir)
        .max_depth(4)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if ext != "exe" || is_junk_executable(p) {
            continue;
        }

        let depth = entry.depth();
        let size_mb = fs::metadata(p)
            .map(|m| (m.len() / (1024 * 1024)) as i64)
            .unwrap_or(0);

        let exe_stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        let exe_compact: String = exe_stem
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();

        let mut score: i64 = match depth {
            1 => 500,
            2 => 200,
            _ => 50,
        };

        if !folder_compact.is_empty() && !exe_compact.is_empty() {
            if exe_compact == folder_compact {
                score += 600;
            } else if exe_compact.contains(&folder_compact)
                || folder_compact.contains(&exe_compact)
            {
                score += 350;
            }
        }

        if exe_stem.contains("config") || exe_stem.contains("settings") || exe_stem.contains("server")
        {
            score -= 400;
        }

        score += size_mb.min(250);

        match &best {
            Some((best_score, _)) if *best_score >= score => {}
            _ => best = Some((score, p.to_path_buf())),
        }
    }

    best.map(|(_, pb)| pb)
}

/// Checks if a directory looks like a single installed game's internal directory
/// (so we don't import helper executables alongside the main game exe).
fn looks_like_single_game_install_dir(dir: &Path) -> bool {
    if dir.join("UnityPlayer.dll").exists()
        || dir.join("steam_api64.dll").exists()
        || dir.join("steam_api.dll").exists()
        || dir.join("MonoBleedingEdge").is_dir()
        || (dir.join("Engine").is_dir() && dir.join("Engine").join("Binaries").is_dir())
    {
        return true;
    }
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_lowercase();
            if e.path().is_dir() && name.ends_with("_data") {
                return true;
            }
            if name.ends_with(".pak") || name == "data.win" {
                return true;
            }
        }
    }
    false
}

/// Smart folder importer supporting:
/// 1) Folders full of `.lnk`, `.url`, `.bat`, and standalone `.exe` shortcuts/launchers (like `JUEGOS PORT` or `EMULADORES Y LAUNCHERS`!)
/// 2) Single installed game folders (`D:\Games\Hollow Knight`)
/// 3) Parent library folders containing multiple game subfolders (`D:\Games\*`)
pub fn scan_games_directory(selected_dir: &Path, category_id: &str) -> Vec<GameEntry> {
    if !selected_dir.is_dir() {
        return Vec::new();
    }

    // If this folder itself is clearly a single game's engine root, return just its 1 main .exe
    if looks_like_single_game_install_dir(selected_dir) {
        if let Some(best_exe) = find_best_exe_in_game_folder(selected_dir) {
            let mut entry = build_port_or_app_entry(&best_exe, category_id);
            let clean_folder = clean_game_title(selected_dir);
            let (badge, sub_badge) = infer_badges_for_entry(&best_exe, &clean_folder, category_id);
            entry.name = clean_folder;
            entry.badge = badge;
            entry.sub_badge = sub_badge;
            return vec![entry];
        }
    }

    let mut entries: Vec<GameEntry> = Vec::new();
    let mut root_executables: Vec<PathBuf> = Vec::new();
    let mut child_dirs: Vec<PathBuf> = Vec::new();

    if let Ok(rd) = fs::read_dir(selected_dir) {
        for item in rd.flatten() {
            let p = item.path();
            if p.is_dir() {
                child_dirs.push(p);
                continue;
            }
            if !p.is_file() {
                continue;
            }
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();

            match ext.as_str() {
                "lnk" | "url" | "bat" | "cmd" => {
                    let name_low = p
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_lowercase();
                    if !name_low.contains("uninstall") && !name_low.contains("desinstalar") {
                        entries.push(build_port_or_app_entry(&p, category_id));
                    }
                }
                "exe" => {
                    if !is_junk_executable(&p) {
                        root_executables.push(p);
                    }
                }
                _ => {}
            }
        }
    }

    // Add standalone .exe files found directly inside the chosen folder
    if root_executables.len() == 1 && entries.is_empty() && child_dirs.is_empty() {
        let exe = &root_executables[0];
        let mut entry = build_port_or_app_entry(exe, category_id);
        entry.name = clean_game_title(exe);
        entries.push(entry);
    } else {
        for exe in root_executables {
            entries.push(build_port_or_app_entry(&exe, category_id));
        }
    }

    // Also scan immediate child subfolders (e.g. game subfolders inside `JUEGOS PORT` or `D:\Juegos`)
    for sub in child_dirs {
        let sub_name_low = sub
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        if sub_name_low.starts_with('.') || sub_name_low == "redist" || sub_name_low == "_commonredist" {
            continue;
        }
        // Check if subfolder has .lnk shortcuts directly, or a main game .exe
        if let Some(best_exe) = find_best_exe_in_game_folder(&sub) {
            // Skip if a root .lnk already launches something with the exact same title
            let sub_title = clean_game_title(&sub);
            let already_covered = entries
                .iter()
                .any(|e| e.name.eq_ignore_ascii_case(&sub_title));
            if !already_covered {
                let mut entry = build_port_or_app_entry(&best_exe, category_id);
                let (badge, sub_badge) = infer_badges_for_entry(&best_exe, &sub_title, category_id);
                entry.name = sub_title;
                entry.badge = badge;
                entry.sub_badge = sub_badge;
                entries.push(entry);
            }
        }
    }

    entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    entries
}

/// Unified store sync: scans Steam, Epic Games, Riot Games, and Microsoft Store / Xbox into the `"steam"` (`TIENDAS`) tab.
/// Preserves manually added store games and user name/cover customizations.
/// Returns `(id, name)` pairs for entries that still need automatic cover fetching.
pub fn sync_all_stores_into_config(cfg: &mut AppConfig) -> Vec<(String, String)> {
    let mut synced = scan_installed_steam_games();
    synced.extend(crate::epic::scan_installed_epic_games());
    synced.extend(crate::riot::scan_installed_riot_games());
    synced.extend(crate::msstore::scan_installed_msstore_games());

    let existing_store_games: Vec<GameEntry> = cfg
        .games
        .iter()
        .filter(|g| g.category_id == "steam" || g.category_id == "epic")
        .cloned()
        .collect();

    // Remove auto-synced and legacy epic entries; keep manual entries temporarily to preserve non-colliding ones
    cfg.games
        .retain(|g| g.category_id != "steam" && g.category_id != "epic");

    let mut synced_keys: std::collections::HashSet<String> = std::collections::HashSet::new();

    for mut fresh in synced {
        let key = game_name_key(&fresh.name);
        if !key.is_empty() && !synced_keys.insert(key.clone()) {
            continue;
        }
        if let Some(prev) = existing_store_games.iter().find(|e| {
            e.id == fresh.id
                || (fresh.steam_app_id.is_some() && e.steam_app_id == fresh.steam_app_id)
                || (!key.is_empty() && game_name_key(&e.name) == key)
        }) {
            fresh.name = prev.name.clone();
            fresh.cover_manual = prev.cover_manual;
            if let Some(ref custom_cover) = prev.cover_path {
                if Path::new(&custom_cover.replace('/', "\\")).exists() {
                    fresh.cover_path = Some(custom_cover.clone());
                }
            }
        }
        cfg.games.push(fresh);
    }

    // Re-attach manually added store games (e.g. EA FC 24, GTA V Enhanced, Cuphead .url, etc.)
    for mut manual in existing_store_games {
        let is_auto_id = manual.id.starts_with("steam_")
            || manual.id.starts_with("epic_")
            || manual.id.starts_with("riot_")
            || manual.id.starts_with("msstore_");
        if is_auto_id {
            continue;
        }
        let key = game_name_key(&manual.name);
        if !key.is_empty() && synced_keys.contains(&key) {
            continue;
        }
        manual.category_id = "steam".to_string();
        manual.sub_badge = None;
        if !key.is_empty() {
            synced_keys.insert(key);
        }
        cfg.games.push(manual);
    }

    dedupe_games(&mut cfg.games);

    cfg.games
        .iter()
        .filter(|g| wants_auto_cover(g))
        .map(|g| (g.id.clone(), g.name.clone()))
        .collect()
}

fn extract_steam_appid_from_url_file(path: &Path) -> Option<u32> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if ext != "url" {
        return None;
    }
    let raw = fs::read_to_string(path).ok()?;
    let lower = raw.to_lowercase();
    let idx = lower.find("steam://rungameid/")?;
    let rest = &raw[idx + "steam://rungameid/".len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u32>().ok()
}

pub fn build_port_or_app_entry(path: &Path, category_id: &str) -> GameEntry {
    let name = clean_game_title(path);
    let (mut badge, sub_badge) = infer_badges_for_entry(path, &name, category_id);
    let normalized = if let Some(shell_target) =
        crate::msstore::resolve_xboxgames_exe_to_shell_target(path)
    {
        if category_id == "steam" {
            badge = "MS STORE".to_string();
        }
        shell_target
    } else {
        normalize_path_string(path)
    };
    let icon_path = get_or_extract_icon(&normalized);

    let mut steam_app_id = None;
    let mut cover_path = None;
    if category_id == "steam" {
        if let Some(appid) = extract_steam_appid_from_url_file(path) {
            steam_app_id = Some(appid);
            badge = "STEAM".to_string();
            cover_path = crate::steam::resolve_steam_cover_standalone(appid);
        }
    }

    GameEntry {
        id: make_item_id(&normalized),
        name,
        category_id: category_id.to_string(),
        badge,
        sub_badge,
        target: normalized,
        args: None,
        rom_path: None,
        emulator_preset: None,
        steam_app_id,
        cover_path,
        back_cover_path: None,
        spine_cover_path: None,
        box3d_cover_path: None,
        banner_path: None,
        launchbox_slug: None,
        icon_path,
        cover_manual: false,
        metadata: None,
    }
}

/// Compact key used to detect the same game added twice (same name inside the same tab).
pub fn game_name_key(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// True if `candidate` is already present in `games` (same tab and same file OR same game name).
pub fn is_duplicate_game(games: &[GameEntry], candidate: &GameEntry) -> bool {
    let key = game_name_key(&candidate.name);
    games.iter().any(|g| {
        g.category_id == candidate.category_id
            && ((g.target.eq_ignore_ascii_case(&candidate.target)
                && g.rom_path == candidate.rom_path)
                || (!key.is_empty() && game_name_key(&g.name) == key))
    })
}

/// Removes duplicated entries (keeps the first one, inheriting a cover from the removed copy if needed).
pub fn dedupe_games(games: &mut Vec<GameEntry>) -> bool {
    let mut kept: Vec<GameEntry> = Vec::with_capacity(games.len());
    let mut changed = false;
    for g in games.drain(..) {
        if let Some(existing) = kept.iter_mut().find(|k| {
            k.category_id == g.category_id
                && ((k.target.eq_ignore_ascii_case(&g.target) && k.rom_path == g.rom_path)
                    || game_name_key(&k.name) == game_name_key(&g.name))
        }) {
            if existing.cover_path.is_none() && g.cover_path.is_some() {
                existing.cover_path = g.cover_path.clone();
                existing.cover_manual = g.cover_manual;
            }
            changed = true;
            continue;
        }
        kept.push(g);
    }
    *games = kept;
    changed
}

pub fn is_cover_eligible_game(g: &GameEntry) -> bool {
    let b = g.badge.trim().to_uppercase();
    if b == "LAUNCHER" || b == "APP" {
        return false;
    }
    if g.category_id == "emulators" {
        return g
            .rom_path
            .as_ref()
            .map(|r| !r.trim().is_empty())
            .unwrap_or(false);
    }
    true
}

/// Decides whether a game card should get an automatic cover search.
/// Launchers/apps/emulators keep their normal icon (only ROM entries and games get box art).
pub fn wants_auto_cover(g: &GameEntry) -> bool {
    if g.cover_manual || g.cover_path.is_some() {
        return false;
    }
    is_cover_eligible_game(g)
}

/// True when a game can be enriched from LaunchBox (missing cover/back/spine/metadata or untranslated metadata).
pub fn wants_launchbox_enrichment(g: &GameEntry) -> bool {
    if !is_cover_eligible_game(g) {
        return false;
    }
    if g.cover_path.is_none() && !g.cover_manual {
        return true;
    }
    if let Some(ref meta) = g.metadata {
        if !meta.translated_es {
            return true;
        }
    }
    g.metadata.is_none()
        || (g.launchbox_slug.is_none()
            && (g.back_cover_path.is_none()
                || g.spine_cover_path.is_none()
                || g.box3d_cover_path.is_none()
                || g.banner_path.is_none()))
}

pub fn pick_single_file_native(owner_hwnd: isize) -> Option<PathBuf> {
    #[cfg(windows)]
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = hr.is_ok();
        let owner = HWND(owner_hwnd as *mut core::ffi::c_void);
        let mut out: Option<PathBuf> = None;

        if let Ok(dialog) =
            CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
        {
            if let Ok(opts) = dialog.GetOptions() {
                let _ = dialog.SetOptions(opts | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM);
            }
            if dialog.Show(owner).is_ok() {
                if let Ok(item) = dialog.GetResult() {
                    if let Ok(pwstr) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                        if let Ok(s) = pwstr.to_string() {
                            out = Some(PathBuf::from(s));
                        }
                        CoTaskMemFree(Some(pwstr.0 as *const _));
                    }
                }
            }
        }

        if should_uninit {
            CoUninitialize();
        }
        out
    }

    #[cfg(not(windows))]
    {
        let _ = owner_hwnd;
        None
    }
}

pub fn pick_folder_native(owner_hwnd: isize) -> Option<PathBuf> {
    #[cfg(windows)]
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = hr.is_ok();
        let owner = HWND(owner_hwnd as *mut core::ffi::c_void);
        let mut out: Option<PathBuf> = None;

        if let Ok(dialog) =
            CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
        {
            let _ = dialog.SetTitle(windows::core::w!(
                "Selecciona la carpeta (FloatingAX importará todos los .lnk, .url y .exe dentro)"
            ));
            if let Ok(opts) = dialog.GetOptions() {
                let _ = dialog.SetOptions(
                    opts | FOS_PICKFOLDERS | FOS_PATHMUSTEXIST | FOS_FORCEFILESYSTEM,
                );
            }
            if dialog.Show(owner).is_ok() {
                if let Ok(item) = dialog.GetResult() {
                    if let Ok(pwstr) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                        if let Ok(s) = pwstr.to_string() {
                            out = Some(PathBuf::from(s));
                        }
                        CoTaskMemFree(Some(pwstr.0 as *const _));
                    }
                }
            }
        }

        if should_uninit {
            CoUninitialize();
        }
        out
    }

    #[cfg(not(windows))]
    {
        let _ = owner_hwnd;
        None
    }
}
