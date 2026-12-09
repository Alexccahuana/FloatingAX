use crate::config::AppConfig;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri_plugin_global_shortcut::Shortcut;

#[derive(Debug, Clone, Default)]
pub struct RegisteredShortcuts {
    pub main_capsule: Option<Shortcut>,
    pub games: Option<Shortcut>,
    pub per_capsule: Vec<(Shortcut, String)>,
}

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub active_capsule_id: Mutex<String>,
    pub shortcuts: Mutex<RegisteredShortcuts>,
    pub capsule_pinned: AtomicBool,
    pub games_pinned: AtomicBool,
    pub suppress_blur_hide: AtomicBool,
    pub creating_games: AtomicBool,
    pub creating_settings: AtomicBool,
    pub creating_toast: AtomicBool,
    pub quitting: AtomicBool,
}

impl AppState {
    pub fn new(initial_config: AppConfig) -> Self {
        Self {
            config: Mutex::new(initial_config),
            active_capsule_id: Mutex::new("main".to_string()),
            shortcuts: Mutex::new(RegisteredShortcuts::default()),
            capsule_pinned: AtomicBool::new(false),
            games_pinned: AtomicBool::new(false),
            suppress_blur_hide: AtomicBool::new(false),
            creating_games: AtomicBool::new(false),
            creating_settings: AtomicBool::new(false),
            creating_toast: AtomicBool::new(false),
            quitting: AtomicBool::new(false),
        }
    }

    pub fn is_window_pinned(&self, label: &str) -> bool {
        match label {
            "capsule" => self.capsule_pinned.load(Ordering::Relaxed),
            "games" => self.games_pinned.load(Ordering::Relaxed),
            _ => false,
        }
    }

    pub fn set_window_pinned(&self, label: &str, pinned: bool) {
        match label {
            "capsule" => self.capsule_pinned.store(pinned, Ordering::Relaxed),
            "games" => self.games_pinned.store(pinned, Ordering::Relaxed),
            _ => {}
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialStatePayload {
    pub config: AppConfig,
    pub active_capsule_id: String,
    pub capsule_pinned: bool,
    pub games_pinned: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigUpdatedPayload {
    pub config: AppConfig,
    pub focus_item_id: Option<String>,
}
