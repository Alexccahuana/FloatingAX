use crate::config::{
    make_item_id, normalize_path_string, AppConfig, CapsuleItem,
};
use crate::icons::get_or_extract_icon;
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[cfg(windows)]
use windows::Win32::{
    Foundation::HWND,
    System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    },
    UI::Shell::{
        FileOpenDialog, IFileOpenDialog, IShellItemArray, FOS_ALLOWMULTISELECT,
        FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH,
    },
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartMenuEntry {
    pub name: String,
    pub target: String,
    pub icon_path: Option<String>,
    pub priority: u8,
}

const NOISE_KEYWORDS: &[&str] = &[
    "uninstall",
    "desinstalar",
    "readme",
    "léame",
    "leame",
    "help",
    "ayuda",
    "manual",
    "documentation",
    "license",
    "licencia",
    "release notes",
    "website",
    "sitio web",
    "check for updates",
    "command prompt for vs",
    "developer command prompt",
    "developer powershell",
    "x64 native tools",
    "x86 native tools",
    "x64_x86 cross tools",
    "x86_x64 cross tools",
];

fn priority_score(lower_name: &str) -> u8 {
    let featured = [
        "word",
        "excel",
        "powerpoint",
        "onenote",
        "outlook",
        "google chrome",
        "chrome",
        "brave",
        "microsoft edge",
        "firefox",
        "acrobat",
        "pdf",
        "visual studio code",
        "vs code",
        "notepad",
        "bloc de notas",
        "calculadora",
        "discord",
        "spotify",
        "steam",
    ];
    for kw in featured {
        if lower_name == kw || lower_name.contains(kw) {
            return 0;
        }
    }
    1
}

pub fn clean_display_name(path: &Path) -> String {
    let raw = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Aplicación")
        .trim();

    let cleaned = raw.replace('_', " ").replace(" - Shortcut", "").replace(" - Acceso directo", "");
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "Aplicación".to_string()
    } else {
        trimmed.to_string()
    }
}

fn start_menu_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        roots.push(
            PathBuf::from(appdata)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    if let Some(progdata) = std::env::var_os("ProgramData") {
        roots.push(
            PathBuf::from(progdata)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    roots
}

/// Rapidly scans Start Menu shortcut folders for `.lnk` and `.url` entries.
pub fn scan_start_menu_apps() -> Vec<StartMenuEntry> {
    let mut seen = HashSet::new();
    let mut entries = Vec::new();

    for root in start_menu_roots() {
        if !root.exists() {
            continue;
        }
        for entry in WalkDir::new(root)
            .max_depth(4)
            .follow_links(false)
            .into_iter()
            .filter_map(Result::ok)
        {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            if ext != "lnk" && ext != "url" {
                continue;
            }

            let name = clean_display_name(path);
            let lower = name.to_lowercase();

            if NOISE_KEYWORDS.iter().any(|kw| lower.contains(kw)) {
                continue;
            }
            if !seen.insert(lower.clone()) {
                continue;
            }

            let priority = priority_score(&lower);
            entries.push(StartMenuEntry {
                name,
                target: normalize_path_string(path),
                icon_path: None,
                priority,
            });
        }
    }

    entries.sort_by(|a, b| {
        a.priority
            .cmp(&b.priority)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    entries
}

/// Builds a `CapsuleItem` from any filesystem path, extracting & caching its HD icon.
pub fn build_capsule_item_from_path(path: &Path) -> CapsuleItem {
    let name = clean_display_name(path);
    let normalized = normalize_path_string(path);
    let icon_path = get_or_extract_icon(&normalized);

    CapsuleItem {
        id: make_item_id(&normalized),
        name,
        target: normalized,
        args: None,
        working_dir: None,
        icon_path,
    }
}

/// Seeds default capsules on first run with real apps installed on this Windows PC.
pub fn seed_initial_capsules(cfg: &mut AppConfig) {
    let discovered = scan_start_menu_apps();

    let pick_matching = |patterns: &[&str]| -> Option<CapsuleItem> {
        for pat in patterns {
            if let Some(found) = discovered
                .iter()
                .find(|e| e.name.to_lowercase().contains(pat))
            {
                let p = PathBuf::from(found.target.replace('/', "\\"));
                return Some(build_capsule_item_from_path(&p));
            }
        }
        None
    };

    let mut main_items: Vec<CapsuleItem> = Vec::new();
    let main_candidates: &[&[&str]] = &[
        &["word"],
        &["powerpoint"],
        &["google chrome", "chrome", "brave", "edge"],
        &["visual studio code", "vs code"],
        &["acrobat", "pdf annotator", "pdf"],
        &["excel"],
    ];

    for group in main_candidates {
        if let Some(item) = pick_matching(group) {
            if !main_items.iter().any(|existing| existing.target == item.target) {
                main_items.push(item);
            }
        }
    }

    // Always include Windows File Explorer (`explorer.exe`) & Notepad if needed so there are >= 5 real items
    let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
    let explorer_path = PathBuf::from(&win_dir).join("explorer.exe");
    if explorer_path.exists() {
        let mut exp_item = build_capsule_item_from_path(&explorer_path);
        exp_item.name = "Explorador".to_string();
        main_items.push(exp_item);
    }

    let notepad_path = PathBuf::from(&win_dir).join("System32").join("notepad.exe");
    if main_items.len() < 5 && notepad_path.exists() {
        let mut np_item = build_capsule_item_from_path(&notepad_path);
        np_item.name = "Bloc de notas".to_string();
        main_items.push(np_item);
    }

    // Fill up to at least 5 items from discovered Start Menu apps if still < 5
    for entry in &discovered {
        if main_items.len() >= 6 {
            break;
        }
        if !main_items.iter().any(|i| i.target == entry.target) {
            let p = PathBuf::from(entry.target.replace('/', "\\"));
            main_items.push(build_capsule_item_from_path(&p));
        }
    }

    if let Some(main_cap) = cfg.capsules.iter_mut().find(|c| c.id == "main") {
        main_cap.items = main_items;
    }

    // Also seed "office" capsule
    let mut office_items: Vec<CapsuleItem> = Vec::new();
    for group in &[
        &["excel"][..],
        &["word"][..],
        &["powerpoint"][..],
        &["onenote"][..],
        &["outlook"][..],
        &["acrobat", "pdf annotator", "pdf"][..],
    ] {
        if let Some(item) = pick_matching(group) {
            if !office_items.iter().any(|i| i.target == item.target) {
                office_items.push(item);
            }
        }
    }
    if office_items.is_empty() && notepad_path.exists() {
        office_items.push(build_capsule_item_from_path(&notepad_path));
    }
    if let Some(office_cap) = cfg.capsules.iter_mut().find(|c| c.id == "office") {
        office_cap.items = office_items;
    }
}

/// Opens a native Windows 11 File Open dialog owned by `owner_hwnd` so it always appears in front.
pub fn pick_files_native_dialog(owner_hwnd: isize) -> Vec<PathBuf> {
    #[cfg(windows)]
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = hr.is_ok();
        let owner = HWND(owner_hwnd as *mut core::ffi::c_void);

        let mut picked = Vec::new();
        if let Ok(dialog) =
            CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
        {
            if let Ok(opts) = dialog.GetOptions() {
                let _ = dialog.SetOptions(
                    opts | FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM,
                );
            }
            if dialog.Show(owner).is_ok() {
                if let Ok(results) = dialog.GetResults() {
                    let results: IShellItemArray = results;
                    let count = results.GetCount().unwrap_or(0);
                    for idx in 0..count {
                        if let Ok(item) = results.GetItemAt(idx) {
                            if let Ok(pwstr) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                                if let Ok(s) = pwstr.to_string() {
                                    picked.push(PathBuf::from(s));
                                }
                                CoTaskMemFree(Some(pwstr.0 as *const _));
                            }
                        }
                    }
                }
            }
        }

        if should_uninit {
            CoUninitialize();
        }
        picked
    }

    #[cfg(not(windows))]
    {
        let _ = owner_hwnd;
        Vec::new()
    }
}
