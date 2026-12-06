use std::path::Path;

#[cfg(windows)]
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::HWND,
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    },
};

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Launches executables, `.lnk` shortcuts, `.url` internet shortcuts, `steam://...` URIs,
/// `.pdf` documents, folders, and arbitrary files natively via Win32 `ShellExecuteW`
/// with zero black console windows.
pub fn launch_target(
    target: &str,
    args: Option<&str>,
    working_dir: Option<&str>,
) -> Result<(), String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Err("La ruta del elemento está vacía.".to_string());
    }

    #[cfg(windows)]
    {
        let lower = trimmed.to_lowercase();
        if lower.starts_with("shell:") {
            let explorer_w = to_wide("explorer.exe");
            let shell_arg_w = to_wide(&trimmed.replace('/', "\\"));
            unsafe {
                let inst = ShellExecuteW(
                    HWND::default(),
                    PCWSTR::null(),
                    PCWSTR(explorer_w.as_ptr()),
                    PCWSTR(shell_arg_w.as_ptr()),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                );
                let code = inst.0 as isize;
                if code <= 32 {
                    return Err(format!(
                        "No se pudo activar app de Microsoft Store '{}' (código Win32: {}).",
                        trimmed, code
                    ));
                }
            }
            return Ok(());
        }

        // Convert forward slashes back to native Windows backslashes unless it's a URI scheme (e.g. steam://)
        let is_uri = trimmed.contains("://") || lower.starts_with("ms-");
        let normalized_target = if is_uri {
            trimmed.to_string()
        } else {
            trimmed.replace('/', "\\")
        };

        let file_w = to_wide(&normalized_target);
        let params_w = args
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(to_wide);

        let resolved_workdir: Option<String> = if is_uri {
            None
        } else if let Some(wd) = working_dir.map(str::trim).filter(|s| !s.is_empty()) {
            Some(wd.replace('/', "\\"))
        } else {
            let p = Path::new(&normalized_target);
            if p.is_file() {
                p.parent().map(|parent| parent.to_string_lossy().to_string())
            } else {
                None
            }
        };
        let dir_w = resolved_workdir.as_deref().map(to_wide);

        let params_ptr = params_w
            .as_ref()
            .map(|v| PCWSTR(v.as_ptr()))
            .unwrap_or(PCWSTR::null());
        let dir_ptr = dir_w
            .as_ref()
            .map(|v| PCWSTR(v.as_ptr()))
            .unwrap_or(PCWSTR::null());

        unsafe {
            // Try default verb (NULL) first so MSI shortcuts, protocols, and custom default verbs work
            let mut inst = ShellExecuteW(
                HWND::default(),
                PCWSTR::null(),
                PCWSTR(file_w.as_ptr()),
                params_ptr,
                dir_ptr,
                SW_SHOWNORMAL,
            );

            if (inst.0 as isize) <= 32 {
                let open_verb = to_wide("open");
                inst = ShellExecuteW(
                    HWND::default(),
                    PCWSTR(open_verb.as_ptr()),
                    PCWSTR(file_w.as_ptr()),
                    params_ptr,
                    dir_ptr,
                    SW_SHOWNORMAL,
                );
            }

            let code = inst.0 as isize;
            if code <= 32 {
                return Err(format!(
                    "No se pudo abrir '{}' (código Win32: {}).",
                    normalized_target, code
                ));
            }
        }
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = (args, working_dir);
        Err("Lanzador nativo solo disponible en Windows.".to_string())
    }
}
