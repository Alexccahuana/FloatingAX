use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

const GITHUB_REPO: &str = "Alexccahuana/FloatingAX";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub download_url: Option<String>,
    pub release_url: String,
    pub release_notes: Option<String>,
}

#[derive(Deserialize)]
struct GitHubReleaseResp {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GitHubReleaseAsset>,
}

#[derive(Deserialize)]
struct GitHubReleaseAsset {
    name: String,
    browser_download_url: String,
}

fn parse_semver_parts(v: &str) -> (u32, u32, u32) {
    let clean = v.trim().trim_start_matches('v').trim_start_matches('V');
    let mut nums = clean
        .split(['.', '-', '+'])
        .filter_map(|p| p.parse::<u32>().ok());
    (
        nums.next().unwrap_or(0),
        nums.next().unwrap_or(0),
        nums.next().unwrap_or(0),
    )
}

fn compare_semver(a: &str, b: &str) -> Ordering {
    parse_semver_parts(a).cmp(&parse_semver_parts(b))
}

fn updater_client(timeout_secs: u64) -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(format!("FloatingAX/{}", CURRENT_VERSION))
        .build()
        .map_err(|e| format!("Error creando cliente HTTP de actualización: {e}"))
}

/// Checks GitHub Releases (`latest`) to see if a newer FloatingAX version is published.
pub fn check_github_update() -> Result<UpdateCheckResult, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", GITHUB_REPO);
    let client = updater_client(12)?;
    let resp = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("No se pudo conectar con GitHub Releases: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub respondió HTTP {}.", resp.status()));
    }

    let parsed = resp
        .json::<GitHubReleaseResp>()
        .map_err(|e| format!("Respuesta inválida de GitHub Releases: {e}"))?;

    let latest_clean = parsed
        .tag_name
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string();

    let download_url = parsed
        .assets
        .iter()
        .find(|a| {
            let low = a.name.to_lowercase();
            low.ends_with("-setup.exe") || low.ends_with(".exe")
        })
        .map(|a| a.browser_download_url.clone());

    let has_update = compare_semver(&latest_clean, CURRENT_VERSION) == Ordering::Greater;

    Ok(UpdateCheckResult {
        current_version: CURRENT_VERSION.to_string(),
        latest_version: latest_clean,
        has_update,
        download_url,
        release_url: parsed.html_url,
        release_notes: parsed.body,
    })
}

/// Downloads the NSIS installer to `%TEMP%` and spawns a detached script that runs it
/// silently (`/S`) once FloatingAX exits, then relaunches the updated app.
pub fn download_and_launch_installer(download_url: &str) -> Result<(), String> {
    let trimmed = download_url.trim();
    if !trimmed.starts_with("https://") {
        return Err("URL de actualización inválida.".to_string());
    }

    let client = updater_client(180)?;
    let resp = client
        .get(trimmed)
        .send()
        .map_err(|e| format!("Error descargando el instalador: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Descarga fallida (HTTP {}).", resp.status()));
    }
    let bytes = resp
        .bytes()
        .map_err(|e| format!("Error leyendo instalador descargado: {e}"))?;

    if bytes.len() < 100_000 {
        return Err("El instalador descargado parece incompleto.".to_string());
    }

    let temp_dir = std::env::temp_dir();
    let tmp_exe: PathBuf = temp_dir.join("FloatingAX_update_setup.exe.tmp");
    let final_exe: PathBuf = temp_dir.join("FloatingAX_update_setup.exe");

    fs::write(&tmp_exe, &bytes)
        .map_err(|e| format!("No se pudo escribir el instalador temporal: {e}"))?;
    if final_exe.exists() {
        let _ = fs::remove_file(&final_exe);
    }
    fs::rename(&tmp_exe, &final_exe).or_else(|_| {
        fs::copy(&tmp_exe, &final_exe)
            .map(|_| {
                let _ = fs::remove_file(&tmp_exe);
            })
            .map_err(|e| format!("No se pudo preparar el instalador: {e}"))
    })?;

    let script_path = temp_dir.join("floatingax_apply_update.cmd");
    let exe_str = final_exe.to_string_lossy().to_string();
    let current_exe = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "%LOCALAPPDATA%\\FloatingAX\\floatingax.exe".to_string());

    let script_body = format!(
        "@echo off\r\ntimeout /t 2 /nobreak >nul\r\n\"{}\" /S\r\ntimeout /t 1 /nobreak >nul\r\nstart \"\" \"{}\"\r\ndel /f /q \"{}\" >nul 2>&1\r\ndel /f /q \"%~f0\" >nul 2>&1\r\n",
        exe_str, current_exe, exe_str
    );

    fs::write(&script_path, script_body)
        .map_err(|e| format!("No se pudo escribir el script de actualización: {e}"))?;

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        std::process::Command::new("cmd.exe")
            .args(["/C", &script_path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("No se pudo iniciar la actualización: {e}"))?;
    }

    Ok(())
}
