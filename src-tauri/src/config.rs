use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub theme: String,
    pub glass_opacity: f32,
    pub autostart: bool,
    pub shortcut_capsule: String,
    pub shortcut_games: String,
    pub steamgriddb_api_key: String,
    pub use_native_acrylic_capsule: bool,
    pub capsule_theme: String,
    pub capsule_opacity: f32,
    pub capsule_accent_color: String,
    pub capsule_position: String,
    pub capsule_visible_count: usize,
    pub capsule_icon_scale: f32,
    pub capsule_show_labels: bool,
    pub accent_color: String,
    pub border_radius: String,
    pub hub_theme: String,
    pub hub_opacity: f32,
    pub hub_accent_color: String,
    pub hub_acrylic: bool,
    pub hub_background_path: Option<String>,
    pub hub_background_dim: f32,
    pub hub_background_blur: u32,
    pub hub_hover_back_cover: bool,
    pub hub_box_3d: bool,
    pub capsule_macos_dock: bool,
    pub capsule_snow: bool,
    pub hub_snow: bool,
    pub hub_show_badges: bool,
    pub hub_width: f64,
    pub hub_height: f64,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            glass_opacity: 0.78,
            autostart: false,
            shortcut_capsule: "Alt+Space".to_string(),
            shortcut_games: "Alt+G".to_string(),
            steamgriddb_api_key: String::new(),
            use_native_acrylic_capsule: false,
            capsule_theme: "dark".to_string(),
            capsule_opacity: 0.78,
            capsule_accent_color: "cyan".to_string(),
            capsule_position: "bottom".to_string(),
            capsule_visible_count: 5,
            capsule_icon_scale: 1.0,
            capsule_show_labels: true,
            capsule_macos_dock: true,
            capsule_snow: true,
            accent_color: "indigo".to_string(),
            border_radius: "normal".to_string(),
            hub_theme: "dark".to_string(),
            hub_opacity: 0.55,
            hub_accent_color: "indigo".to_string(),
            hub_acrylic: false,
            hub_background_path: None,
            hub_background_dim: 0.55,
            hub_background_blur: 0,
            hub_hover_back_cover: true,
            hub_box_3d: false,
            hub_snow: true,
            hub_show_badges: true,
            hub_width: 760.0,
            hub_height: 490.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapsuleItem {
    pub id: String,
    pub name: String,
    pub target: String,
    #[serde(default)]
    pub args: Option<String>,
    #[serde(default)]
    pub working_dir: Option<String>,
    #[serde(default)]
    pub icon_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapsuleConfig {
    pub id: String,
    pub name: String,
    pub items: Vec<CapsuleItem>,
    #[serde(default)]
    pub hotkey: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameCategory {
    pub id: String,
    pub name: String,
    pub kind: String,
}

impl Default for GameCategory {
    fn default() -> Self {
        Self {
            id: "ports".to_string(),
            name: "PORTS / PC".to_string(),
            kind: "ports".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GameMetadata {
    pub overview: Option<String>,
    pub release_date: Option<String>,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub genres: Vec<String>,
    pub platform: Option<String>,
    pub rating: Option<f32>,
    pub esrb: Option<String>,
    pub max_players: Option<u32>,
    pub translated_es: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameEntry {
    pub id: String,
    pub name: String,
    pub category_id: String,
    pub badge: String,
    pub sub_badge: Option<String>,
    pub target: String,
    pub args: Option<String>,
    pub rom_path: Option<String>,
    pub emulator_preset: Option<String>,
    pub steam_app_id: Option<u32>,
    pub cover_path: Option<String>,
    pub back_cover_path: Option<String>,
    pub spine_cover_path: Option<String>,
    pub box3d_cover_path: Option<String>,
    pub banner_path: Option<String>,
    pub launchbox_slug: Option<String>,
    pub icon_path: Option<String>,
    /// True when the user chose the cover (or chose "use icon"), so auto-search never overrides it.
    pub cover_manual: bool,
    pub metadata: Option<GameMetadata>,
}

impl Default for GameEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            category_id: "ports".to_string(),
            badge: String::new(),
            sub_badge: None,
            target: String::new(),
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
            icon_path: None,
            cover_manual: false,
            metadata: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub version: u32,
    pub settings: AppSettings,
    pub capsules: Vec<CapsuleConfig>,
    pub game_categories: Vec<GameCategory>,
    pub games: Vec<GameEntry>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: 5,
            settings: AppSettings::default(),
            capsules: vec![
                CapsuleConfig {
                    id: "main".to_string(),
                    name: "Principal".to_string(),
                    items: Vec::new(),
                    hotkey: None,
                },
                CapsuleConfig {
                    id: "office".to_string(),
                    name: "Office".to_string(),
                    items: Vec::new(),
                    hotkey: None,
                },
            ],
            game_categories: vec![
                GameCategory {
                    id: "steam".to_string(),
                    name: "TIENDAS".to_string(),
                    kind: "steam".to_string(),
                },
                GameCategory {
                    id: "ports".to_string(),
                    name: "PORTS / PC".to_string(),
                    kind: "ports".to_string(),
                },
                GameCategory {
                    id: "emulators".to_string(),
                    name: "EMULADORES".to_string(),
                    kind: "emulators".to_string(),
                },
            ],
            games: Vec::new(),
        }
    }
}

fn app_data_base() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(dirs::config_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Returns `%APPDATA%/FloatingAX` and ensures subdirectories exist.
pub fn app_data_root() -> PathBuf {
    let dir = app_data_base().join("FloatingAX");
    let _ = fs::create_dir_all(dir.join("cache").join("icons"));
    let _ = fs::create_dir_all(dir.join("cache").join("covers"));
    let _ = fs::create_dir_all(dir.join("cache").join("backgrounds"));
    dir
}

pub fn config_file_path() -> PathBuf {
    app_data_root().join("config.json")
}

pub fn icons_cache_dir() -> PathBuf {
    app_data_root().join("cache").join("icons")
}

pub fn backgrounds_cache_dir() -> PathBuf {
    let dir = app_data_root().join("cache").join("backgrounds");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    let _ = fs::create_dir_all(dst);
    let Ok(entries) = fs::read_dir(src) else {
        return;
    };
    for entry in entries.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir_recursive(&from, &to);
        } else if !to.exists() {
            let _ = fs::copy(&from, &to);
        }
    }
}

fn rewrite_legacy_path(p: &mut String) {
    if p.contains("/GlassDock/") {
        *p = p.replace("/GlassDock/", "/FloatingAX/");
    }
    if p.contains("\\GlassDock\\") {
        *p = p.replace("\\GlassDock\\", "\\FloatingAX\\");
    }
}

fn migrate_legacy_glassdock_if_needed() {
    let new_dir = app_data_base().join("FloatingAX");
    let new_cfg = new_dir.join("config.json");
    if new_cfg.exists() {
        return;
    }

    let legacy_dir = app_data_base().join("GlassDock");
    let legacy_cfg = legacy_dir.join("config.json");
    if !legacy_cfg.exists() {
        return;
    }

    copy_dir_recursive(&legacy_dir, &new_dir);
    if let Ok(raw) = fs::read_to_string(&new_cfg) {
        if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&raw) {
            for cap in &mut cfg.capsules {
                for item in &mut cap.items {
                    if let Some(ref mut ip) = item.icon_path {
                        rewrite_legacy_path(ip);
                    }
                }
            }
            for g in &mut cfg.games {
                if let Some(ref mut cp) = g.cover_path {
                    rewrite_legacy_path(cp);
                }
                if let Some(ref mut ip) = g.icon_path {
                    rewrite_legacy_path(ip);
                }
            }
            if let Some(ref mut bg) = cfg.settings.hub_background_path {
                rewrite_legacy_path(bg);
            }
            let _ = save_config(&cfg);
        }
    }
}

fn clear_if_corrupt_image(slot: &mut Option<String>) -> bool {
    let Some(ref raw) = *slot else {
        return false;
    };
    let p = Path::new(raw);
    let valid = fs::metadata(p).map(|m| m.len() >= 256).unwrap_or(false);
    if valid {
        return false;
    }
    if p.exists() {
        let _ = fs::remove_file(p);
    }
    *slot = None;
    true
}

fn sanitize_game_cache_paths(cfg: &mut AppConfig) -> bool {
    let mut changed = false;
    for g in &mut cfg.games {
        changed |= clear_if_corrupt_image(&mut g.cover_path);
        changed |= clear_if_corrupt_image(&mut g.back_cover_path);
        changed |= clear_if_corrupt_image(&mut g.spine_cover_path);
        changed |= clear_if_corrupt_image(&mut g.box3d_cover_path);
        changed |= clear_if_corrupt_image(&mut g.banner_path);
    }
    changed
}

pub fn load_or_init_config<F>(seed_fn: F) -> AppConfig
where
    F: FnOnce(&mut AppConfig),
{
    migrate_legacy_glassdock_if_needed();

    let path = config_file_path();
    if path.exists() {
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&raw) {
                if sanitize_game_cache_paths(&mut cfg) {
                    let _ = save_config(&cfg);
                }
                return cfg;
            }
        }
    }

    let mut cfg = AppConfig::default();
    seed_fn(&mut cfg);
    let _ = save_config(&cfg);
    cfg
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let path = config_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("No se pudo crear directorio config: {e}"))?;
    }
    let tmp_path = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Error serializando config.json: {e}"))?;
    fs::write(&tmp_path, json).map_err(|e| format!("Error escribiendo config temporal: {e}"))?;
    fs::rename(&tmp_path, &path).or_else(|_| {
        fs::copy(&tmp_path, &path)
            .map(|_| {
                let _ = fs::remove_file(&tmp_path);
            })
            .map_err(|e| format!("Error guardando config.json: {e}"))
    })
}

/// Normalizes a filesystem path for consistent frontend `convertFileSrc` usage.
pub fn normalize_path_string(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// Generates a compact unique ID using timestamp + FNV-1a hash.
pub fn make_item_id(seed: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in seed.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash ^= nanos;
    format!("item_{:016x}", hash)
}
