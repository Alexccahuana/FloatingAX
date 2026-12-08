use tauri::{Manager, PhysicalPosition, PhysicalSize, Position, Size, WebviewWindow};

#[cfg(windows)]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(windows)]
use windows::Win32::{
    Foundation::{BOOL, HWND},
    Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DONOTROUND, DWMWCP_ROUND,
    },
    Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn, HRGN},
};

#[cfg(windows)]
const DWM_COLOR_NONE: u32 = 0xFFFFFFFE;

#[cfg(windows)]
fn extract_hwnd(window: &WebviewWindow) -> Option<HWND> {
    let handle = window.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => Some(HWND(win32.hwnd.get() as *mut core::ffi::c_void)),
        _ => None,
    }
}

pub fn window_hwnd_isize(window: &WebviewWindow) -> isize {
    #[cfg(windows)]
    {
        extract_hwnd(window).map(|h| h.0 as isize).unwrap_or(0)
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        0
    }
}

pub fn capsule_main_length(visible_count: usize) -> f64 {
    match visible_count.clamp(3, 9) {
        3 => 248.0,
        4 => 304.0,
        5 => 360.0,
        6 => 414.0,
        7 => 468.0,
        8 => 522.0,
        _ => 576.0,
    }
}

pub fn capsule_dimensions(position: &str, visible_count: usize, flyout_mode: &str) -> (f64, f64) {
    let len = capsule_main_length(visible_count);
    let is_vertical = position == "left" || position == "right";
    if is_vertical {
        match flyout_mode {
            "menu" => (348.0, len.max(380.0)),
            "rename" => (422.0, len.max(120.0)),
            "start_menu" => (532.0, len.max(380.0)),
            _ => (96.0, len),
        }
    } else {
        match flyout_mode {
            "menu" => (len.max(360.0), 406.0),
            "rename" => (len.max(360.0), 178.0),
            "start_menu" => (len.max(420.0), 416.0),
            _ => (len, 96.0),
        }
    }
}

pub fn configure_capsule_glass(
    window: &WebviewWindow,
    use_native_blur: bool,
    theme: &str,
    opacity: f32,
    logical_w: f64,
    logical_h: f64,
) {
    #[cfg(windows)]
    if let Some(hwnd) = extract_hwnd(window) {
        unsafe {
            let corner_pref = DWMWCP_DONOTROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner_pref as *const _ as *const _,
                std::mem::size_of_val(&corner_pref) as u32,
            );
            let border_none: u32 = DWM_COLOR_NONE;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                &border_none as *const _ as *const _,
                std::mem::size_of_val(&border_none) as u32,
            );

            // Never leave Windows 11 DWMSBT_TRANSIENTWINDOW opaque backdrop active
            let _ = window_vibrancy::clear_acrylic(window);

            if use_native_blur {
                let scale: f64 = window.scale_factor().unwrap_or(1.0);
                let phys_w = (logical_w * scale).round() as i32;
                let phys_h = (logical_h * scale).round() as i32;
                let radius = phys_w.min(phys_h);
                let hrgn = CreateRoundRectRgn(0, 0, phys_w + 1, phys_h + 1, radius, radius);
                if !hrgn.is_invalid() {
                    let _ = SetWindowRgn(hwnd, hrgn, BOOL(1));
                }
                let is_light = match theme {
                    "light" => true,
                    "system" => window
                        .theme()
                        .map(|t| matches!(t, tauri::Theme::Light))
                        .unwrap_or(false),
                    _ => false,
                };
                let alpha = (opacity.clamp(0.05, 0.98) * 140.0).round().max(6.0) as u8;
                let color = if is_light {
                    (238, 242, 250, alpha)
                } else {
                    (18, 22, 32, alpha)
                };
                let _ = window_vibrancy::apply_blur(window, Some(color));
            } else {
                let _ = window_vibrancy::clear_blur(window);
                let _ = SetWindowRgn(hwnd, HRGN::default(), BOOL(1));
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, use_native_blur, theme, opacity, logical_w, logical_h);
    }
}

pub fn configure_hub_glass(window: &WebviewWindow) {
    #[cfg(windows)]
    if let Some(hwnd) = extract_hwnd(window) {
        unsafe {
            let corner_pref = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner_pref as *const _ as *const _,
                std::mem::size_of_val(&corner_pref) as u32,
            );
            let border_none: u32 = DWM_COLOR_NONE;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                &border_none as *const _ as *const _,
                std::mem::size_of_val(&border_none) as u32,
            );
        }
        // Explicitly disable Windows 11 SystemBackdrop (DWMSBT_TRANSIENTWINDOW) so true transparency works
        let _ = window_vibrancy::clear_acrylic(window);
        let _ = window_vibrancy::clear_blur(window);
    }
}

pub fn apply_hub_theme_and_opacity(
    window: &WebviewWindow,
    theme: &str,
    opacity: f32,
    use_blur: bool,
) {
    #[cfg(windows)]
    {
        let _ = window_vibrancy::clear_acrylic(window);
        if !use_blur {
            let _ = window_vibrancy::clear_blur(window);
            return;
        }
        let is_light = match theme {
            "light" => true,
            "system" => window
                .theme()
                .map(|t| matches!(t, tauri::Theme::Light))
                .unwrap_or(false),
            _ => false,
        };
        let alpha = (opacity.clamp(0.05, 0.98) * 140.0).round().max(6.0) as u8;
        let color = if is_light {
            (235, 240, 248, alpha)
        } else {
            (16, 20, 30, alpha)
        };
        let _ = window_vibrancy::apply_blur(window, Some(color));
    }
    #[cfg(not(windows))]
    {
        let _ = (window, theme, opacity, use_blur);
    }
}

fn find_active_monitor(window: &WebviewWindow, prefer_cursor: bool) -> Option<tauri::Monitor> {
    let app = window.app_handle();
    if !prefer_cursor {
        if let Some(m) = window.current_monitor().ok().flatten() {
            return Some(m);
        }
    }

    let cursor_opt = app.cursor_position().ok();
    let monitors = app.available_monitors().unwrap_or_default();

    cursor_opt
        .and_then(|cursor| {
            monitors.into_iter().find(|m| {
                let pos = m.position();
                let size = m.size();
                let cx = cursor.x.round() as i32;
                let cy = cursor.y.round() as i32;
                cx >= pos.x
                    && cx < pos.x + size.width as i32
                    && cy >= pos.y
                    && cy < pos.y + size.height as i32
            })
        })
        .or_else(|| window.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())
}

/// Positions and sizes the Capsule window on the active monitor's `work_area`
/// according to `position` (`"bottom" | "top" | "left" | "right"`).
pub fn position_capsule_window(
    window: &WebviewWindow,
    position: &str,
    logical_w: f64,
    logical_h: f64,
    use_acrylic: bool,
    flyout_open: bool,
    prefer_cursor: bool,
) {
    if let Some(monitor) = find_active_monitor(window, prefer_cursor) {
        let scale: f64 = monitor.scale_factor();
        let work = monitor.work_area();

        let phys_w = (logical_w * scale).round() as u32;
        let phys_h = (logical_h * scale).round() as u32;
        let gap = (12.0 * scale).round() as i32;

        let (x, y) = match position {
            "top" => (
                work.position.x + ((work.size.width as i32 - phys_w as i32) / 2),
                work.position.y + gap,
            ),
            "left" => (
                work.position.x + gap,
                work.position.y + ((work.size.height as i32 - phys_h as i32) / 2),
            ),
            "right" => (
                work.position.x + (work.size.width as i32 - phys_w as i32 - gap),
                work.position.y + ((work.size.height as i32 - phys_h as i32) / 2),
            ),
            _ => (
                work.position.x + ((work.size.width as i32 - phys_w as i32) / 2),
                work.position.y + (work.size.height as i32 - phys_h as i32 - gap),
            ),
        };

        #[cfg(windows)]
        if let Some(hwnd) = extract_hwnd(window) {
            unsafe {
                if use_acrylic && !flyout_open {
                    let iw = phys_w as i32;
                    let ih = phys_h as i32;
                    let radius = iw.min(ih);
                    let hrgn = CreateRoundRectRgn(0, 0, iw + 1, ih + 1, radius, radius);
                    if !hrgn.is_invalid() {
                        let _ = SetWindowRgn(hwnd, hrgn, BOOL(1));
                    }
                } else {
                    let _ = SetWindowRgn(hwnd, HRGN::default(), BOOL(1));
                }
            }
        }

        let _ = window.set_size(Size::Physical(PhysicalSize::new(phys_w, phys_h)));
        let _ = window.set_position(Position::Physical(PhysicalPosition::new(x, y)));
    }
}

/// Resizes and positions the window centered horizontally over the monitor's `work_area`,
/// anchored `12px` above the taskbar so expanding upward for context menus / pickers
/// keeps the bottom pill completely stationary.
pub fn set_size_and_anchor_above_taskbar(
    window: &WebviewWindow,
    logical_w: f64,
    logical_h: f64,
    prefer_cursor: bool,
) {
    if let Some(monitor) = find_active_monitor(window, prefer_cursor) {
        let scale: f64 = monitor.scale_factor();
        let work = monitor.work_area();

        let phys_w = (logical_w * scale).round() as u32;
        let phys_h = (logical_h * scale).round() as u32;

        let bottom_gap = (12.0 * scale).round() as i32;
        let x = work.position.x + ((work.size.width as i32 - phys_w as i32) / 2);
        let y = work.position.y + (work.size.height as i32 - phys_h as i32 - bottom_gap);

        #[cfg(windows)]
        if logical_h > 100.0 {
            if let Some(hwnd) = extract_hwnd(window) {
                unsafe {
                    let _ = SetWindowRgn(hwnd, HRGN::default(), BOOL(1));
                }
            }
        }

        let _ = window.set_size(Size::Physical(PhysicalSize::new(phys_w, phys_h)));
        let _ = window.set_position(Position::Physical(PhysicalPosition::new(x, y)));
    }
}

pub fn position_above_taskbar(window: &WebviewWindow, logical_w: f64, logical_h: f64) {
    set_size_and_anchor_above_taskbar(window, logical_w, logical_h, true);
}

/// Positions a compact overlay window (e.g. startup `FloatingAX ON` toast) at the top center
/// of the active monitor's work area.
pub fn position_top_center(window: &WebviewWindow, logical_w: f64, logical_h: f64) {
    if let Some(monitor) = find_active_monitor(window, false) {
        let scale: f64 = monitor.scale_factor();
        let work = monitor.work_area();

        let phys_w = (logical_w * scale).round() as u32;
        let phys_h = (logical_h * scale).round() as u32;
        let top_gap = (14.0 * scale).round() as i32;
        let x = work.position.x + ((work.size.width as i32 - phys_w as i32) / 2);
        let y = work.position.y + top_gap;

        let _ = window.set_size(Size::Physical(PhysicalSize::new(phys_w, phys_h)));
        let _ = window.set_position(Position::Physical(PhysicalPosition::new(x, y)));
    }
}

/// Centers a standard window (e.g. standalone Settings) inside the active monitor's work area,
/// clamping dimensions so it never overflows smaller screens.
pub fn position_centered(window: &WebviewWindow, logical_w: f64, logical_h: f64) {
    if let Some(monitor) = find_active_monitor(window, true) {
        let scale: f64 = monitor.scale_factor();
        let work = monitor.work_area();

        let max_w = ((work.size.width as f64) / scale - 24.0).max(400.0);
        let max_h = ((work.size.height as f64) / scale - 24.0).max(360.0);
        let eff_w = logical_w.min(max_w);
        let eff_h = logical_h.min(max_h);

        let phys_w = (eff_w * scale).round() as u32;
        let phys_h = (eff_h * scale).round() as u32;
        let x = work.position.x + ((work.size.width as i32 - phys_w as i32) / 2);
        let y = work.position.y + ((work.size.height as i32 - phys_h as i32) / 2);

        let _ = window.set_size(Size::Physical(PhysicalSize::new(phys_w, phys_h)));
        let _ = window.set_position(Position::Physical(PhysicalPosition::new(x, y)));
    }
}
