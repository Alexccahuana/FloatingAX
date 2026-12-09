mod cli;
mod config;
mod covers;
mod epic;
mod games;
mod icons;
mod launcher;
mod msstore;
mod riot;
mod shortcuts;
mod start_menu;
mod state;
mod steam;
mod updater;
mod window_effects;

use cli::{parse_cli_args, LaunchTarget};
use config::{
    load_or_init_config, make_item_id, normalize_path_string, save_config, AppConfig, AppSettings,
    CapsuleConfig, GameCategory, GameEntry, GameMetadata,
};
use covers::{
    auto_fetch_cover_and_console, cache_background_from_file, cache_cover_from_bytes,
    cache_cover_from_file, cache_cover_from_url, cache_png_from_bytes_max_width,
    cache_png_from_file_max_width, cache_png_from_url_max_width, fetch_and_cache_launchbox_bundle,
    normalize_search_query, search_epic_store_covers, search_launchbox_box3d_covers,
    search_launchbox_covers, search_steam_store_covers, search_steamgriddb_covers,
    translate_metadata_to_spanish, CoverCandidate,
};
use games::{
    build_port_or_app_entry, clean_game_title, dedupe_games, infer_badges_for_entry,
    is_cover_eligible_game, is_duplicate_game, pick_folder_native, pick_single_file_native,
    scan_games_directory, sync_all_stores_into_config, wants_auto_cover,
    wants_launchbox_enrichment,
};
use icons::get_or_extract_icon;
use launcher::launch_target;
use serde::Deserialize;
use start_menu::{
    build_capsule_item_from_path, pick_files_native_dialog, scan_start_menu_apps,
    seed_initial_capsules, StartMenuEntry,
};
use state::{AppState, ConfigUpdatedPayload, InitialStatePayload, RegisteredShortcuts};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, DragDropEvent, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use window_effects::{
    apply_hub_theme_and_opacity, capsule_dimensions, configure_capsule_glass, configure_hub_glass,
    position_above_taskbar, position_capsule_window, position_centered, position_top_center,
    window_hwnd_isize,
};

fn hub_dimensions_from_state(app: &AppHandle) -> (f64, f64) {
    let state = app.state::<AppState>();
    state
        .config
        .lock()
        .map(|c| {
            (
                c.settings.hub_width.clamp(640.0, 1600.0),
                c.settings.hub_height.clamp(420.0, 1000.0),
            )
        })
        .unwrap_or((760.0, 490.0))
}

fn capsule_layout_from_state(app: &AppHandle, flyout_mode: &str) -> (String, usize, bool, f64, f64) {
    let state = app.state::<AppState>();
    let (pos, vis, acrylic) = state
        .config
        .lock()
        .map(|c| {
            (
                c.settings.capsule_position.clone(),
                c.settings.capsule_visible_count.clamp(3, 9),
                c.settings.use_native_acrylic_capsule,
            )
        })
        .unwrap_or_else(|_| ("bottom".to_string(), 5, false));
    let (w, h) = capsule_dimensions(&pos, vis, flyout_mode);
    (pos, vis, acrylic, w, h)
}

pub fn hide_launcher_window(window: &WebviewWindow) {
    let _ = window.emit("window:visibility", false);
    let _ = window.hide();
    if window.label() == "capsule" {
        let (pos, _vis, acrylic, w, h) = capsule_layout_from_state(window.app_handle(), "none");
        position_capsule_window(window, &pos, w, h, acrylic, false, false);
    } else if window.label() == "games" {
        let state = window.app_handle().state::<AppState>();
        let lock_res = state.config.lock();
        if let Ok(cfg) = lock_res {
            let _ = save_config(&cfg);
        }
    }
}

fn schedule_blur_hide_check(app: AppHandle, label: String) {
    if label != "capsule" && label != "games" {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(125));
        let state = app.state::<AppState>();
        if state.quitting.load(Ordering::Relaxed)
            || state.suppress_blur_hide.load(Ordering::Relaxed)
            || state.is_window_pinned(&label)
        {
            return;
        }
        let app2 = app.clone();
        let _ = app.run_on_main_thread(move || {
            let st = app2.state::<AppState>();
            if st.quitting.load(Ordering::Relaxed)
                || st.suppress_blur_hide.load(Ordering::Relaxed)
                || st.is_window_pinned(&label)
            {
                return;
            }
            if let Some(wv) = app2.get_webview_window(&label) {
                if wv.is_visible().unwrap_or(false) && !wv.is_focused().unwrap_or(false) {
                    hide_launcher_window(&wv);
                }
            }
        });
    });
}

pub fn show_capsule_window(app: &AppHandle, capsule_id: Option<&str>) {
    let state = app.state::<AppState>();
    state.suppress_blur_hide.store(false, Ordering::Relaxed);

    if let Some(id) = capsule_id {
        if let Ok(mut active) = state.active_capsule_id.lock() {
            *active = id.to_string();
        }
    }

    let current_id = state
        .active_capsule_id
        .lock()
        .map(|g| g.clone())
        .unwrap_or_else(|_| "main".to_string());

    if let Some(games_win) = app.get_webview_window("games") {
        if games_win.is_visible().unwrap_or(false) && !state.is_window_pinned("games") {
            hide_launcher_window(&games_win);
        }
    }

    if let Some(win) = app.get_webview_window("capsule") {
        let (pos, _vis, acrylic, w, h) = capsule_layout_from_state(app, "none");
        position_capsule_window(&win, &pos, w, h, acrylic, false, true);
        let _ = win.emit("capsule:select", &current_id);
        let _ = win.emit("window:visibility", true);
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

pub fn toggle_capsule_window(app: &AppHandle, capsule_id: Option<&str>) {
    if let Some(win) = app.get_webview_window("capsule") {
        let is_vis = win.is_visible().unwrap_or(false);
        let is_foc = win.is_focused().unwrap_or(false);
        let same_cap = match capsule_id {
            None => true,
            Some(req) => app
                .state::<AppState>()
                .active_capsule_id
                .lock()
                .map(|cur| *cur == req)
                .unwrap_or(false),
        };
        if is_vis && is_foc && same_cap {
            hide_launcher_window(&win);
            return;
        }
    }
    show_capsule_window(app, capsule_id);
}

pub fn show_games_window(app: &AppHandle) {
    let state = app.state::<AppState>();
    state.suppress_blur_hide.store(false, Ordering::Relaxed);

    if let Some(capsule_win) = app.get_webview_window("capsule") {
        if capsule_win.is_visible().unwrap_or(false) && !state.is_window_pinned("capsule") {
            hide_launcher_window(&capsule_win);
        }
    }

    if let Some(win) = app.get_webview_window("games") {
        if !state.is_window_pinned("games") {
            let (gw, gh) = hub_dimensions_from_state(app);
            position_above_taskbar(&win, gw, gh);
        }
        let _ = win.emit("window:visibility", true);
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        return;
    }

    if state
        .creating_games
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    let app_clone = app.clone();
    std::thread::spawn(move || {
        let (hub_theme, hub_opacity, hub_acrylic, gw, gh) = app_clone
            .state::<AppState>()
            .config
            .lock()
            .map(|c| {
                (
                    c.settings.hub_theme.clone(),
                    c.settings.hub_opacity,
                    c.settings.hub_acrylic,
                    c.settings.hub_width.clamp(640.0, 1600.0),
                    c.settings.hub_height.clamp(420.0, 1000.0),
                )
            })
            .unwrap_or_else(|_| ("dark".to_string(), 0.55, false, 760.0, 490.0));

        let build_res = WebviewWindowBuilder::new(
            &app_clone,
            "games",
            WebviewUrl::App("index.html?view=games".into()),
        )
        .title("FloatingAX Games Hub")
        .inner_size(gw, gh)
        .min_inner_size(640.0, 420.0)
        .resizable(true)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .visible(false)
        .build();

        app_clone
            .state::<AppState>()
            .creating_games
            .store(false, Ordering::SeqCst);

        if let Ok(win) = build_res {
            configure_hub_glass(&win);
            apply_hub_theme_and_opacity(&win, &hub_theme, hub_opacity, hub_acrylic);
            position_above_taskbar(&win, gw, gh);
            let _ = win.emit("window:visibility", true);
            let _ = win.show();
            let _ = win.set_focus();
        }
    });
}

fn schedule_toast_autoclose(app: AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(2600));
        let app_main = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(w) = app_main.get_webview_window("toast") {
                let _ = w.hide();
                let _ = w.close();
            }
        });
    });
}

pub fn show_startup_toast(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("toast") {
        position_top_center(&win, 186.0, 40.0);
        let _ = win.set_ignore_cursor_events(true);
        let _ = win.show();
        schedule_toast_autoclose(app.clone());
        return;
    }

    let state = app.state::<AppState>();
    if state
        .creating_toast
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    let app_clone = app.clone();
    std::thread::spawn(move || {
        let build_res = WebviewWindowBuilder::new(
            &app_clone,
            "toast",
            WebviewUrl::App("index.html?view=toast".into()),
        )
        .title("FloatingAX Status")
        .inner_size(190.0, 42.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .focused(false)
        .visible(false)
        .build();

        app_clone
            .state::<AppState>()
            .creating_toast
            .store(false, Ordering::SeqCst);

        if let Ok(win) = build_res {
            position_top_center(&win, 186.0, 40.0);
            let _ = win.set_ignore_cursor_events(true);
            let _ = win.show();
            schedule_toast_autoclose(app_clone);
        }
    });
}

pub fn show_settings_window(app: &AppHandle) {
    let state = app.state::<AppState>();

    if let Some(capsule_win) = app.get_webview_window("capsule") {
        if capsule_win.is_visible().unwrap_or(false) && !state.is_window_pinned("capsule") {
            hide_launcher_window(&capsule_win);
        }
    }
    if let Some(games_win) = app.get_webview_window("games") {
        if games_win.is_visible().unwrap_or(false) && !state.is_window_pinned("games") {
            hide_launcher_window(&games_win);
        }
    }

    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.emit("settings:opened", ());
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        return;
    }

    if state
        .creating_settings
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    let app_clone = app.clone();
    std::thread::spawn(move || {
        let build_res = WebviewWindowBuilder::new(
            &app_clone,
            "settings",
            WebviewUrl::App("index.html?view=settings".into()),
        )
        .title("FloatingAX — Configuración")
        .inner_size(900.0, 620.0)
        .min_inner_size(640.0, 460.0)
        .resizable(true)
        .maximizable(true)
        .minimizable(true)
        .decorations(false)
        .transparent(false)
        .always_on_top(false)
        .skip_taskbar(false)
        .shadow(true)
        .visible(false)
        .build();

        app_clone
            .state::<AppState>()
            .creating_settings
            .store(false, Ordering::SeqCst);

        if let Ok(win) = build_res {
            position_centered(&win, 900.0, 620.0);
            let _ = win.show();
            let _ = win.set_focus();
        }
    });
}

pub fn toggle_games_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("games") {
        let is_vis = win.is_visible().unwrap_or(false);
        let is_foc = win.is_focused().unwrap_or(false);
        if is_vis && is_foc {
            hide_launcher_window(&win);
            return;
        }
    }
    show_games_window(app);
}

fn dispatch_launch_target(
    app: &AppHandle,
    target: Option<LaunchTarget>,
    _silent: bool,
    _is_startup: bool,
) {
    match target {
        Some(LaunchTarget::Games) => show_games_window(app),
        Some(LaunchTarget::Capsule(id)) => show_capsule_window(app, Some(&id)),
        None => show_startup_toast(app),
    }
}

fn broadcast_config(app: &AppHandle, cfg: &AppConfig, focus_item_id: Option<String>) {
    let payload = ConfigUpdatedPayload {
        config: cfg.clone(),
        focus_item_id,
    };
    let _ = app.emit("capsule:config-updated", &payload);
    let _ = app.emit("games:config-updated", &payload);
    let _ = app.emit("settings:config-updated", &payload);
}

#[derive(Clone)]
struct AutoCoverJob {
    game_id: String,
    title: String,
    badge: Option<String>,
    existing_slug: Option<String>,
    force_front: bool,
}

fn effective_preferred_badge(g: &GameEntry) -> Option<String> {
    let b = g.badge.trim();
    if !b.is_empty() && b != "PORT" {
        return Some(b.to_string());
    }
    if g.rom_path.is_none() && g.emulator_preset.is_none() && g.category_id != "emulators" {
        return Some("PC".to_string());
    }
    None
}

fn job_from_entry(g: &GameEntry, force_front: bool) -> AutoCoverJob {
    AutoCoverJob {
        game_id: g.id.clone(),
        title: g.name.clone(),
        badge: effective_preferred_badge(g),
        existing_slug: g.launchbox_slug.clone(),
        force_front,
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_artwork_fields(
    entry: &mut GameEntry,
    front: Option<String>,
    back: Option<String>,
    spine: Option<String>,
    box3d: Option<String>,
    banner: Option<String>,
    slug: Option<String>,
    meta: Option<GameMetadata>,
    console: Option<String>,
    force_front: bool,
) -> bool {
    let mut changed = false;
    if (force_front || (entry.cover_path.is_none() && !entry.cover_manual)) && front.is_some() {
        entry.cover_path = front;
        if force_front {
            entry.cover_manual = false;
        }
        changed = true;
    }
    if (force_front || entry.back_cover_path.is_none()) && back.is_some() {
        entry.back_cover_path = back;
        changed = true;
    }
    if (force_front || entry.spine_cover_path.is_none()) && spine.is_some() {
        entry.spine_cover_path = spine;
        changed = true;
    }
    if (force_front || entry.box3d_cover_path.is_none()) && box3d.is_some() {
        entry.box3d_cover_path = box3d;
        changed = true;
    }
    if (force_front || entry.banner_path.is_none()) && banner.is_some() {
        entry.banner_path = banner;
        changed = true;
    }
    if entry.launchbox_slug.is_none() && slug.is_some() {
        entry.launchbox_slug = slug;
        changed = true;
    }
    if entry.metadata.is_none() && meta.is_some() {
        entry.metadata = meta;
        changed = true;
    }
    if let Some(c) = console {
        if entry.category_id == "ports" && (entry.badge.is_empty() || entry.badge == "PORT") {
            entry.badge = c;
            entry.sub_badge = Some("PORT".to_string());
            changed = true;
        }
    }
    changed
}

/// Fetches Front / Back / Spine / Box-3D / Banner covers & LaunchBox metadata one game at a time.
fn spawn_auto_cover_batch(app: AppHandle, jobs: Vec<AutoCoverJob>) {
    if jobs.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        let api_key = app
            .state::<AppState>()
            .config
            .lock()
            .map(|c| c.settings.steamgriddb_api_key.clone())
            .unwrap_or_default();

        for job in jobs {
            let snapshot = {
                let state = app.state::<AppState>();
                state.config.lock().ok().and_then(|cfg| {
                    cfg.games
                        .iter()
                        .find(|g| g.id == job.game_id)
                        .map(|g| {
                            (
                                g.metadata.clone(),
                                g.back_cover_path.is_none()
                                    || g.spine_cover_path.is_none()
                                    || g.box3d_cover_path.is_none()
                                    || g.banner_path.is_none(),
                            )
                        })
                })
            };

            let Some((existing_meta, missing_art)) = snapshot else {
                continue;
            };

            if !job.force_front && !missing_art {
                if let Some(mut meta) = existing_meta {
                    if !meta.translated_es {
                        translate_metadata_to_spanish(&mut meta);
                        let state = app.state::<AppState>();
                        let lock_res = state.config.lock();
                        if let Ok(mut cfg) = lock_res {
                            if let Some(entry) = cfg.games.iter_mut().find(|g| g.id == job.game_id) {
                                entry.metadata = Some(meta);
                                let _ = save_config(&cfg);
                                broadcast_config(&app, &cfg, None);
                            }
                        }
                    }
                    continue;
                }
            }

            if let Some(ref slug) = job.existing_slug {
                let bundle = fetch_and_cache_launchbox_bundle(slug);
                let state = app.state::<AppState>();
                let lock_res = state.config.lock();
                if let Ok(mut cfg) = lock_res {
                    if let Some(entry) = cfg.games.iter_mut().find(|g| g.id == job.game_id) {
                        let mut changed = apply_artwork_fields(
                            entry,
                            bundle.front,
                            bundle.back,
                            bundle.spine,
                            bundle.box3d,
                            bundle.banner,
                            None,
                            bundle.metadata,
                            None,
                            job.force_front,
                        );
                        if let Some(ref mut m) = entry.metadata {
                            if !m.translated_es {
                                translate_metadata_to_spanish(m);
                                changed = true;
                            }
                        }
                        if changed {
                            let _ = save_config(&cfg);
                            broadcast_config(&app, &cfg, None);
                        }
                    }
                }
                continue;
            }

            let res = auto_fetch_cover_and_console(&job.title, job.badge.as_deref(), &api_key);
            if res.cover_path.is_none()
                && res.back_cover_path.is_none()
                && res.spine_cover_path.is_none()
                && res.box3d_cover_path.is_none()
                && res.banner_path.is_none()
                && res.launchbox_slug.is_none()
                && res.detected_console.is_none()
                && res.metadata.is_none()
            {
                continue;
            }
            let state = app.state::<AppState>();
            let Ok(mut cfg) = state.config.lock() else {
                continue;
            };
            let mut changed = false;
            if let Some(entry) = cfg.games.iter_mut().find(|g| g.id == job.game_id) {
                changed = apply_artwork_fields(
                    entry,
                    res.cover_path,
                    res.back_cover_path,
                    res.spine_cover_path,
                    res.box3d_cover_path,
                    res.banner_path,
                    res.launchbox_slug,
                    res.metadata,
                    res.detected_console,
                    job.force_front,
                );
            }
            if changed {
                let _ = save_config(&cfg);
                broadcast_config(&app, &cfg, None);
            }
        }
    });
}

fn add_paths_internal(
    app: &AppHandle,
    capsule_id: &str,
    raw_paths: Vec<PathBuf>,
) -> Result<ConfigUpdatedPayload, String> {
    let valid_paths: Vec<PathBuf> = raw_paths.into_iter().filter(|p| p.exists()).collect();
    if valid_paths.is_empty() {
        return Err("No se recibieron archivos válidos.".to_string());
    }

    let mut built_items = Vec::with_capacity(valid_paths.len());
    for p in valid_paths {
        built_items.push(build_capsule_item_from_path(&p));
    }

    let state = app.state::<AppState>();
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración".to_string())?;

    if !cfg.capsules.iter().any(|c| c.id == capsule_id) {
        cfg.capsules.push(config::CapsuleConfig {
            id: capsule_id.to_string(),
            name: capsule_id.to_string(),
            items: Vec::new(),
            hotkey: None,
        });
    }

    let mut last_id: Option<String> = None;
    if let Some(cap) = cfg.capsules.iter_mut().find(|c| c.id == capsule_id) {
        for item in built_items {
            if let Some(existing) = cap
                .items
                .iter()
                .find(|e| e.target.eq_ignore_ascii_case(&item.target))
            {
                last_id = Some(existing.id.clone());
            } else {
                last_id = Some(item.id.clone());
                cap.items.push(item);
            }
        }
    }

    save_config(&cfg)?;
    broadcast_config(app, &cfg, last_id.clone());
    Ok(ConfigUpdatedPayload {
        config: cfg.clone(),
        focus_item_id: last_id,
    })
}

// -------------------- CAPSULE & WINDOW COMMANDS --------------------

#[tauri::command]
fn get_initial_state(state: tauri::State<'_, AppState>) -> InitialStatePayload {
    let active_capsule_id = state
        .active_capsule_id
        .lock()
        .map(|g| g.clone())
        .unwrap_or_else(|_| "main".to_string());
    let config = state.config.lock().map(|c| c.clone()).unwrap_or_default();

    InitialStatePayload {
        config,
        active_capsule_id,
        capsule_pinned: state.capsule_pinned.load(Ordering::Relaxed),
        games_pinned: state.games_pinned.load(Ordering::Relaxed),
    }
}

#[tauri::command]
async fn hide_window(app: AppHandle, window: WebviewWindow) {
    let label = window.label().to_string();
    if label == "settings" || label == "toast" {
        let _ = window.hide();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(35));
            let app_main = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(w) = app_main.get_webview_window(&label) {
                    let _ = w.close();
                }
            });
        });
    } else {
        let app_main = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(w) = app_main.get_webview_window(&label) {
                hide_launcher_window(&w);
            }
        });
    }
}

#[tauri::command]
fn notify_window_blur(window: WebviewWindow) {
    schedule_blur_hide_check(window.app_handle().clone(), window.label().to_string());
}

#[tauri::command]
fn set_window_pinned(
    window: WebviewWindow,
    pinned: bool,
    state: tauri::State<'_, AppState>,
) -> bool {
    state.set_window_pinned(window.label(), pinned);
    pinned
}

#[tauri::command]
fn set_blur_guard(active: bool, state: tauri::State<'_, AppState>) {
    state.suppress_blur_hide.store(active, Ordering::Relaxed);
}

#[tauri::command]
fn set_capsule_acrylic_mode(window: WebviewWindow, enabled: bool, state: tauri::State<'_, AppState>) {
    if window.label() == "capsule" {
        let (theme, opacity, pos, vis) = state
            .config
            .lock()
            .map(|c| {
                (
                    c.settings.capsule_theme.clone(),
                    c.settings.capsule_opacity,
                    c.settings.capsule_position.clone(),
                    c.settings.capsule_visible_count.clamp(3, 9),
                )
            })
            .unwrap_or_else(|_| ("dark".to_string(), 0.78, "bottom".to_string(), 5));
        let (w, h) = capsule_dimensions(&pos, vis, "none");
        configure_capsule_glass(&window, enabled, &theme, opacity, w, h);
    }
}

#[tauri::command]
fn set_capsule_flyout(window: WebviewWindow, mode: String) {
    if window.label() != "capsule" {
        return;
    }
    let (pos, _vis, acrylic, w, h) = capsule_layout_from_state(window.app_handle(), mode.as_str());
    position_capsule_window(&window, &pos, w, h, acrylic, mode != "none", false);
}

#[tauri::command]
fn start_games_drag(window: WebviewWindow, state: tauri::State<'_, AppState>) -> Result<(), String> {
    if window.label() == "games" && state.is_window_pinned("games") {
        window
            .start_dragging()
            .map_err(|e| format!("No se pudo mover la ventana: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
async fn launch_capsule_item(
    app: AppHandle,
    capsule_id: String,
    item_id: String,
) -> Result<(), String> {
    let (target, args, working_dir) = {
        let state = app.state::<AppState>();
        let cfg = state
            .config
            .lock()
            .map_err(|_| "No se pudo leer la configuración.".to_string())?;
        let cap = cfg
            .capsules
            .iter()
            .find(|c| c.id == capsule_id)
            .ok_or_else(|| "Cápsula no encontrada.".to_string())?;
        let item = cap
            .items
            .iter()
            .find(|i| i.id == item_id)
            .ok_or_else(|| "Elemento no encontrado.".to_string())?;
        (
            item.target.clone(),
            item.args.clone(),
            item.working_dir.clone(),
        )
    };

    if let Some(win) = app.get_webview_window("capsule") {
        let state = app.state::<AppState>();
        if !state.is_window_pinned("capsule") {
            hide_launcher_window(&win);
        }
    }

    tauri::async_runtime::spawn_blocking(move || {
        launch_target(&target, args.as_deref(), working_dir.as_deref())
    })
    .await
    .map_err(|e| format!("Error al lanzar proceso: {e}"))?
}

#[tauri::command]
fn rename_capsule_item(
    app: AppHandle,
    capsule_id: String,
    item_id: String,
    new_name: String,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return Err("El nombre no puede estar vacío.".to_string());
    }

    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
    if let Some(cap) = cfg.capsules.iter_mut().find(|c| c.id == capsule_id) {
        if let Some(item) = cap.items.iter_mut().find(|i| i.id == item_id) {
            item.name = trimmed.to_string();
        }
    }
    save_config(&cfg)?;
    let updated = cfg.clone();
    broadcast_config(&app, &updated, Some(item_id));
    Ok(updated)
}

#[tauri::command]
fn move_capsule_item(
    app: AppHandle,
    capsule_id: String,
    item_id: String,
    direction: i32,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;

    if let Some(cap) = cfg.capsules.iter_mut().find(|c| c.id == capsule_id) {
        let len = cap.items.len();
        if len > 1 {
            if let Some(idx) = cap.items.iter().position(|i| i.id == item_id) {
                let next_idx = if direction < 0 {
                    if idx == 0 { len - 1 } else { idx - 1 }
                } else {
                    (idx + 1) % len
                };
                cap.items.swap(idx, next_idx);
            }
        }
    }

    save_config(&cfg)?;
    let updated = cfg.clone();
    broadcast_config(&app, &updated, Some(item_id));
    Ok(updated)
}

#[tauri::command]
fn remove_capsule_item(
    app: AppHandle,
    capsule_id: String,
    item_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;

    if let Some(cap) = cfg.capsules.iter_mut().find(|c| c.id == capsule_id) {
        cap.items.retain(|i| i.id != item_id);
    }

    save_config(&cfg)?;
    let updated = cfg.clone();
    broadcast_config(&app, &updated, None);
    Ok(updated)
}

#[tauri::command]
async fn add_paths_to_capsule(
    app: AppHandle,
    capsule_id: String,
    paths: Vec<String>,
) -> Result<ConfigUpdatedPayload, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let path_bufs: Vec<PathBuf> = paths
            .into_iter()
            .map(|s| PathBuf::from(s.replace('/', "\\")))
            .collect();
        add_paths_internal(&app, &capsule_id, path_bufs)
    })
    .await
    .map_err(|e| format!("Error agregando elementos: {e}"))?
}

/// Runs a blocking native Windows file/folder dialog guaranteed to appear IN FRONT of `window_label`.
async fn run_native_dialog_for_window<T, F>(
    app: &AppHandle,
    window_label: &str,
    f: F,
) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce(isize) -> T + Send + 'static,
{
    app.state::<AppState>()
        .suppress_blur_hide
        .store(true, Ordering::Relaxed);

    let owner_hwnd = if let Some(wv) = app.get_webview_window(window_label) {
        let _ = wv.set_always_on_top(false);
        window_hwnd_isize(&wv)
    } else {
        0
    };

    let app_clone = app.clone();
    let label_owned = window_label.to_string();

    tauri::async_runtime::spawn_blocking(move || {
        let out = f(owner_hwnd);
        if let Some(wv) = app_clone.get_webview_window(&label_owned) {
            let _ = wv.set_always_on_top(true);
            let _ = wv.show();
            let _ = wv.set_focus();
        }
        app_clone
            .state::<AppState>()
            .suppress_blur_hide
            .store(false, Ordering::Relaxed);
        out
    })
    .await
    .map_err(|e| format!("Error ejecutando diálogo nativo: {e}"))
}

#[tauri::command]
async fn pick_and_add_to_capsule(
    app: AppHandle,
    capsule_id: String,
) -> Result<Option<ConfigUpdatedPayload>, String> {
    let picked = run_native_dialog_for_window(&app, "capsule", pick_files_native_dialog).await?;
    if picked.is_empty() {
        return Ok(None);
    }
    tauri::async_runtime::spawn_blocking(move || add_paths_internal(&app, &capsule_id, picked).map(Some))
        .await
        .map_err(|e| format!("Error agregando archivos: {e}"))?
}

#[tauri::command]
async fn scan_start_menu() -> Result<Vec<StartMenuEntry>, String> {
    tauri::async_runtime::spawn_blocking(scan_start_menu_apps)
        .await
        .map_err(|e| format!("Error escaneando Menú Inicio: {e}"))
}

#[tauri::command]
async fn ensure_icon(target: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || get_or_extract_icon(&target))
        .await
        .ok()
        .flatten()
}

// -------------------- GAMES HUB COMMANDS (HITO 3) --------------------

#[tauri::command]
async fn sync_steam_library(app: AppHandle) -> Result<AppConfig, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (updated, jobs) = {
            let state = app.state::<AppState>();
            let mut cfg = state
                .config
                .lock()
                .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
            let _ = sync_all_stores_into_config(&mut cfg);
            save_config(&cfg)?;
            let jobs = cfg
                .games
                .iter()
                .filter(|g| wants_launchbox_enrichment(g))
                .map(|g| job_from_entry(g, false))
                .collect::<Vec<_>>();
            (cfg.clone(), jobs)
        };
        broadcast_config(&app, &updated, None);
        spawn_auto_cover_batch(app.clone(), jobs);
        Ok(updated)
    })
    .await
    .map_err(|e| format!("Error sincronizando tiendas: {e}"))?
}

#[tauri::command]
async fn sync_epic_library(app: AppHandle) -> Result<AppConfig, String> {
    sync_steam_library(app).await
}

#[tauri::command]
async fn launch_game_item(app: AppHandle, game_id: String) -> Result<(), String> {
    let (target, expanded_args) = {
        let state = app.state::<AppState>();
        let cfg = state
            .config
            .lock()
            .map_err(|_| "No se pudo leer la configuración.".to_string())?;
        let game = cfg
            .games
            .iter()
            .find(|g| g.id == game_id)
            .ok_or_else(|| "Juego no encontrado.".to_string())?;

        let args_str = match (&game.args, &game.rom_path) {
            (Some(tpl), Some(rom)) if !rom.trim().is_empty() => {
                let win_rom = rom.replace('/', "\\");
                if tpl.contains("{rom}") {
                    Some(tpl.replace("{rom}", &format!("\"{}\"", win_rom)))
                } else {
                    Some(format!("{} \"{}\"", tpl.trim(), win_rom))
                }
            }
            (None, Some(rom)) if !rom.trim().is_empty() => {
                Some(format!("\"{}\"", rom.replace('/', "\\")))
            }
            (Some(tpl), _) if !tpl.trim().is_empty() => Some(tpl.clone()),
            _ => None,
        };

        (game.target.clone(), args_str)
    };

    if let Some(win) = app.get_webview_window("games") {
        let state = app.state::<AppState>();
        if !state.is_window_pinned("games") {
            hide_launcher_window(&win);
        }
    }

    tauri::async_runtime::spawn_blocking(move || launch_target(&target, expanded_args.as_deref(), None))
        .await
        .map_err(|e| format!("Error lanzando juego: {e}"))?
}

#[tauri::command]
async fn add_paths_to_games(
    app: AppHandle,
    category_id: String,
    paths: Vec<String>,
) -> Result<AppConfig, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let target_cat = if category_id == "epic" {
            "steam".to_string()
        } else {
            category_id
        };

        let mut added_for_covers: Vec<AutoCoverJob> = Vec::new();
        let mut built = Vec::new();

        for raw in paths {
            let pb = PathBuf::from(raw.replace('/', "\\"));
            if pb.is_dir() {
                built.extend(scan_games_directory(&pb, &target_cat));
            } else if pb.exists() {
                built.push(build_port_or_app_entry(&pb, &target_cat));
            }
        }

        if built.is_empty() {
            return Err("No se encontraron ejecutables de juegos válidos en esa ubicación.".to_string());
        }

        let updated = {
            let state = app.state::<AppState>();
            let mut cfg = state
                .config
                .lock()
                .map_err(|_| "Error de bloqueo de configuración.".to_string())?;

            let mut skipped = 0usize;
            for item in built {
                if is_duplicate_game(&cfg.games, &item) {
                    skipped += 1;
                    continue;
                }
                if wants_auto_cover(&item) || wants_launchbox_enrichment(&item) {
                    added_for_covers.push(job_from_entry(&item, false));
                }
                cfg.games.push(item);
            }
            if skipped > 0 {
                eprintln!("[FloatingAX] {skipped} elemento(s) ya existían y no se duplicaron.");
            }

            save_config(&cfg)?;
            cfg.clone()
        };

        broadcast_config(&app, &updated, None);
        spawn_auto_cover_batch(app.clone(), added_for_covers);

        Ok(updated)
    })
    .await
    .map_err(|e| format!("Error agregando juegos: {e}"))?
}

#[tauri::command]
async fn pick_and_add_game_folder(
    app: AppHandle,
    category_id: String,
) -> Result<Option<AppConfig>, String> {
    let chosen_dir = run_native_dialog_for_window(&app, "games", pick_folder_native).await?;
    let Some(folder) = chosen_dir else {
        return Ok(None);
    };
    let cfg = add_paths_to_games(app, category_id, vec![normalize_path_string(&folder)]).await?;
    Ok(Some(cfg))
}

#[tauri::command]
async fn pick_and_add_port_files(
    app: AppHandle,
    category_id: String,
) -> Result<Option<AppConfig>, String> {
    let picked = run_native_dialog_for_window(&app, "games", pick_files_native_dialog).await?;
    if picked.is_empty() {
        return Ok(None);
    }

    let str_paths: Vec<String> = picked
        .into_iter()
        .map(|p| normalize_path_string(&p))
        .collect();
    let cfg = add_paths_to_games(app, category_id, str_paths).await?;
    Ok(Some(cfg))
}

#[tauri::command]
async fn pick_single_file_for_hub(app: AppHandle) -> Result<Option<String>, String> {
    let chosen = run_native_dialog_for_window(&app, "games", pick_single_file_native).await?;
    Ok(chosen.map(|p| normalize_path_string(&p)))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveGameEntryInput {
    id: Option<String>,
    name: String,
    category_id: String,
    badge: String,
    target: String,
    args: Option<String>,
    rom_path: Option<String>,
    emulator_preset: Option<String>,
}

#[tauri::command]
async fn save_game_entry(
    app: AppHandle,
    input: SaveGameEntryInput,
) -> Result<AppConfig, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let trimmed_target = {
            let raw = input.target.trim().to_string();
            if raw.is_empty() {
                return Err("Debes seleccionar un ejecutable o destino.".to_string());
            }
            let pb = PathBuf::from(raw.replace('/', "\\"));
            crate::msstore::resolve_xboxgames_exe_to_shell_target(&pb).unwrap_or(raw)
        };

        let resolved_name = if input.name.trim().is_empty() {
            if let Some(ref rom) = input.rom_path {
                if !rom.trim().is_empty() {
                    clean_game_title(Path::new(&rom.replace('/', "\\")))
                } else {
                    clean_game_title(Path::new(&trimmed_target.replace('/', "\\")))
                }
            } else {
                clean_game_title(Path::new(&trimmed_target.replace('/', "\\")))
            }
        } else {
            input.name.trim().to_string()
        };

        let icon_path = get_or_extract_icon(&trimmed_target);
        let badge = if trimmed_target.to_lowercase().starts_with("shell:") && input.badge.trim().is_empty() {
            "MS STORE".to_string()
        } else {
            input.badge.trim().to_uppercase()
        };
        let sub_badge = if input.category_id == "ports" {
            Some("PORT".to_string())
        } else {
            None
        };

        let mut need_auto_cover: Option<AutoCoverJob> = None;

        let updated = {
            let state = app.state::<AppState>();
            let mut cfg = state
                .config
                .lock()
                .map_err(|_| "Error de bloqueo de configuración.".to_string())?;

            if let Some(existing_id) = input.id.filter(|s| !s.is_empty()) {
                if let Some(existing) = cfg.games.iter_mut().find(|g| g.id == existing_id) {
                    existing.name = resolved_name;
                    existing.category_id = input.category_id;
                    existing.badge = badge;
                    existing.sub_badge = sub_badge;
                    existing.target = trimmed_target;
                    existing.args = input.args.filter(|s| !s.trim().is_empty());
                    existing.rom_path = input.rom_path.filter(|s| !s.trim().is_empty());
                    existing.emulator_preset = input.emulator_preset;
                    if icon_path.is_some() {
                        existing.icon_path = icon_path;
                    }
                }
            } else {
                let new_id = make_item_id(&format!("{}_{}", trimmed_target, resolved_name));
                let new_entry = GameEntry {
                    id: new_id.clone(),
                    name: resolved_name.clone(),
                    category_id: input.category_id,
                    badge,
                    sub_badge,
                    target: trimmed_target,
                    args: input.args.filter(|s| !s.trim().is_empty()),
                    rom_path: input.rom_path.filter(|s| !s.trim().is_empty()),
                    emulator_preset: input.emulator_preset,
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
                };
                if is_duplicate_game(&cfg.games, &new_entry) {
                    return Err("Ese juego ya está en esta pestaña.".to_string());
                }
                if wants_auto_cover(&new_entry) {
                    need_auto_cover = Some(job_from_entry(&new_entry, false));
                }
                cfg.games.push(new_entry);
            }

            save_config(&cfg)?;
            cfg.clone()
        };

        broadcast_config(&app, &updated, None);

        if let Some(job) = need_auto_cover {
            spawn_auto_cover_batch(app, vec![job]);
        }

        Ok(updated)
    })
    .await
    .map_err(|e| format!("Error guardando juego: {e}"))?
}

#[tauri::command]
fn remove_game_item(
    app: AppHandle,
    game_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
    cfg.games.retain(|g| g.id != game_id);
    save_config(&cfg)?;
    let updated = cfg.clone();
    broadcast_config(&app, &updated, None);
    Ok(updated)
}

#[tauri::command]
fn add_game_category(
    app: AppHandle,
    name: String,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("El nombre de la categoría no puede estar vacío.".to_string());
    }
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;

    let slug: String = trimmed
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let id = format!("cat_{}_{}", slug, cfg.game_categories.len() + 1);

    cfg.game_categories.push(GameCategory {
        id,
        name: trimmed.to_uppercase(),
        kind: "custom".to_string(),
    });
    save_config(&cfg)?;
    let updated = cfg.clone();
    broadcast_config(&app, &updated, None);
    Ok(updated)
}

#[tauri::command]
fn remove_game_category(
    app: AppHandle,
    category_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    if ["steam", "epic", "ports", "emulators"].contains(&category_id.as_str()) {
        return Err("Las pestañas principales no se pueden eliminar.".to_string());
    }
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
    cfg.game_categories.retain(|c| c.id != category_id);
    cfg.games.retain(|g| g.category_id != category_id);
    save_config(&cfg)?;
    let updated = cfg.clone();
    broadcast_config(&app, &updated, None);
    Ok(updated)
}

#[tauri::command]
fn reorder_game_category(
    app: AppHandle,
    category_id: String,
    direction: String,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
    let len = cfg.game_categories.len();
    if len > 1 {
        if let Some(idx) = cfg.game_categories.iter().position(|c| c.id == category_id) {
            match direction.as_str() {
                "first" => {
                    let cat = cfg.game_categories.remove(idx);
                    cfg.game_categories.insert(0, cat);
                }
                "left" => {
                    if idx > 0 {
                        cfg.game_categories.swap(idx, idx - 1);
                    }
                }
                "right" => {
                    if idx + 1 < len {
                        cfg.game_categories.swap(idx, idx + 1);
                    }
                }
                _ => {}
            }
        }
    }
    save_config(&cfg)?;
    let updated = cfg.clone();
    broadcast_config(&app, &updated, None);
    Ok(updated)
}

#[tauri::command]
fn rename_game_category(
    app: AppHandle,
    category_id: String,
    new_name: String,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return Err("El nombre no puede estar vacío.".to_string());
    }
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
    if let Some(cat) = cfg.game_categories.iter_mut().find(|c| c.id == category_id) {
        cat.name = trimmed.to_uppercase();
    }
    save_config(&cfg)?;
    let updated = cfg.clone();
    broadcast_config(&app, &updated, None);
    Ok(updated)
}

#[tauri::command]
fn set_game_badges(
    app: AppHandle,
    game_id: String,
    badge: String,
    sub_badge: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
    if let Some(game) = cfg.games.iter_mut().find(|g| g.id == game_id) {
        game.badge = badge.trim().to_uppercase();
        game.sub_badge = sub_badge.map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty());
    }
    save_config(&cfg)?;
    let updated = cfg.clone();
    broadcast_config(&app, &updated, None);
    Ok(updated)
}

#[tauri::command]
async fn search_game_covers(app: AppHandle, query: String) -> Result<Vec<CoverCandidate>, String> {
    let api_key = app
        .state::<AppState>()
        .config
        .lock()
        .map(|c| c.settings.steamgriddb_api_key.clone())
        .unwrap_or_default();

    tauri::async_runtime::spawn_blocking(move || {
        let mut results = search_launchbox_covers(&query);
        if !api_key.trim().is_empty() {
            results.extend(search_steamgriddb_covers(&query, &api_key));
        }
        results.extend(search_steam_store_covers(&query));
        results.extend(search_epic_store_covers(&query));
        Ok(results)
    })
    .await
    .map_err(|e| format!("Error buscando portadas: {e}"))?
}

#[tauri::command]
async fn search_game_box3d_covers(
    query: String,
    preferred_slug: Option<String>,
) -> Result<Vec<CoverCandidate>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        Ok(search_launchbox_box3d_covers(
            &query,
            preferred_slug.as_deref(),
        ))
    })
    .await
    .map_err(|e| format!("Error buscando cajas 3D: {e}"))?
}

fn save_single_slot_cover(
    app: &AppHandle,
    game_id: &str,
    saved_path: String,
    is_box3d: bool,
) -> Result<AppConfig, String> {
    let state = app.state::<AppState>();
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
    if let Some(game) = cfg.games.iter_mut().find(|g| g.id == game_id) {
        if is_box3d {
            game.box3d_cover_path = Some(saved_path);
        } else {
            game.cover_path = Some(saved_path);
            game.cover_manual = true;
        }
    }
    save_config(&cfg)?;
    let updated = cfg.clone();
    broadcast_config(app, &updated, None);
    Ok(updated)
}

#[tauri::command]
async fn set_game_cover_from_url(
    app: AppHandle,
    game_id: String,
    url: String,
    details_slug: Option<String>,
    target_slot: Option<String>,
) -> Result<AppConfig, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let is_box3d = target_slot.as_deref() == Some("box3d");
        let clean_slug = details_slug.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

        if is_box3d {
            let saved_box3d = cache_png_from_url_max_width(&url, None, 420)?;
            let bundle = clean_slug.as_deref().map(fetch_and_cache_launchbox_bundle);
            let state = app.state::<AppState>();
            let mut cfg = state
                .config
                .lock()
                .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
            if let Some(game) = cfg.games.iter_mut().find(|g| g.id == game_id) {
                game.box3d_cover_path = Some(saved_box3d);
                if let Some(b) = bundle {
                    if game.back_cover_path.is_none() && b.back.is_some() {
                        game.back_cover_path = b.back;
                    }
                    if game.spine_cover_path.is_none() && b.spine.is_some() {
                        game.spine_cover_path = b.spine;
                    }
                    if game.banner_path.is_none() && b.banner.is_some() {
                        game.banner_path = b.banner;
                    }
                    if game.metadata.is_none() && b.metadata.is_some() {
                        game.metadata = b.metadata;
                    }
                }
                if clean_slug.is_some() && game.launchbox_slug.is_none() {
                    game.launchbox_slug = clean_slug;
                }
            }
            save_config(&cfg)?;
            let updated = cfg.clone();
            broadcast_config(&app, &updated, None);
            return Ok(updated);
        }

        let saved_cover = cache_cover_from_url(&url, None)?;
        let bundle = clean_slug.as_deref().map(fetch_and_cache_launchbox_bundle);

        let state = app.state::<AppState>();
        let mut cfg = state
            .config
            .lock()
            .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
        if let Some(game) = cfg.games.iter_mut().find(|g| g.id == game_id) {
            if let Some(b) = bundle {
                game.cover_path = Some(b.front.unwrap_or(saved_cover));
                if b.back.is_some() {
                    game.back_cover_path = b.back;
                }
                if b.spine.is_some() {
                    game.spine_cover_path = b.spine;
                }
                if b.box3d.is_some() {
                    game.box3d_cover_path = b.box3d;
                }
                if b.banner.is_some() {
                    game.banner_path = b.banner;
                }
                if b.metadata.is_some() {
                    game.metadata = b.metadata;
                }
            } else {
                game.cover_path = Some(saved_cover);
            }
            if clean_slug.is_some() {
                game.launchbox_slug = clean_slug;
            }
            game.cover_manual = true;
        }
        save_config(&cfg)?;
        let updated = cfg.clone();
        broadcast_config(&app, &updated, None);
        Ok(updated)
    })
    .await
    .map_err(|e| format!("Error aplicando portada: {e}"))?
}

#[tauri::command]
async fn refresh_game_launchbox_artwork(
    app: AppHandle,
    game_id: String,
) -> Result<AppConfig, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (title, badge, existing_slug, api_key) = {
            let state = app.state::<AppState>();
            let cfg = state
                .config
                .lock()
                .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
            let g = cfg
                .games
                .iter()
                .find(|g| g.id == game_id)
                .ok_or_else(|| "Juego no encontrado.".to_string())?;
            (
                g.name.clone(),
                effective_preferred_badge(g),
                g.launchbox_slug.clone(),
                cfg.settings.steamgriddb_api_key.clone(),
            )
        };

        let (
            cover_path,
            back_cover_path,
            spine_cover_path,
            box3d_cover_path,
            banner_path,
            launchbox_slug,
            detected_console,
            metadata,
        ) = if let Some(slug) = existing_slug {
            let b = fetch_and_cache_launchbox_bundle(&slug);
            (
                b.front,
                b.back,
                b.spine,
                b.box3d,
                b.banner,
                Some(slug),
                None,
                b.metadata,
            )
        } else {
            let res = auto_fetch_cover_and_console(&title, badge.as_deref(), &api_key);
            (
                res.cover_path,
                res.back_cover_path,
                res.spine_cover_path,
                res.box3d_cover_path,
                res.banner_path,
                res.launchbox_slug,
                res.detected_console,
                res.metadata,
            )
        };

        let state = app.state::<AppState>();
        let mut cfg = state
            .config
            .lock()
            .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
        if let Some(entry) = cfg.games.iter_mut().find(|g| g.id == game_id) {
            if let Some(cp) = cover_path {
                entry.cover_path = Some(cp);
                entry.cover_manual = false;
            }
            if back_cover_path.is_some() {
                entry.back_cover_path = back_cover_path;
            }
            if spine_cover_path.is_some() {
                entry.spine_cover_path = spine_cover_path;
            }
            if box3d_cover_path.is_some() {
                entry.box3d_cover_path = box3d_cover_path;
            }
            if banner_path.is_some() {
                entry.banner_path = banner_path;
            }
            if launchbox_slug.is_some() {
                entry.launchbox_slug = launchbox_slug;
            }
            if let Some(mut m) = metadata {
                let _ = translate_metadata_to_spanish(&mut m);
                entry.metadata = Some(m);
            } else if let Some(ref mut existing_meta) = entry.metadata {
                let _ = translate_metadata_to_spanish(existing_meta);
            }
            if let Some(console) = detected_console {
                if entry.category_id == "ports"
                    && (entry.badge.is_empty() || entry.badge == "PORT")
                {
                    entry.badge = console;
                    entry.sub_badge = Some("PORT".to_string());
                }
            }
        }
        save_config(&cfg)?;
        let updated = cfg.clone();
        broadcast_config(&app, &updated, None);
        Ok(updated)
    })
    .await
    .map_err(|e| format!("Error actualizando desde LaunchBox: {e}"))?
}

#[tauri::command]
fn refresh_all_launchbox_artwork(app: AppHandle, force_all: Option<bool>) -> Result<usize, String> {
    let refresh_everything = force_all.unwrap_or(false);
    let jobs: Vec<AutoCoverJob> = {
        let state = app.state::<AppState>();
        let cfg = state
            .config
            .lock()
            .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
        cfg.games
            .iter()
            .filter(|g| {
                is_cover_eligible_game(g)
                    && (refresh_everything
                        || g.cover_path.is_none()
                        || g.back_cover_path.is_none()
                        || g.spine_cover_path.is_none()
                        || g.box3d_cover_path.is_none()
                        || g.banner_path.is_none()
                        || g.metadata.is_none()
                        || g.metadata.as_ref().map(|m| !m.translated_es).unwrap_or(false))
            })
            .map(|g| {
                let force_front = if refresh_everything {
                    !g.cover_manual
                } else {
                    g.cover_path.is_none() && !g.cover_manual
                };
                job_from_entry(g, force_front)
            })
            .collect()
    };
    let count = jobs.len();
    spawn_auto_cover_batch(app, jobs);
    Ok(count)
}

#[tauri::command]
fn update_game_info(
    app: AppHandle,
    game_id: String,
    name: String,
    mut metadata: GameMetadata,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
    let game = cfg
        .games
        .iter_mut()
        .find(|g| g.id == game_id)
        .ok_or_else(|| "Juego no encontrado.".to_string())?;

    let clean_name = name.trim();
    if !clean_name.is_empty() {
        game.name = clean_name.to_string();
    }
    metadata.translated_es = true;
    game.metadata = Some(metadata);

    save_config(&cfg)?;
    let updated = cfg.clone();
    broadcast_config(&app, &updated, None);
    Ok(updated)
}

#[tauri::command]
async fn set_game_cover_from_bytes(
    app: AppHandle,
    game_id: String,
    bytes: Vec<u8>,
    target_slot: Option<String>,
) -> Result<AppConfig, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let is_box3d = target_slot.as_deref() == Some("box3d");
        let saved = if is_box3d {
            cache_png_from_bytes_max_width(&bytes, &game_id, 420)?
        } else {
            cache_cover_from_bytes(&bytes, &game_id)?
        };
        save_single_slot_cover(&app, &game_id, saved, is_box3d)
    })
    .await
    .map_err(|e| format!("Error guardando imagen pegada: {e}"))?
}

#[tauri::command]
fn clear_game_cover(
    app: AppHandle,
    game_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
    if let Some(game) = cfg.games.iter_mut().find(|g| g.id == game_id) {
        game.cover_path = None;
        game.back_cover_path = None;
        game.spine_cover_path = None;
        game.box3d_cover_path = None;
        game.banner_path = None;
        game.launchbox_slug = None;
        game.cover_manual = true;
    }
    save_config(&cfg)?;
    let updated = cfg.clone();
    broadcast_config(&app, &updated, None);
    Ok(updated)
}

#[tauri::command]
async fn pick_and_set_game_cover(
    app: AppHandle,
    game_id: String,
    target_slot: Option<String>,
) -> Result<Option<AppConfig>, String> {
    let chosen = run_native_dialog_for_window(&app, "games", pick_single_file_native).await?;
    let Some(file_path) = chosen else {
        return Ok(None);
    };

    tauri::async_runtime::spawn_blocking(move || {
        let is_box3d = target_slot.as_deref() == Some("box3d");
        let saved = if is_box3d {
            cache_png_from_file_max_width(&file_path, 420)?
        } else {
            cache_cover_from_file(&file_path, None)?
        };
        save_single_slot_cover(&app, &game_id, saved, is_box3d).map(Some)
    })
    .await
    .map_err(|e| format!("Error eligiendo portada: {e}"))?
}

#[tauri::command]
async fn pick_and_set_hub_background(app: AppHandle) -> Result<Option<AppConfig>, String> {
    let chosen = run_native_dialog_for_window(&app, "games", pick_single_file_native).await?;
    let Some(file_path) = chosen else {
        return Ok(None);
    };

    tauri::async_runtime::spawn_blocking(move || {
        let saved_bg = cache_background_from_file(&file_path)?;

        let state = app.state::<AppState>();
        let mut cfg = state
            .config
            .lock()
            .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
        cfg.settings.hub_background_path = Some(saved_bg);
        save_config(&cfg)?;
        let updated = cfg.clone();
        broadcast_config(&app, &updated, None);
        Ok(Some(updated))
    })
    .await
    .map_err(|e| format!("Error eligiendo fondo del Hub: {e}"))?
}

#[tauri::command]
fn clear_hub_background(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
    cfg.settings.hub_background_path = None;
    save_config(&cfg)?;
    let updated = cfg.clone();
    broadcast_config(&app, &updated, None);
    Ok(updated)
}

#[tauri::command]
fn save_steamgriddb_key(
    app: AppHandle,
    api_key: String,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
    cfg.settings.steamgriddb_api_key = api_key.trim().to_string();
    save_config(&cfg)?;
    let updated = cfg.clone();
    broadcast_config(&app, &updated, None);
    Ok(updated)
}

fn apply_all_global_shortcuts(app: &AppHandle, cfg: &AppConfig) -> Result<(), String> {
    let capsule_sc_str = cfg.settings.shortcut_capsule.trim();
    let games_sc_str = cfg.settings.shortcut_games.trim();

    let s_cap = Shortcut::from_str(capsule_sc_str)
        .map_err(|e| format!("Atajo inválido para Cápsula ('{capsule_sc_str}'): {e}"))?;
    let s_games = Shortcut::from_str(games_sc_str)
        .map_err(|e| format!("Atajo inválido para Hub de Juegos ('{games_sc_str}'): {e}"))?;

    if s_cap == s_games {
        return Err("Los atajos de Cápsula y Hub de Juegos no pueden ser iguales.".to_string());
    }

    let mut per_capsule: Vec<(Shortcut, String)> = Vec::new();
    for cap in &cfg.capsules {
        if cap.id == "main" {
            continue;
        }
        if let Some(ref raw) = cap.hotkey {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            let sc = Shortcut::from_str(trimmed).map_err(|e| {
                format!("Atajo inválido para cápsula '{}' ('{}'): {e}", cap.name, trimmed)
            })?;
            if sc == s_cap || sc == s_games || per_capsule.iter().any(|(prev, _)| *prev == sc) {
                return Err(format!(
                    "El atajo '{}' ya está asignado a otra ventana o cápsula.",
                    trimmed
                ));
            }
            per_capsule.push((sc, cap.id.clone()));
        }
    }

    let _ = app.global_shortcut().unregister_all();
    if let Err(err) = app.global_shortcut().register(s_cap) {
        eprintln!("[FloatingAX] No se pudo registrar atajo Cápsula ({capsule_sc_str}): {err}");
    }
    if let Err(err) = app.global_shortcut().register(s_games) {
        eprintln!("[FloatingAX] No se pudo registrar atajo Juegos ({games_sc_str}): {err}");
    }
    for (sc, cid) in &per_capsule {
        if let Err(err) = app.global_shortcut().register(*sc) {
            eprintln!("[FloatingAX] No se pudo registrar atajo cápsula ({cid}): {err}");
        }
    }

    if let Ok(mut guard) = app.state::<AppState>().shortcuts.lock() {
        *guard = RegisteredShortcuts {
            main_capsule: Some(s_cap),
            games: Some(s_games),
            per_capsule,
        };
    }
    Ok(())
}

#[tauri::command]
fn update_app_settings(
    app: AppHandle,
    mut settings: AppSettings,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    settings.capsule_visible_count = settings.capsule_visible_count.clamp(3, 9);
    settings.glass_opacity = settings.glass_opacity.clamp(0.05, 0.98);
    settings.capsule_opacity = settings.capsule_opacity.clamp(0.05, 0.98);
    settings.hub_opacity = settings.hub_opacity.clamp(0.05, 0.98);
    settings.capsule_icon_scale = settings.capsule_icon_scale.clamp(0.75, 1.25);
    settings.hub_background_dim = settings.hub_background_dim.clamp(0.0, 0.90);
    settings.hub_background_blur = settings.hub_background_blur.min(24);
    if !matches!(
        settings.capsule_position.as_str(),
        "bottom" | "top" | "left" | "right"
    ) {
        settings.capsule_position = "bottom".to_string();
    }

    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
    settings.hub_width = cfg.settings.hub_width.clamp(640.0, 1600.0);
    settings.hub_height = cfg.settings.hub_height.clamp(420.0, 1000.0);
    let mut temp_cfg = cfg.clone();
    temp_cfg.settings = settings.clone();
    apply_all_global_shortcuts(&app, &temp_cfg)?;

    let autolaunch = app.autolaunch();
    if settings.autostart {
        let _ = autolaunch.enable();
    } else {
        let _ = autolaunch.disable();
    }

    if let Some(capsule_win) = app.get_webview_window("capsule") {
        let (w, h) = capsule_dimensions(
            &settings.capsule_position,
            settings.capsule_visible_count,
            "none",
        );
        configure_capsule_glass(
            &capsule_win,
            settings.use_native_acrylic_capsule,
            &settings.capsule_theme,
            settings.capsule_opacity,
            w,
            h,
        );
        position_capsule_window(
            &capsule_win,
            &settings.capsule_position,
            w,
            h,
            settings.use_native_acrylic_capsule,
            false,
            false,
        );
    }
    if let Some(games_win) = app.get_webview_window("games") {
        apply_hub_theme_and_opacity(
            &games_win,
            &settings.hub_theme,
            settings.hub_opacity,
            settings.hub_acrylic,
        );
    }

    cfg.settings = settings;
    save_config(&cfg)?;
    let updated = cfg.clone();
    drop(cfg);

    rebuild_tray_menu(&app);
    broadcast_config(&app, &updated, None);
    Ok(updated)
}

#[tauri::command]
fn set_capsule_hotkey(
    app: AppHandle,
    capsule_id: String,
    hotkey: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    let normalized = hotkey
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;

    let prev = cfg
        .capsules
        .iter()
        .find(|c| c.id == capsule_id)
        .and_then(|c| c.hotkey.clone());

    if let Some(cap) = cfg.capsules.iter_mut().find(|c| c.id == capsule_id) {
        cap.hotkey = normalized;
    }

    if let Err(err) = apply_all_global_shortcuts(&app, &cfg) {
        if let Some(cap) = cfg.capsules.iter_mut().find(|c| c.id == capsule_id) {
            cap.hotkey = prev;
        }
        let _ = apply_all_global_shortcuts(&app, &cfg);
        return Err(err);
    }

    save_config(&cfg)?;
    let updated = cfg.clone();
    drop(cfg);

    rebuild_tray_menu(&app);
    broadcast_config(&app, &updated, None);
    Ok(updated)
}

#[tauri::command]
fn create_capsule(
    app: AppHandle,
    name: String,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("El nombre de la cápsula no puede estar vacío.".to_string());
    }

    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;

    let mut base_slug: String = trimmed
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    base_slug = base_slug.trim_matches('_').to_string();
    if base_slug.is_empty() {
        base_slug = "capsule".to_string();
    }
    let mut id = base_slug.clone();
    let mut counter = 2usize;
    while cfg.capsules.iter().any(|c| c.id == id) {
        id = format!("{}_{}", base_slug, counter);
        counter += 1;
    }

    cfg.capsules.push(CapsuleConfig {
        id,
        name: trimmed.to_string(),
        items: Vec::new(),
        hotkey: None,
    });
    save_config(&cfg)?;
    let updated = cfg.clone();
    drop(cfg);

    rebuild_tray_menu(&app);
    broadcast_config(&app, &updated, None);
    Ok(updated)
}

#[tauri::command]
fn rename_capsule(
    app: AppHandle,
    capsule_id: String,
    new_name: String,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return Err("El nombre no puede estar vacío.".to_string());
    }
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
    if let Some(cap) = cfg.capsules.iter_mut().find(|c| c.id == capsule_id) {
        cap.name = trimmed.to_string();
    }
    save_config(&cfg)?;
    let updated = cfg.clone();
    drop(cfg);

    rebuild_tray_menu(&app);
    broadcast_config(&app, &updated, None);
    Ok(updated)
}

#[tauri::command]
fn delete_capsule(
    app: AppHandle,
    capsule_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<AppConfig, String> {
    if capsule_id == "main" {
        return Err("La cápsula principal no se puede eliminar.".to_string());
    }

    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Error de bloqueo de configuración.".to_string())?;
    cfg.capsules.retain(|c| c.id != capsule_id);
    save_config(&cfg)?;
    let updated = cfg.clone();
    let _ = apply_all_global_shortcuts(&app, &updated);
    drop(cfg);

    if let Ok(mut active) = state.active_capsule_id.lock() {
        if *active == capsule_id {
            *active = "main".to_string();
            let _ = app.emit("capsule:select", "main");
        }
    }

    rebuild_tray_menu(&app);
    broadcast_config(&app, &updated, None);
    Ok(updated)
}

#[tauri::command]
fn open_capsule_by_id(app: AppHandle, capsule_id: String) {
    show_capsule_window(&app, Some(&capsule_id));
}

#[tauri::command]
async fn open_hub_settings(app: AppHandle) {
    show_settings_window(&app);
}

#[tauri::command]
async fn open_games_hub(app: AppHandle) {
    show_games_window(&app);
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return Err("URL externa no válida.".to_string());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", trimmed])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("No se pudo abrir el enlace: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
async fn check_for_updates() -> Result<updater::UpdateCheckResult, String> {
    tauri::async_runtime::spawn_blocking(updater::check_github_update)
        .await
        .map_err(|e| format!("Error comprobando actualización: {e}"))?
}

#[tauri::command]
async fn install_app_update(app: AppHandle, download_url: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || updater::download_and_launch_installer(&download_url))
        .await
        .map_err(|e| format!("Error ejecutando actualización: {e}"))??;

    let app_clone = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        app_clone
            .state::<AppState>()
            .quitting
            .store(true, Ordering::Relaxed);
        app_clone.exit(0);
    });
    Ok(())
}

#[tauri::command]
fn create_pin_shortcut(
    target_kind: String,
    capsule_id: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<String, String> {
    let capsule_name = if target_kind != "games" {
        let cid = capsule_id.as_deref().unwrap_or("main");
        state
            .config
            .lock()
            .ok()
            .and_then(|cfg| {
                cfg.capsules
                    .iter()
                    .find(|c| c.id == cid)
                    .map(|c| c.name.clone())
            })
    } else {
        None
    };

    shortcuts::create_taskbar_shortcut(
        &target_kind,
        capsule_id.as_deref(),
        capsule_name.as_deref(),
    )
}

#[tauri::command]
fn create_all_pin_shortcuts(state: tauri::State<'_, AppState>) -> Result<Vec<String>, String> {
    let capsules = state
        .config
        .lock()
        .map(|cfg| {
            cfg.capsules
                .iter()
                .map(|c| (c.id.clone(), c.name.clone()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let mut created = Vec::new();
    for (cid, cname) in capsules {
        created.push(shortcuts::create_taskbar_shortcut(
            "capsule",
            Some(&cid),
            Some(&cname),
        )?);
    }
    created.push(shortcuts::create_taskbar_shortcut("games", None, None)?);
    Ok(created)
}

#[tauri::command]
fn reveal_shortcuts_folder() -> Result<(), String> {
    shortcuts::open_shortcuts_folder()
}

fn build_tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let state = app.state::<AppState>();
    let (capsules, sc_cap, sc_games) = state
        .config
        .lock()
        .map(|cfg| {
            (
                cfg.capsules
                    .iter()
                    .map(|c| (c.id.clone(), c.name.clone(), c.hotkey.clone()))
                    .collect::<Vec<_>>(),
                cfg.settings.shortcut_capsule.clone(),
                cfg.settings.shortcut_games.clone(),
            )
        })
        .unwrap_or_else(|_| {
            (
                vec![("main".to_string(), "Principal".to_string(), None)],
                "Alt+Space".to_string(),
                "Alt+G".to_string(),
            )
        });

    let mut items: Vec<MenuItem<tauri::Wry>> = Vec::new();
    for (cid, cname, hotkey) in capsules {
        let label = if cid == "main" {
            format!("Cápsula: {} ({})", cname, sc_cap)
        } else if let Some(hk) = hotkey.as_deref().filter(|s| !s.trim().is_empty()) {
            format!("Cápsula: {} ({})", cname, hk)
        } else {
            format!("Cápsula: {} (--id={})", cname, cid)
        };
        items.push(MenuItem::with_id(
            app,
            format!("cap_open_{}", cid),
            label,
            true,
            None::<&str>,
        )?);
    }

    let open_games = MenuItem::with_id(
        app,
        "open_games",
        format!("Hub de Juegos ({})", sc_games),
        true,
        None::<&str>,
    )?;
    let open_settings = MenuItem::with_id(app, "open_settings", "Ajustes…", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Salir de FloatingAX", true, None::<&str>)?;

    let mut refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = Vec::new();
    for it in &items {
        refs.push(it);
    }
    refs.push(&sep1);
    refs.push(&open_games);
    refs.push(&open_settings);
    refs.push(&sep2);
    refs.push(&quit);

    Menu::with_items(app, &refs)
}

fn rebuild_tray_menu(app: &AppHandle) {
    if let Some(tray) = app.tray_by_id("floatingax-tray") {
        if let Ok(menu) = build_tray_menu(app) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_tray_menu(app)?;

    let mut builder = TrayIconBuilder::with_id("floatingax-tray")
        .tooltip("FloatingAX · por AlexP")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            if let Some(cid) = id.strip_prefix("cap_open_") {
                show_capsule_window(app, Some(cid));
                return;
            }
            match id {
                "open_games" => show_games_window(app),
                "open_settings" => show_settings_window(app),
                "quit" => {
                    app.state::<AppState>()
                        .quitting
                        .store(true, Ordering::Relaxed);
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_settings_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}

pub fn run() {
    let mut initial_config = load_or_init_config(|cfg| {
        seed_initial_capsules(cfg);
    });
    // v4 migration: unify STEAM + EPIC + RIOT into a single "TIENDAS" tab (`id: "steam"`), clean duplicates & bad auto-covers
    let mut cat_changed = false;
    let prev_cats_len = initial_config.game_categories.len();
    initial_config
        .game_categories
        .retain(|c| c.id != "epic");
    if initial_config.game_categories.len() != prev_cats_len {
        cat_changed = true;
    }
    if let Some(steam_cat) = initial_config
        .game_categories
        .iter_mut()
        .find(|c| c.id == "steam")
    {
        if steam_cat.name != "TIENDAS" {
            steam_cat.name = "TIENDAS".to_string();
            cat_changed = true;
        }
    } else {
        initial_config.game_categories.insert(
            0,
            GameCategory {
                id: "steam".to_string(),
                name: "TIENDAS".to_string(),
                kind: "steam".to_string(),
            },
        );
        cat_changed = true;
    }

    if initial_config.version < 4 {
        for g in &mut initial_config.games {
            if g.category_id == "epic" {
                g.category_id = "steam".to_string();
                g.sub_badge = None;
            }
            if g.category_id != "steam" {
                if !g.cover_manual {
                    g.cover_path = None;
                }
                if g.category_id == "emulators" && g.rom_path.is_none() {
                    g.cover_path = None;
                    g.cover_manual = false;
                }
            }
            g.name = normalize_search_query(&g.name);
            let p = PathBuf::from(g.target.replace('/', "\\"));
            if g.category_id == "ports" {
                let (top_badge, sub) = infer_badges_for_entry(&p, &g.name, "ports");
                g.badge = top_badge;
                g.sub_badge = sub;
            }
            if p.exists() {
                g.icon_path = get_or_extract_icon(&g.target);
            }
        }
        dedupe_games(&mut initial_config.games);
        initial_config.version = 4;
        let _ = save_config(&initial_config);
    }

    if initial_config.version < 5 {
        initial_config.settings.capsule_theme = initial_config.settings.theme.clone();
        initial_config.settings.hub_theme = initial_config.settings.theme.clone();
        initial_config.settings.capsule_accent_color = initial_config.settings.accent_color.clone();
        initial_config.settings.hub_accent_color = initial_config.settings.accent_color.clone();
        initial_config.settings.capsule_opacity =
            initial_config.settings.glass_opacity.clamp(0.05, 0.98);
        initial_config.settings.hub_opacity =
            initial_config.settings.glass_opacity.clamp(0.05, 0.58);
        initial_config.settings.hub_acrylic = false;
        initial_config.version = 5;
        let _ = save_config(&initial_config);
    } else if dedupe_games(&mut initial_config.games) || cat_changed {
        let _ = save_config(&initial_config);
    }

    // Upgrade existing PORTS/XboxGames entries to dual-badge + safe shell:AppsFolder target
    let mut upgraded_existing = false;
    for g in &mut initial_config.games {
        let p = PathBuf::from(g.target.replace('/', "\\"));
        if let Some(shell_target) = crate::msstore::resolve_xboxgames_exe_to_shell_target(&p) {
            g.target = shell_target;
            if g.category_id == "steam" || g.badge.is_empty() {
                g.badge = "MS STORE".to_string();
            }
            if let Some(ip) = get_or_extract_icon(&g.target) {
                g.icon_path = Some(ip);
            }
            upgraded_existing = true;
            continue;
        }
        if g.category_id == "ports" && g.sub_badge.is_none() {
            let clean = clean_game_title(&p);
            if g.name == "Play SSBU" || g.name.contains('™') {
                g.name = clean;
            }
            let (top_badge, sub) = infer_badges_for_entry(&p, &g.name, "ports");
            g.badge = top_badge;
            g.sub_badge = sub;
            if p.exists() {
                g.icon_path = get_or_extract_icon(&g.target);
            }
            upgraded_existing = true;
        }
    }
    if upgraded_existing {
        let _ = save_config(&initial_config);
    }

    for cap in &mut initial_config.capsules {
        for item in &mut cap.items {
            let needs_icon = item
                .icon_path
                .as_ref()
                .map(|p| !Path::new(&p.replace('/', "\\")).exists())
                .unwrap_or(true);
            if needs_icon {
                item.icon_path = get_or_extract_icon(&item.target);
            }
        }
    }

    tauri::Builder::default()
        .manage(AppState::new(initial_config))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--silent"]),
        ))
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            let req = parse_cli_args(argv.iter().skip(1));
            dispatch_launch_target(app, req.target, false, false);
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        let registered = app
                            .state::<AppState>()
                            .shortcuts
                            .lock()
                            .map(|g| g.clone())
                            .unwrap_or_default();
                        if registered.main_capsule.as_ref() == Some(shortcut) {
                            toggle_capsule_window(app, None);
                        } else if registered.games.as_ref() == Some(shortcut) {
                            toggle_games_window(app);
                        } else if let Some((_, cid)) = registered
                            .per_capsule
                            .iter()
                            .find(|(sc, _)| sc == shortcut)
                        {
                            toggle_capsule_window(app, Some(cid));
                        }
                    }
                })
                .build(),
        )
        .setup(move |app| {
            let handle = app.handle().clone();
            let cfg_snap = app
                .state::<AppState>()
                .config
                .lock()
                .map(|c| c.clone())
                .unwrap_or_default();

            let (cw, ch) = capsule_dimensions(
                &cfg_snap.settings.capsule_position,
                cfg_snap.settings.capsule_visible_count,
                "none",
            );
            if let Some(capsule_win) = app.get_webview_window("capsule") {
                configure_capsule_glass(
                    &capsule_win,
                    cfg_snap.settings.use_native_acrylic_capsule,
                    &cfg_snap.settings.capsule_theme,
                    cfg_snap.settings.capsule_opacity,
                    cw,
                    ch,
                );
                position_capsule_window(
                    &capsule_win,
                    &cfg_snap.settings.capsule_position,
                    cw,
                    ch,
                    cfg_snap.settings.use_native_acrylic_capsule,
                    false,
                    true,
                );
            }

            setup_tray(&handle)?;

            let _ = apply_all_global_shortcuts(&handle, &cfg_snap);
            if cfg_snap.settings.autostart {
                let _ = handle.autolaunch().enable();
            }

            // Non-blocking background Steam + Epic + Riot Auto-Sync + missing Cover Fetch on startup
            let sync_handle = handle.clone();
            std::thread::spawn(move || {
                let mut temp_cfg = sync_handle
                    .state::<AppState>()
                    .config
                    .lock()
                    .map(|c| c.clone())
                    .unwrap_or_default();

                let _jobs = sync_all_stores_into_config(&mut temp_cfg);

                let merged_jobs = {
                    let state = sync_handle.state::<AppState>();
                    let lock_res = state.config.lock();
                    if let Ok(mut live_cfg) = lock_res {
                        live_cfg.games.retain(|g| g.category_id != "steam" && g.category_id != "epic");
                        for g in temp_cfg
                            .games
                            .into_iter()
                            .filter(|g| g.category_id == "steam")
                        {
                            live_cfg.games.push(g);
                        }
                        dedupe_games(&mut live_cfg.games);
                        let _ = save_config(&live_cfg);
                        broadcast_config(&sync_handle, &live_cfg, None);
                        live_cfg
                            .games
                            .iter()
                            .filter(|g| wants_auto_cover(g) || wants_launchbox_enrichment(g))
                            .map(|g| job_from_entry(g, false))
                            .collect::<Vec<_>>()
                    } else {
                        Vec::new()
                    }
                };
                spawn_auto_cover_batch(sync_handle.clone(), merged_jobs);
            });

            let initial_req = parse_cli_args(std::env::args().skip(1));
            dispatch_launch_target(&handle, initial_req.target, initial_req.silent, true);

            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::Resized(phys) => {
                if window.label() == "games" && window.is_visible().unwrap_or(false) {
                    let scale = window.scale_factor().unwrap_or(1.0).max(0.5);
                    let lw = (phys.width as f64 / scale).clamp(640.0, 1600.0);
                    let lh = (phys.height as f64 / scale).clamp(420.0, 1000.0);
                    let state = window.state::<AppState>();
                    let lock_res = state.config.lock();
                    if let Ok(mut cfg) = lock_res {
                        cfg.settings.hub_width = lw;
                        cfg.settings.hub_height = lh;
                    }
                }
            }
            WindowEvent::CloseRequested { api, .. } => {
                let label = window.label();
                if label == "settings" || label == "toast" {
                    return;
                }
                let state = window.state::<AppState>();
                if !state.quitting.load(Ordering::Relaxed) {
                    api.prevent_close();
                    if let Some(wv) = window.app_handle().get_webview_window(label) {
                        hide_launcher_window(&wv);
                    }
                }
            }
            WindowEvent::DragDrop(drag_ev) => {
                let app = window.app_handle().clone();
                let label = window.label().to_string();
                let state = app.state::<AppState>();

                match drag_ev {
                    DragDropEvent::Enter { .. } => {
                        state.suppress_blur_hide.store(true, Ordering::Relaxed);
                        if label == "capsule" {
                            let _ = window.emit("capsule:drag-hover", true);
                        } else if label == "games" {
                            let _ = window.emit("games:drag-hover", true);
                        }
                    }
                    DragDropEvent::Leave => {
                        state.suppress_blur_hide.store(false, Ordering::Relaxed);
                        if label == "capsule" {
                            let _ = window.emit("capsule:drag-hover", false);
                        } else if label == "games" {
                            let _ = window.emit("games:drag-hover", false);
                        }
                    }
                    DragDropEvent::Drop { paths, .. } => {
                        state.suppress_blur_hide.store(false, Ordering::Relaxed);
                        if label == "capsule" {
                            let _ = window.emit("capsule:drag-hover", false);
                            if !paths.is_empty() {
                                let dropped = paths.clone();
                                let active_id = state
                                    .active_capsule_id
                                    .lock()
                                    .map(|g| g.clone())
                                    .unwrap_or_else(|_| "main".to_string());
                                std::thread::spawn(move || {
                                    let _ = add_paths_internal(&app, &active_id, dropped);
                                    if let Some(wv) = app.get_webview_window("capsule") {
                                        let _ = wv.set_focus();
                                    }
                                });
                            }
                        } else if label == "games" {
                            let _ = window.emit("games:drag-hover", false);
                            if !paths.is_empty() {
                                let str_paths: Vec<String> = paths
                                    .iter()
                                    .map(|p| normalize_path_string(p))
                                    .collect();
                                let _ = window.emit("games:dropped-paths", str_paths);
                                if let Some(wv) = app.get_webview_window("games") {
                                    let _ = wv.set_focus();
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            WindowEvent::Focused(false) => {
                schedule_blur_hide_check(window.app_handle().clone(), window.label().to_string());
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            get_initial_state,
            hide_window,
            notify_window_blur,
            set_window_pinned,
            set_blur_guard,
            set_capsule_acrylic_mode,
            set_capsule_flyout,
            start_games_drag,
            launch_capsule_item,
            rename_capsule_item,
            move_capsule_item,
            remove_capsule_item,
            add_paths_to_capsule,
            pick_and_add_to_capsule,
            scan_start_menu,
            ensure_icon,
            sync_steam_library,
            sync_epic_library,
            launch_game_item,
            add_paths_to_games,
            pick_and_add_game_folder,
            pick_and_add_port_files,
            pick_single_file_for_hub,
            save_game_entry,
            remove_game_item,
            add_game_category,
            remove_game_category,
            reorder_game_category,
            rename_game_category,
            set_game_badges,
            search_game_covers,
            search_game_box3d_covers,
            set_game_cover_from_url,
            refresh_game_launchbox_artwork,
            refresh_all_launchbox_artwork,
            update_game_info,
            set_game_cover_from_bytes,
            clear_game_cover,
            pick_and_set_game_cover,
            pick_and_set_hub_background,
            clear_hub_background,
            save_steamgriddb_key,
            update_app_settings,
            set_capsule_hotkey,
            create_capsule,
            rename_capsule,
            delete_capsule,
            open_capsule_by_id,
            open_hub_settings,
            open_games_hub,
            open_external_url,
            check_for_updates,
            install_app_update,
            create_pin_shortcut,
            create_all_pin_shortcuts,
            reveal_shortcuts_folder
        ])
        .run(tauri::generate_context!())
        .expect("error while running FloatingAX");
}
