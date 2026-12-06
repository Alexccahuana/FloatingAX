use crate::config::{icons_cache_dir, normalize_path_string, GameEntry};
use crate::icons::get_or_extract_icon;
use image::{imageops::FilterType, ImageFormat};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[cfg(windows)]
use windows::{
    core::{Interface, GUID, PCWSTR},
    Win32::{
        System::Com::{
            CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
        },
        UI::Shell::{
            BHID_EnumItems, IEnumShellItems, IShellItem, IShellItem2,
            PropertiesSystem::PROPERTYKEY,
            SHCreateItemFromParsingName, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY,
        },
    },
};

#[cfg(windows)]
const PKEY_APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3),
    pid: 5,
};

#[derive(Debug, Clone)]
pub struct AppsFolderEntry {
    pub name: String,
    pub aumid: String,
}

#[derive(Debug, Clone)]
struct XboxManifest {
    identity_name: String,
    display_name: Option<String>,
    logo_path: Option<PathBuf>,
}

const EXCLUDED_PACKAGE_TOKENS: &[&str] = &[
    "xboxgamingoverlay",
    "microsoft.gamingapp",
    "gamingservices",
    "windowsstore",
    "storepurchaseapp",
    "xboxidentityprovider",
    "xbox.tcui",
    "xboxspeechtotextoverlay",
    "windowscalculator",
    "microsoft.paint",
    "screensketch",
    "windowsterminal",
    "windowscamera",
    "microsoft.windows.",
    "microsoftedge",
    "microsoft.office",
    "msteams",
    "outlookforwindows",
    "onedrive",
    "clipchamp",
    "microsoft.bing",
    "zune",
    "sechealthui",
    "feedbackhub",
    "gethelp",
    "getstarted",
    "yourphone",
    "microsoft.todos",
    "whiteboard",
    "powerautomate",
    "desktopappinstaller",
    "spotify",
    "whatsapp",
    "discord",
    "netflix",
    "adobe",
    "nvidia",
    "realtek",
    "intel",
    "advancedmicrodevices",
    "apple",
    "itunes",
    "heifimage",
    "vp9video",
    "webpimage",
    "av1video",
    "rawimage",
    "storeexperiencehost",
    "microsoft.windowsnotepad",
    "microsoft.microsoftstickynotes",
    "microsoft.windowsmaps",
    "microsoft.windowssoundrecorder",
    "microsoft.windowsalarms",
    "microsoft.people",
    "microsoft.family",
    "copilot",
    "devhome",
    "winget",
];

const KNOWN_GAME_PREFIXES: &[&str] = &[
    "microsoft.minecraft",
    "microsoft.4297127d64ec6_",
    "robloxcorporation.robloxgdk",
    "microsoft.microsoftsolitairecollection_",
    "microsoft.seaofthieves",
    "microsoft.halo",
    "microsoft.flightsimulator",
    "microsoft.ageofempires",
    "microsoft.forza",
    "bethesdasoftworks.",
    "mojang.",
    "xboxgamestudios.",
    "playgroundgames.",
    "turn10studios.",
    "ninjatheory.",
    "obsidianentertainment.",
    "rareltd.",
    "thecoalition.",
    "343industries.",
    "innersloth.",
    "teamcherry.",
];

fn extract_xml_attr(xml: &str, tag: &str, attr: &str) -> Option<String> {
    let lower_xml = xml.to_lowercase();
    let tag_needle = format!("<{}", tag.to_lowercase());
    let start = lower_xml.find(&tag_needle)?;
    let rest_raw = &xml[start..];
    let rest_low = &lower_xml[start..];
    let end = rest_low.find('>')?;
    let elem = &rest_raw[..end];
    let elem_low = &rest_low[..end];

    let attr_needle = format!("{}=", attr.to_lowercase());
    let attr_idx = elem_low.find(&attr_needle)?;
    let after_eq = &elem[attr_idx + attr_needle.len()..];
    let quote = after_eq.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let inner = &after_eq[1..];
    let close_idx = inner.find(quote)?;
    let val = inner[..close_idx].trim();
    if val.is_empty() {
        None
    } else {
        Some(val.to_string())
    }
}

fn find_microsoft_game_config(dir: &Path) -> Option<PathBuf> {
    for name in ["MicrosoftGame.Config", "MicrosoftGame.config", "microsoftgame.config"] {
        let p = dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn parse_xbox_manifest(config_path: &Path) -> Option<XboxManifest> {
    let xml = fs::read_to_string(config_path).ok()?;
    let identity_name = extract_xml_attr(&xml, "Identity", "Name")?;
    let display_name = extract_xml_attr(&xml, "ShellVisuals", "DefaultDisplayName");
    let content_dir = config_path.parent()?;

    let mut logo_path = None;
    for attr in [
        "Square480x480Logo",
        "Square150x150Logo",
        "StoreLogo",
        "Square44x44Logo",
    ] {
        if let Some(rel) = extract_xml_attr(&xml, "ShellVisuals", attr) {
            let candidate = content_dir.join(rel.replace('/', "\\"));
            if candidate.is_file() {
                logo_path = Some(candidate);
                break;
            }
        }
    }

    Some(XboxManifest {
        identity_name,
        display_name,
        logo_path,
    })
}

fn scan_xboxgames_manifests() -> HashMap<String, XboxManifest> {
    let mut out = HashMap::new();
    for letter in b'C'..=b'Z' {
        let root = PathBuf::from(format!("{}:\\XboxGames", letter as char));
        if !root.is_dir() {
            continue;
        }
        let Ok(rd) = fs::read_dir(&root) else {
            continue;
        };
        for entry in rd.flatten() {
            let game_dir = entry.path();
            if !game_dir.is_dir() {
                continue;
            }
            let cfg_opt = find_microsoft_game_config(&game_dir.join("Content"))
                .or_else(|| find_microsoft_game_config(&game_dir));
            if let Some(cfg_path) = cfg_opt {
                if let Some(manifest) = parse_xbox_manifest(&cfg_path) {
                    out.insert(manifest.identity_name.to_lowercase(), manifest);
                }
            }
        }
    }
    out
}

fn scan_registry_game_families() -> HashSet<String> {
    let mut families = HashSet::new();
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let sub = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\Repository\\Packages";
        if let Ok(pkgs) = hkcu.open_subkey(sub) {
            for pkg_name in pkgs.enum_keys().flatten() {
                let Ok(pkg_key) = pkgs.open_subkey(&pkg_name) else {
                    continue;
                };
                let Ok(root_folder): Result<String, _> = pkg_key.get_value("PackageRootFolder")
                else {
                    continue;
                };
                let low = root_folder.to_lowercase();
                let root_path = Path::new(&root_folder);
                let is_game_dir = low.contains("\\xboxgames\\")
                    || low.contains("\\modifiablewindowsapps\\")
                    || find_microsoft_game_config(root_path).is_some()
                    || find_microsoft_game_config(&root_path.join("Content")).is_some();

                if is_game_dir {
                    // PackageFullName format: Name_Version_Arch_Res_PublisherId -> FamilyName = Name_PublisherId
                    let parts: Vec<&str> = pkg_name.split('_').collect();
                    if parts.len() >= 5 {
                        let family = format!("{}_{}", parts[0], parts[parts.len() - 1]).to_lowercase();
                        families.insert(family);
                    }
                    if let Some(first) = parts.first() {
                        families.insert(first.to_lowercase());
                    }
                }
            }
        }
    }
    families
}

#[cfg(windows)]
pub fn enumerate_apps_folder() -> Vec<AppsFolderEntry> {
    let mut results = Vec::new();
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = hr.is_ok();

        let shell_folder_w: Vec<u16> = "shell:AppsFolder"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        if let Ok(apps_item) =
            SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(shell_folder_w.as_ptr()), None)
        {
            if let Ok(enum_items) =
                apps_item.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems)
            {
                let mut batch: [Option<IShellItem>; 1] = [None];
                let mut fetched: u32 = 0;
                while enum_items.Next(&mut batch, Some(&mut fetched)).is_ok() && fetched > 0 {
                    if let Some(item) = batch[0].take() {
                        let mut name_str = String::new();
                        if let Ok(pw) = item.GetDisplayName(SIGDN_NORMALDISPLAY) {
                            if let Ok(s) = pw.to_string() {
                                name_str = s.trim().to_string();
                            }
                            CoTaskMemFree(Some(pw.0 as *const _));
                        }

                        let mut aumid_str = String::new();
                        if let Ok(item2) = item.cast::<IShellItem2>() {
                            if let Ok(pw) = item2.GetString(&PKEY_APP_USER_MODEL_ID) {
                                if let Ok(s) = pw.to_string() {
                                    aumid_str = s.trim().to_string();
                                }
                                CoTaskMemFree(Some(pw.0 as *const _));
                            }
                        }
                        if aumid_str.is_empty() {
                            if let Ok(pw) = item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING) {
                                if let Ok(s) = pw.to_string() {
                                    aumid_str = s
                                        .trim()
                                        .trim_start_matches("shell:AppsFolder\\")
                                        .to_string();
                                }
                                CoTaskMemFree(Some(pw.0 as *const _));
                            }
                        }

                        if !name_str.is_empty() && !aumid_str.is_empty() {
                            results.push(AppsFolderEntry {
                                name: name_str,
                                aumid: aumid_str,
                            });
                        }
                    }
                    fetched = 0;
                }
            }
        }

        if should_uninit {
            CoUninitialize();
        }
    }
    results
}

#[cfg(not(windows))]
pub fn enumerate_apps_folder() -> Vec<AppsFolderEntry> {
    Vec::new()
}

fn cache_manifest_logo(slug: &str, logo: &Path) -> Option<String> {
    let bytes = fs::read(logo).ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    let resized = if img.width() > 128 || img.height() > 128 {
        img.resize(128, 128, FilterType::Lanczos3)
    } else {
        img
    };
    let dest = icons_cache_dir().join(format!("msstore_{slug}.png"));
    resized.save_with_format(&dest, ImageFormat::Png).ok()?;
    Some(normalize_path_string(&dest))
}

fn is_msstore_game(
    aumid_lower: &str,
    pkg_family_lower: &str,
    pkg_name_lower: &str,
    xbox_manifests: &HashMap<String, XboxManifest>,
    repo_families: &HashSet<String>,
) -> bool {
    if !aumid_lower.contains('!') {
        return false;
    }
    if EXCLUDED_PACKAGE_TOKENS
        .iter()
        .any(|tok| aumid_lower.contains(tok))
    {
        return false;
    }

    if xbox_manifests.contains_key(pkg_name_lower) {
        return true;
    }
    if repo_families.contains(pkg_family_lower) || repo_families.contains(pkg_name_lower) {
        return true;
    }
    if KNOWN_GAME_PREFIXES
        .iter()
        .any(|prefix| aumid_lower.starts_with(prefix))
    {
        return true;
    }
    if aumid_lower.ends_with("!game") || aumid_lower.ends_with("!minecraft") {
        return true;
    }
    false
}

/// Scans Microsoft Store / Xbox GDK games installed on Windows (`shell:AppsFolder` + `XboxGames`).
pub fn scan_installed_msstore_games() -> Vec<GameEntry> {
    let xbox_manifests = scan_xboxgames_manifests();
    let repo_families = scan_registry_game_families();
    let apps = enumerate_apps_folder();

    let mut out = Vec::new();
    let mut seen_aumids = HashSet::new();

    for app in apps {
        let aumid_lower = app.aumid.to_lowercase();
        let pkg_family_lower = aumid_lower.split('!').next().unwrap_or("").to_string();
        let pkg_name_lower = pkg_family_lower.split('_').next().unwrap_or("").to_string();

        if !is_msstore_game(
            &aumid_lower,
            &pkg_family_lower,
            &pkg_name_lower,
            &xbox_manifests,
            &repo_families,
        ) {
            continue;
        }
        if !seen_aumids.insert(aumid_lower.clone()) {
            continue;
        }

        let slug: String = aumid_lower
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();

        let target = format!("shell:AppsFolder\\{}", app.aumid);
        let manifest_opt = xbox_manifests.get(&pkg_name_lower);
        let display_name = manifest_opt
            .and_then(|m| m.display_name.clone())
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| app.name.clone());

        let icon_path = get_or_extract_icon(&target).or_else(|| {
            manifest_opt
                .and_then(|m| m.logo_path.as_deref())
                .and_then(|logo| cache_manifest_logo(&slug, logo))
        });

        out.push(GameEntry {
            id: format!("msstore_{}", slug),
            name: display_name,
            category_id: "steam".to_string(),
            badge: "MS STORE".to_string(),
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

    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

/// If a user picks or drops an `.exe` inside `C:\XboxGames\...\Content\...` (such as
/// `Minecraft Launcher\Content\Minecraft.exe` or `gamelaunchhelper.exe`), resolves its package
/// `MicrosoftGame.config` identity to the proper `shell:AppsFolder\<AUMID>` target so Windows
/// launches it without an UWP identity fatal error.
pub fn resolve_xboxgames_exe_to_shell_target(exe_path: &Path) -> Option<String> {
    let ext = exe_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if ext != "exe" {
        return None;
    }

    let full_low = exe_path.to_string_lossy().to_lowercase();
    let mut cfg_path = None;
    for ancestor in exe_path.ancestors().take(4) {
        if let Some(found) = find_microsoft_game_config(ancestor) {
            cfg_path = Some(found);
            break;
        }
    }

    if cfg_path.is_none() && !full_low.contains("\\xboxgames\\") {
        return None;
    }

    let apps = enumerate_apps_folder();
    if let Some(cfg) = cfg_path {
        if let Some(manifest) = parse_xbox_manifest(&cfg) {
            let needle = format!("{}_", manifest.identity_name.to_lowercase());
            if let Some(found) = apps
                .iter()
                .find(|a| a.aumid.to_lowercase().starts_with(&needle))
            {
                return Some(format!("shell:AppsFolder\\{}", found.aumid));
            }
        }
    }

    // Fallback: match folder name under XboxGames against AppsFolder display name
    let stem = exe_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    if full_low.contains("minecraft launcher") || stem == "minecraft" && full_low.contains("xboxgames") {
        if let Some(found) = apps.iter().find(|a| {
            let low = a.aumid.to_lowercase();
            low.starts_with("microsoft.4297127d64ec6_") || low.starts_with("microsoft.minecraft")
        }) {
            return Some(format!("shell:AppsFolder\\{}", found.aumid));
        }
    }

    None
}
