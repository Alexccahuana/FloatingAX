use crate::config::app_data_root;
use crate::launcher::launch_target;
use image::{codecs::png::PngEncoder, ColorType, ImageEncoder};
use std::fs;
use std::path::{Path, PathBuf};

#[cfg(windows)]
use windows::{
    core::{Interface, GUID, PCWSTR, PROPVARIANT},
    Win32::{
        Foundation::BOOL,
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED,
        },
        UI::Shell::{
            IShellLinkW,
            PropertiesSystem::{IPropertyStore, PROPERTYKEY},
            ShellLink,
        },
    },
};

pub fn shortcuts_storage_dir() -> PathBuf {
    let dir = app_data_root().join("Shortcuts");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn shortcut_icons_dir() -> PathBuf {
    let dir = app_data_root().join("icons");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn desktop_dir() -> PathBuf {
    dirs::desktop_dir().unwrap_or_else(shortcuts_storage_dir)
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '-',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "Principal".to_string()
    } else {
        trimmed.to_string()
    }
}

fn capsule_accent_rgb(capsule_id: &str) -> (u8, u8, u8) {
    if capsule_id == "main" {
        return (56, 189, 248); // Cyan
    }
    if capsule_id == "office" {
        return (52, 211, 153); // Emerald
    }
    let palette: &[(u8, u8, u8)] = &[
        (251, 191, 36),  // Amber
        (244, 114, 182), // Pink/Rose
        (167, 139, 250), // Violet
        (52, 211, 153),  // Emerald
        (96, 165, 250),  // Blue
    ];
    let mut h: usize = 0;
    for b in capsule_id.as_bytes() {
        h = h.wrapping_mul(31).wrapping_add(*b as usize);
    }
    palette[h % palette.len()]
}

fn render_icon_png(size: u32, is_games: bool, accent: (u8, u8, u8)) -> Result<Vec<u8>, String> {
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let cx = (size as f32 - 1.0) / 2.0;
    let cy = (size as f32 - 1.0) / 2.0;
    let r_outer = size as f32 * 0.44;
    let corner = size as f32 * 0.24;

    for y in 0..size {
        for x in 0..size {
            let dx = ((x as f32 - cx).abs() - (r_outer - corner)).max(0.0);
            let dy = ((y as f32 - cy).abs() - (r_outer - corner)).max(0.0);
            let dist = dx.hypot(dy) - corner;
            if dist > 1.0 {
                continue;
            }
            let alpha = (0.5 - dist).clamp(0.0, 1.0);
            let ny = y as f32 / (size.saturating_sub(1).max(1) as f32);
            let nx = x as f32 / (size.saturating_sub(1).max(1) as f32);

            let mut r = 18.0 + 18.0 * (1.0 - ny);
            let mut g = 23.0 + 24.0 * (1.0 - ny);
            let mut b = 36.0 + 38.0 * (1.0 - ny);

            if is_games {
                // 2x2 vertical cover grid motif in indigo-violet
                let in_left = nx >= 0.26 && nx <= 0.46;
                let in_right = nx >= 0.54 && nx <= 0.74;
                let in_top = ny >= 0.22 && ny <= 0.47;
                let in_bot = ny >= 0.53 && ny <= 0.78;
                if (in_left || in_right) && (in_top || in_bot) {
                    let bright = if (in_left && in_top) || (in_right && in_bot) {
                        1.0
                    } else {
                        0.72
                    };
                    r = 129.0 * bright;
                    g = 140.0 * bright;
                    b = 248.0 * bright;
                }
            } else {
                // Horizontal pill bar + illuminated center slot motif
                let pill_dy = (ny - 0.52).abs();
                let pill_dx = ((nx - 0.5).abs() - 0.23).max(0.0);
                let pill_d = pill_dx.hypot(pill_dy);
                if pill_d < 0.145 {
                    let t = ((0.145 - pill_d) / 0.03).clamp(0.0, 1.0);
                    r = r * (1.0 - t) + (accent.0 as f32 * 0.55) * t;
                    g = g * (1.0 - t) + (accent.1 as f32 * 0.55) * t;
                    b = b * (1.0 - t) + (accent.2 as f32 * 0.55) * t;
                }
                // Bright center tile
                if (nx - 0.5).abs() < 0.105 && (ny - 0.52).abs() < 0.105 {
                    r = accent.0 as f32;
                    g = accent.1 as f32;
                    b = accent.2 as f32;
                }
            }

            // Crisp specular glass border
            if dist.abs() < 1.25 {
                r = (r + 58.0).min(255.0);
                g = (g + 68.0).min(255.0);
                b = (b + 88.0).min(255.0);
            }

            let idx = ((y * size + x) * 4) as usize;
            rgba[idx] = r.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = g.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = b.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    let mut png_bytes = Vec::new();
    let encoder = PngEncoder::new(&mut png_bytes);
    encoder
        .write_image(&rgba, size, size, ColorType::Rgba8.into())
        .map_err(|e| format!("Error codificando ícono PNG: {e}"))?;
    Ok(png_bytes)
}

/// Ensures a distinctive multi-resolution `.ico` file exists in `%APPDATA%/GlassDock/icons/`.
pub fn ensure_shortcut_ico(is_games: bool, capsule_id: Option<&str>) -> Result<PathBuf, String> {
    let dir = shortcut_icons_dir();
    let (fname, accent) = if is_games {
        ("games_hub.ico".to_string(), (129, 140, 248))
    } else {
        let cid = capsule_id.unwrap_or("main");
        (format!("capsule_{}.ico", sanitize_filename(cid)), capsule_accent_rgb(cid))
    };

    let ico_path = dir.join(fname);
    if ico_path.exists() {
        return Ok(ico_path);
    }

    let png32 = render_icon_png(32, is_games, accent)?;
    let png64 = render_icon_png(64, is_games, accent)?;
    let png256 = render_icon_png(256, is_games, accent)?;

    let entries: &[(u8, &[u8])] = &[(32, &png32), (64, &png64), (0, &png256)];
    let mut out = Vec::new();
    // ICONDIR header: reserved=0, type=1 (ICO), count=3
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());

    let mut offset: u32 = 6 + (16 * entries.len() as u32);
    for (wh, data) in entries {
        out.push(*wh);
        out.push(*wh);
        out.push(0);
        out.push(0);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in entries {
        out.extend_from_slice(data);
    }

    fs::write(&ico_path, out).map_err(|e| format!("Error guardando .ico: {e}"))?;
    Ok(ico_path)
}

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
#[repr(C)]
struct RawPropVariant {
    vt: u16,
    reserved1: u16,
    reserved2: u16,
    reserved3: u16,
    ptr: *const u16,
    pad: usize,
}

#[cfg(windows)]
const PKEY_APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3),
    pid: 5,
};

#[cfg(windows)]
fn write_lnk_file(
    lnk_path: &Path,
    exe_path: &Path,
    args: &str,
    description: &str,
    ico_path: &Path,
    app_user_model_id: &str,
) -> Result<(), String> {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = hr.is_ok();

        let res: Result<(), String> = (|| {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("No se pudo crear IShellLinkW: {e}"))?;

            let exe_w = to_wide(&exe_path.to_string_lossy());
            let args_w = to_wide(args);
            let desc_w = to_wide(description);
            let ico_w = to_wide(&ico_path.to_string_lossy());
            let work_dir = exe_path
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            let dir_w = to_wide(&work_dir);

            link.SetPath(PCWSTR(exe_w.as_ptr()))
                .map_err(|e| format!("SetPath error: {e}"))?;
            link.SetArguments(PCWSTR(args_w.as_ptr()))
                .map_err(|e| format!("SetArguments error: {e}"))?;
            if !work_dir.is_empty() {
                let _ = link.SetWorkingDirectory(PCWSTR(dir_w.as_ptr()));
            }
            let _ = link.SetDescription(PCWSTR(desc_w.as_ptr()));
            let _ = link.SetIconLocation(PCWSTR(ico_w.as_ptr()), 0);

            // Assign a distinct System.AppUserModel.ID so Windows 11 pins each capsule & Hub separately!
            if let Ok(store) = link.cast::<IPropertyStore>() {
                if std::mem::size_of::<PROPVARIANT>() == std::mem::size_of::<RawPropVariant>() {
                    let mut aumid_w = to_wide(app_user_model_id);
                    let raw_pv = RawPropVariant {
                        vt: 31, // VT_LPWSTR
                        reserved1: 0,
                        reserved2: 0,
                        reserved3: 0,
                        ptr: aumid_w.as_mut_ptr(),
                        pad: 0,
                    };
                    let pv_ptr = &raw_pv as *const RawPropVariant as *const PROPVARIANT;
                    let _ = store.SetValue(&PKEY_APP_USER_MODEL_ID, pv_ptr);
                    let _ = store.Commit();
                }
            }

            let persist: IPersistFile = link
                .cast()
                .map_err(|e| format!("IPersistFile error: {e}"))?;
            let lnk_w = to_wide(&lnk_path.to_string_lossy());
            persist
                .Save(PCWSTR(lnk_w.as_ptr()), BOOL(1))
                .map_err(|e| format!("No se pudo guardar acceso directo .lnk: {e}"))?;

            Ok(())
        })();

        if should_uninit {
            CoUninitialize();
        }
        res
    }
}

/// Creates a taskbar-pinnable `.lnk` shortcut pointing to `FloatingAX.exe` with CLI args,
/// distinctive `.ico`, and unique `AppUserModelID`. Saves to Desktop and `%APPDATA%/FloatingAX/Shortcuts/`.
pub fn create_taskbar_shortcut(
    target_kind: &str,
    capsule_id: Option<&str>,
    capsule_name: Option<&str>,
) -> Result<String, String> {
    let exe_path = std::env::current_exe()
        .map_err(|e| format!("No se pudo obtener ruta de FloatingAX.exe: {e}"))?;

    let is_games = target_kind == "games";
    let cid = capsule_id.unwrap_or("main");
    let ico_path = ensure_shortcut_ico(is_games, Some(cid))?;

    let (filename, args, desc, aumid) = if is_games {
        (
            "FloatingAX - Hub de Juegos.lnk".to_string(),
            "--mode=games".to_string(),
            "Abrir FloatingAX Hub de Juegos".to_string(),
            "FloatingAX.Launcher.Games".to_string(),
        )
    } else {
        let label = capsule_name.unwrap_or(cid);
        (
            format!("FloatingAX - {}.lnk", sanitize_filename(label)),
            format!("--mode=capsule --id={}", cid),
            format!("Abrir cápsula FloatingAX ({})", label),
            format!("FloatingAX.Launcher.Capsule.{}", sanitize_filename(cid)),
        )
    };

    let desktop_lnk = desktop_dir().join(&filename);
    let backup_lnk = shortcuts_storage_dir().join(&filename);

    #[cfg(windows)]
    {
        write_lnk_file(&desktop_lnk, &exe_path, &args, &desc, &ico_path, &aumid)?;
        if backup_lnk != desktop_lnk {
            let _ = write_lnk_file(&backup_lnk, &exe_path, &args, &desc, &ico_path, &aumid);
        }
        Ok(desktop_lnk.to_string_lossy().replace('\\', "/"))
    }

    #[cfg(not(windows))]
    {
        let _ = (exe_path, ico_path, args, desc, aumid, backup_lnk);
        Err("Creación de accesos .lnk solo disponible en Windows.".to_string())
    }
}

pub fn open_shortcuts_folder() -> Result<(), String> {
    let dir = desktop_dir();
    launch_target(&dir.to_string_lossy(), None, None)
}
