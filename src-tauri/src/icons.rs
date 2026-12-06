use crate::config::{icons_cache_dir, normalize_path_string};
use image::{imageops::FilterType, ImageFormat, RgbaImage};
use std::path::{Path, PathBuf};

#[cfg(windows)]
use windows::{
    core::{Interface, PCWSTR},
    Win32::{
        Foundation::{HWND, SIZE},
        Graphics::Gdi::{
            DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
            BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
        },
        Storage::FileSystem::FILE_ATTRIBUTE_NORMAL,
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED, STGM_READ,
        },
        UI::{
            Controls::{IImageList, ILD_TRANSPARENT},
            Shell::{
                IShellItemImageFactory, IShellLinkW, SHCreateItemFromParsingName, SHGetFileInfoW,
                SHGetImageList, ShellLink, SHFILEINFOW, SHGFI_SYSICONINDEX, SHIL_EXTRALARGE,
                SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
            },
            WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO},
        },
    },
};

#[cfg(windows)]
struct ComGuard {
    should_uninit: bool,
}

#[cfg(windows)]
impl ComGuard {
    fn new() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        // S_OK (0) or S_FALSE (1) must be balanced with CoUninitialize; RPC_E_CHANGED_MODE must not.
        Self {
            should_uninit: hr.is_ok(),
        }
    }
}

#[cfg(windows)]
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn cache_key_for_target(target: &str) -> String {
    let lower = format!("v2-128|{}", target.trim().replace('/', "\\").to_lowercase());
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x84222325cbf29ce4;
    for (idx, b) in lower.as_bytes().iter().enumerate() {
        h1 ^= *b as u64;
        h1 = h1.wrapping_mul(0x100000001b3);
        h2 ^= (*b as u64).wrapping_add(idx as u64);
        h2 = h2.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}{:016x}.png", h1, h2)
}

/// If `path` is a `.lnk` pointing directly to an existing `.exe` without a custom icon override,
/// returns that `.exe` path so `IShellItemImageFactory` extracts the clean app icon without a shortcut arrow overlay.
#[cfg(windows)]
unsafe fn resolve_clean_icon_source(win_path: &str) -> String {
    if !win_path.to_lowercase().ends_with(".lnk") {
        return win_path.to_string();
    }

    let Ok(link) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else {
        return win_path.to_string();
    };
    let Ok(persist) = link.cast::<IPersistFile>() else {
        return win_path.to_string();
    };

    let wide = to_wide(win_path);
    if persist.Load(PCWSTR(wide.as_ptr()), STGM_READ).is_err() {
        return win_path.to_string();
    }

    // Check if shortcut specifies an explicit custom icon file (e.g. Chrome apps, Steam .lnk, MSI Office icons)
    let mut icon_buf = [0u16; 520];
    let mut icon_index: i32 = 0;
    if link.GetIconLocation(&mut icon_buf, &mut icon_index).is_ok() {
        let len = icon_buf.iter().position(|&c| c == 0).unwrap_or(0);
        if len > 0 {
            let icon_loc = String::from_utf16_lossy(&icon_buf[..len]);
            if icon_index == 0 && Path::new(&icon_loc).exists() {
                let ext = Path::new(&icon_loc)
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if ext == "ico" || ext == "png" || ext == "exe" {
                    if !icon_loc.to_lowercase().contains("\\installer\\") {
                        return icon_loc;
                    }
                }
            }
            return win_path.to_string();
        }
    }

    let mut target_buf = [0u16; 520];
    if link
        .GetPath(&mut target_buf, std::ptr::null_mut(), 0)
        .is_ok()
    {
        let len = target_buf.iter().position(|&c| c == 0).unwrap_or(0);
        if len > 0 {
            let resolved = String::from_utf16_lossy(&target_buf[..len]);
            let lower = resolved.to_lowercase();
            // Only swap to resolved target if it is an actual .exe (never .bat/.cmd which would yield a generic gear icon!)
            if lower.ends_with(".exe")
                && !lower.ends_with("\\cmd.exe")
                && Path::new(&resolved).exists()
                && !lower.contains("\\windows\\installer\\")
            {
                return resolved;
            }
        }
    }

    win_path.to_string()
}

#[cfg(windows)]
unsafe fn hbitmap_to_rgba(hbmp: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    if hbmp.is_invalid() {
        return None;
    }

    let mut bmp = BITMAP::default();
    let got = GetObjectW(
        HGDIOBJ(hbmp.0),
        std::mem::size_of::<BITMAP>() as i32,
        Some(&mut bmp as *mut _ as *mut _),
    );
    if got == 0 || bmp.bmWidth <= 0 || bmp.bmHeight == 0 {
        return None;
    }

    let width = bmp.bmWidth;
    let height = bmp.bmHeight.abs();

    let mut bmi = BITMAPINFO::default();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = width;
    bmi.bmiHeader.biHeight = -height; // negative = top-down scanlines
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB.0;

    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let hdc = GetDC(HWND::default());
    let scanlines = GetDIBits(
        hdc,
        hbmp,
        0,
        height as u32,
        Some(pixels.as_mut_ptr() as *mut _),
        &mut bmi,
        DIB_RGB_COLORS,
    );
    let _ = ReleaseDC(HWND::default(), hdc);

    if scanlines == 0 {
        return None;
    }

    let mut any_alpha = false;
    let mut looks_premultiplied = true;

    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2); // BGRA -> RGBA
        let (r, g, b, a) = (px[0], px[1], px[2], px[3]);
        if a != 0 {
            any_alpha = true;
        }
        if r > a || g > a || b > a {
            looks_premultiplied = false;
        }
    }

    if !any_alpha {
        for px in pixels.chunks_exact_mut(4) {
            px[3] = 255;
        }
    } else if looks_premultiplied {
        for px in pixels.chunks_exact_mut(4) {
            let a = px[3] as u32;
            if a > 0 && a < 255 {
                px[0] = ((px[0] as u32 * 255) / a).min(255) as u8;
                px[1] = ((px[1] as u32 * 255) / a).min(255) as u8;
                px[2] = ((px[2] as u32 * 255) / a).min(255) as u8;
            }
        }
    }

    Some((width as u32, height as u32, pixels))
}

#[cfg(windows)]
unsafe fn extract_via_shell_image_factory(win_path: &str) -> Option<RgbaImage> {
    let wide = to_wide(win_path);
    let factory: IShellItemImageFactory =
        SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).ok()?;
    let hbmp = factory
        .GetImage(SIZE { cx: 128, cy: 128 }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)
        .ok()?;

    let rgba_opt = hbitmap_to_rgba(hbmp);
    let _ = DeleteObject(HGDIOBJ(hbmp.0));

    let (w, h, data) = rgba_opt?;
    let img = RgbaImage::from_raw(w, h, data)?;
    if w > 128 || h > 128 {
        Some(image::imageops::resize(&img, 128, 128, FilterType::Lanczos3))
    } else {
        Some(img)
    }
}

#[cfg(windows)]
unsafe fn extract_via_system_imagelist(win_path: &str) -> Option<RgbaImage> {
    let wide = to_wide(win_path);
    let mut shfi = SHFILEINFOW::default();
    let res = SHGetFileInfoW(
        PCWSTR(wide.as_ptr()),
        FILE_ATTRIBUTE_NORMAL,
        Some(&mut shfi),
        std::mem::size_of::<SHFILEINFOW>() as u32,
        SHGFI_SYSICONINDEX,
    );
    if res == 0 {
        return None;
    }

    let img_list: IImageList = SHGetImageList(SHIL_EXTRALARGE as i32).ok()?;
    let hicon = img_list.GetIcon(shfi.iIcon, ILD_TRANSPARENT.0).ok()?;

    let mut icon_info = ICONINFO::default();
    let ok = GetIconInfo(hicon, &mut icon_info).is_ok();
    let rgba_opt = if ok && !icon_info.hbmColor.is_invalid() {
        hbitmap_to_rgba(icon_info.hbmColor)
    } else {
        None
    };

    if !icon_info.hbmColor.is_invalid() {
        let _ = DeleteObject(HGDIOBJ(icon_info.hbmColor.0));
    }
    if !icon_info.hbmMask.is_invalid() {
        let _ = DeleteObject(HGDIOBJ(icon_info.hbmMask.0));
    }
    let _ = DestroyIcon(hicon);

    let (w, h, data) = rgba_opt?;
    RgbaImage::from_raw(w, h, data)
}

/// Extracts a 64x64 / 48x48 transparent PNG icon for `target` and caches it in
/// `%APPDATA%/GlassDock/cache/icons/`. Returns the normalized path ready for `convertFileSrc`.
pub fn get_or_extract_icon(target: &str) -> Option<String> {
    let trimmed = target.trim();
    if trimmed.is_empty() || trimmed.contains("://") {
        return None;
    }

    let cache_file: PathBuf = icons_cache_dir().join(cache_key_for_target(trimmed));
    if cache_file.exists() {
        return Some(normalize_path_string(&cache_file));
    }

    #[cfg(windows)]
    {
        let _com = ComGuard::new();
        let win_path = trimmed.replace('/', "\\");
        let is_shell_app = win_path.to_lowercase().starts_with("shell:");

        let img_opt = if is_shell_app {
            unsafe { extract_via_shell_image_factory(&win_path) }
        } else {
            if !Path::new(&win_path).exists() {
                return None;
            }

            let clean_source = unsafe { resolve_clean_icon_source(&win_path) };
            let is_still_lnk = clean_source.to_lowercase().ends_with(".lnk");

            unsafe {
                if is_still_lnk {
                    // For MSI advertised .lnk (like Office Word.lnk), SHGetImageList avoids the shortcut overlay arrow first!
                    extract_via_system_imagelist(&clean_source)
                        .or_else(|| extract_via_shell_image_factory(&clean_source))
                } else {
                    extract_via_shell_image_factory(&clean_source)
                        .or_else(|| extract_via_system_imagelist(&clean_source))
                        .or_else(|| extract_via_system_imagelist(&win_path))
                }
            }
        };

        if let Some(img) = img_opt {
            if img.save_with_format(&cache_file, ImageFormat::Png).is_ok() {
                return Some(normalize_path_string(&cache_file));
            }
        }
    }

    None
}
