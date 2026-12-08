use crate::config::{app_data_root, backgrounds_cache_dir, normalize_path_string, GameMetadata};
use image::{imageops::FilterType, DynamicImage, ImageFormat};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverCandidate {
    pub id: String,
    pub title: String,
    pub source: String, // "LaunchBox" | "Steam" | "SteamGridDB"
    pub thumb_url: String,
    pub full_url: String,
    pub detected_console: Option<String>,
    pub details_slug: Option<String>,
}

pub fn covers_cache_dir() -> PathBuf {
    let dir = app_data_root().join("cache").join("covers");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn fnv(seed: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in seed.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn cover_filename(seed: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    format!("cover_{:016x}.jpg", fnv(seed) ^ nanos)
}

fn deterministic_cover_filename(key: &str) -> String {
    format!("cover_{:016x}.jpg", fnv(&format!("v2|{key}")))
}

fn deterministic_png_filename(key: &str) -> String {
    format!("box3d_{:016x}.png", fnv(&format!("v2png|{key}")))
}

fn png_filename(seed: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    format!("box3d_{:016x}.png", fnv(seed) ^ nanos)
}

fn http_client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/125.0.0.0 Safari/537.36 FloatingAX/0.2")
        .build()
        .map_err(|e| format!("Error creando cliente HTTP: {e}"))
}

// -------------------- TITLE NORMALIZATION & STRICT MATCHING --------------------

const TITLE_STOPWORDS: &[&str] = &[
    "the", "a", "an", "of", "and", "video", "game", "videojuego", "native", "port", "pc",
    "acceso", "directo", "shortcut", "win64", "x64",
];

const EDITION_WORDS: &[&str] = &[
    "deluxe", "remastered", "remaster", "definitive", "hd", "edition", "complete", "collection",
    "remake", "goty", "anniversary", "redux", "enhanced", "directors", "cut", "ultimate",
];

/// Expands well-known shorthand names anywhere in a title (e.g. "SSBU native" -> Super Smash Bros. Ultimate)
/// and strips trademark symbols / "Play " prefixes.
pub fn normalize_search_query(raw: &str) -> String {
    let mut s = raw
        .replace('™', "")
        .replace('®', "")
        .replace('©', "")
        .trim()
        .to_string();

    for prefix in ["Play ", "play ", "Jugar ", "jugar ", "Launch ", "Start "] {
        if let Some(rest) = s.strip_prefix(prefix) {
            if !rest.trim().is_empty() {
                s = rest.trim().to_string();
            }
        }
    }

    if s.trim().eq_ignore_ascii_case("melee") {
        return "Super Smash Bros. Melee".to_string();
    }

    const ACRONYMS: &[(&str, &str)] = &[
        ("ssbu", "Super Smash Bros. Ultimate"),
        ("ssbm", "Super Smash Bros. Melee"),
        ("ctrnf", "Crash Team Racing Nitro-Fueled"),
        ("ctr", "Crash Team Racing Nitro-Fueled"),
        ("botw", "The Legend of Zelda: Breath of the Wild"),
        ("totk", "The Legend of Zelda: Tears of the Kingdom"),
        ("mk8dx", "Mario Kart 8 Deluxe"),
        ("mk8d", "Mario Kart 8 Deluxe"),
        ("mk8", "Mario Kart 8 Deluxe"),
        ("sm64", "Super Mario 64"),
        ("smo", "Super Mario Odyssey"),
    ];
    let lower = s.to_lowercase();
    if lower == "minecraft for windows"
        || lower == "minecraft: java edition"
        || lower == "minecraft java edition"
    {
        return "Minecraft".to_string();
    }
    for tok in lower.split(|c: char| !c.is_alphanumeric()) {
        if let Some((_, full)) = ACRONYMS.iter().find(|(a, _)| *a == tok) {
            return full.to_string();
        }
    }
    s
}

fn title_tokens(s: &str) -> Vec<String> {
    let mut cleaned = String::with_capacity(s.len());
    let mut depth = 0i32;
    for ch in s.chars() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            _ if depth == 0 => cleaned.push(ch),
            _ => {}
        }
    }
    cleaned
        .to_lowercase()
        .replace('\'', "")
        .replace('’', "")
        .replace('&', " and ")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty() && !TITLE_STOPWORDS.contains(t))
        .map(String::from)
        .collect()
}

/// Strict title comparison. Returns a score only when both titles refer to the same game:
/// exact token match, or differing ONLY by edition words ("Deluxe", "Remastered", ...).
pub fn title_match_score(query: &str, candidate: &str) -> Option<u32> {
    let q = title_tokens(query);
    let c = title_tokens(candidate);
    if q.is_empty() || c.is_empty() {
        return None;
    }
    if q == c {
        return Some(100);
    }
    let qs: HashSet<&str> = q.iter().map(String::as_str).collect();
    let cs: HashSet<&str> = c.iter().map(String::as_str).collect();
    if qs == cs {
        return Some(95);
    }
    let extra_c: Vec<&str> = cs.difference(&qs).copied().collect();
    let extra_q: Vec<&str> = qs.difference(&cs).copied().collect();
    let only_editions = |v: &[&str]| v.iter().all(|t| EDITION_WORDS.contains(t));

    if extra_q.is_empty() && extra_c.len() <= 2 && only_editions(&extra_c) {
        return Some(80);
    }
    if extra_c.is_empty() && extra_q.len() <= 2 && cs.len() >= 2 && only_editions(&extra_q) {
        return Some(75);
    }
    None
}

const STRICT_MATCH: u32 = 75;

// -------------------- IMAGE CACHE --------------------

fn is_valid_cached_image(path: &Path) -> bool {
    fs::metadata(path).map(|m| m.len() >= 256).unwrap_or(false)
}

fn finalize_atomic_cache_write(tmp: &Path, dest: &Path) -> Result<String, String> {
    if !is_valid_cached_image(tmp) {
        let _ = fs::remove_file(tmp);
        return Err("La imagen generada quedó vacía o corrupta.".to_string());
    }
    fs::rename(tmp, dest)
        .or_else(|_| {
            fs::copy(tmp, dest).map(|_| {
                let _ = fs::remove_file(tmp);
            })
        })
        .map_err(|e| {
            let _ = fs::remove_file(tmp);
            format!("No se pudo guardar imagen en caché: {e}")
        })?;
    Ok(normalize_path_string(dest))
}

pub fn save_optimized_image_max_width(
    img: DynamicImage,
    dest: &Path,
    max_width: u32,
) -> Result<String, String> {
    if let Some(parent) = dest.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let resized = if img.width() > max_width {
        let target_h = ((img.height() as f64 * max_width as f64) / img.width() as f64)
            .round()
            .max(1.0) as u32;
        img.resize_exact(max_width, target_h, FilterType::Lanczos3)
    } else {
        img
    };

    let tmp = dest.with_extension("jpg.tmp");
    let rgb = resized.to_rgb8();
    {
        let mut out_file =
            fs::File::create(&tmp).map_err(|e| format!("No se pudo crear portada en caché: {e}"))?;
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out_file, 88);
        if let Err(e) = encoder.encode_image(&rgb) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Error codificando portada JPEG: {e}"));
        }
    }

    finalize_atomic_cache_write(&tmp, dest)
}

pub fn save_optimized_cover(img: DynamicImage, dest: &Path) -> Result<String, String> {
    save_optimized_image_max_width(img, dest, 400)
}

pub fn save_optimized_png_max_width(
    img: DynamicImage,
    dest: &Path,
    max_width: u32,
) -> Result<String, String> {
    if let Some(parent) = dest.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let resized = if img.width() > max_width {
        let target_h = ((img.height() as f64 * max_width as f64) / img.width() as f64)
            .round()
            .max(1.0) as u32;
        img.resize_exact(max_width, target_h, FilterType::Lanczos3)
    } else {
        img
    };

    let tmp = dest.with_extension("png.tmp");
    let rgba = DynamicImage::ImageRgba8(resized.to_rgba8());
    {
        let mut out_file =
            fs::File::create(&tmp).map_err(|e| format!("No se pudo crear PNG en caché: {e}"))?;
        if let Err(e) = rgba.write_to(&mut out_file, ImageFormat::Png) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Error codificando caja 3D PNG: {e}"));
        }
    }

    finalize_atomic_cache_write(&tmp, dest)
}

pub fn cache_png_from_url_max_width(
    url: &str,
    deterministic_key: Option<&str>,
    max_width: u32,
) -> Result<String, String> {
    let trimmed = url.trim().trim_matches('"');
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        let local = PathBuf::from(trimmed.replace('/', "\\"));
        if local.exists() {
            return cache_png_from_file_max_width(&local, max_width);
        }
        return Err("URL PNG inválida".to_string());
    }
    let fname = match deterministic_key {
        Some(k) => deterministic_png_filename(k),
        None => png_filename(trimmed),
    };
    let dest = covers_cache_dir().join(fname);
    if deterministic_key.is_some() && is_valid_cached_image(&dest) {
        return Ok(normalize_path_string(&dest));
    }
    if dest.exists() {
        let _ = fs::remove_file(&dest);
    }

    let client = http_client()?;
    let resp = client
        .get(trimmed)
        .send()
        .map_err(|e| format!("Error descargando Box 3D: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("El servidor respondió HTTP {}.", resp.status()));
    }
    let bytes = resp
        .bytes()
        .map_err(|e| format!("Error leyendo bytes Box 3D: {e}"))?;
    let img = image::load_from_memory(&bytes)
        .map_err(|e| format!("No se pudo decodificar Box 3D PNG: {e}"))?;
    save_optimized_png_max_width(img, &dest, max_width)
}

pub fn cache_png_from_file_max_width(src_path: &Path, max_width: u32) -> Result<String, String> {
    let dest = covers_cache_dir().join(png_filename(&src_path.to_string_lossy()));
    let bytes = fs::read(src_path).map_err(|e| format!("No se pudo leer imagen local: {e}"))?;
    let img = image::load_from_memory(&bytes)
        .map_err(|e| format!("Formato de imagen no soportado: {e}"))?;
    save_optimized_png_max_width(img, &dest, max_width)
}

pub fn cache_png_from_bytes_max_width(
    bytes: &[u8],
    seed: &str,
    max_width: u32,
) -> Result<String, String> {
    let img = image::load_from_memory(bytes)
        .or_else(|_| image::load_from_memory_with_format(bytes, ImageFormat::Png))
        .map_err(|e| format!("No se pudo decodificar la imagen pegada: {e}"))?;
    let dest = covers_cache_dir().join(png_filename(seed));
    save_optimized_png_max_width(img, &dest, max_width)
}

/// Resizes and caches a custom Games Hub background photo in `%APPDATA%/FloatingAX/cache/backgrounds/`.
pub fn cache_background_from_file(src_path: &Path) -> Result<String, String> {
    let bytes = fs::read(src_path).map_err(|e| format!("No se pudo leer fondo local: {e}"))?;
    let img = image::load_from_memory(&bytes)
        .map_err(|e| format!("Formato de imagen no soportado: {e}"))?;

    let bg_dir = backgrounds_cache_dir();
    if let Ok(entries) = fs::read_dir(&bg_dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with("hub_bg_"))
                .unwrap_or(false)
            {
                let _ = fs::remove_file(p);
            }
        }
    }

    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let dest = bg_dir.join(format!("hub_bg_{}.jpg", millis));

    let resized = if img.width() > 1400 {
        let target_h = ((img.height() as f64 * 1400.0) / img.width() as f64)
            .round()
            .max(1.0) as u32;
        img.resize_exact(1400, target_h, FilterType::Lanczos3)
    } else {
        img
    };

    let rgb = resized.to_rgb8();
    let mut out_file =
        fs::File::create(&dest).map_err(|e| format!("No se pudo guardar fondo en caché: {e}"))?;
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out_file, 90);
    encoder
        .encode_image(&rgb)
        .map_err(|e| format!("Error codificando fondo JPEG: {e}"))?;

    Ok(normalize_path_string(&dest))
}

pub fn cache_cover_from_file(
    src_path: &Path,
    deterministic_key: Option<&str>,
) -> Result<String, String> {
    let fname = match deterministic_key {
        Some(k) => deterministic_cover_filename(k),
        None => cover_filename(&src_path.to_string_lossy()),
    };
    let dest = covers_cache_dir().join(fname);
    if deterministic_key.is_some() && is_valid_cached_image(&dest) {
        return Ok(normalize_path_string(&dest));
    }
    if dest.exists() {
        let _ = fs::remove_file(&dest);
    }

    let bytes = fs::read(src_path).map_err(|e| format!("No se pudo leer imagen local: {e}"))?;
    let img = image::load_from_memory(&bytes)
        .map_err(|e| format!("Formato de imagen no soportado: {e}"))?;
    save_optimized_cover(img, &dest)
}

pub fn cache_cover_from_bytes(bytes: &[u8], seed: &str) -> Result<String, String> {
    let img = image::load_from_memory(bytes)
        .or_else(|_| image::load_from_memory_with_format(bytes, ImageFormat::Png))
        .map_err(|e| format!("No se pudo decodificar la imagen pegada: {e}"))?;
    let dest = covers_cache_dir().join(cover_filename(seed));
    save_optimized_cover(img, &dest)
}

pub fn cache_image_from_url_max_width(
    url: &str,
    deterministic_key: Option<&str>,
    max_width: u32,
) -> Result<String, String> {
    let trimmed = url.trim().trim_matches('"');
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        let local = PathBuf::from(trimmed.replace('/', "\\"));
        if local.exists() {
            return cache_cover_from_file(&local, deterministic_key);
        }
        return Err("El link no es válido (debe empezar con http:// o https://).".to_string());
    }

    let fname = match deterministic_key {
        Some(k) => deterministic_cover_filename(k),
        None => cover_filename(trimmed),
    };
    let dest = covers_cache_dir().join(fname);
    if deterministic_key.is_some() && is_valid_cached_image(&dest) {
        return Ok(normalize_path_string(&dest));
    }
    if dest.exists() {
        let _ = fs::remove_file(&dest);
    }

    let client = http_client()?;
    let resp = client
        .get(trimmed)
        .send()
        .map_err(|e| format!("Error descargando portada: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("El servidor respondió HTTP {}.", resp.status()));
    }
    let bytes = resp
        .bytes()
        .map_err(|e| format!("Error leyendo bytes de portada: {e}"))?;
    let img = image::load_from_memory(&bytes).map_err(|_| {
        "Ese link no es una imagen directa. Haz clic derecho sobre la imagen → 'Copiar dirección de imagen'.".to_string()
    })?;
    save_optimized_image_max_width(img, &dest, max_width)
}

pub fn cache_cover_from_url(
    url: &str,
    deterministic_key: Option<&str>,
) -> Result<String, String> {
    cache_image_from_url_max_width(url, deterministic_key, 400)
}

// -------------------- LAUNCHBOX GAMESDB (https://gamesdb.launchbox-app.com/) --------------------

#[derive(Debug, Clone)]
pub struct LaunchBoxHit {
    pub details_slug: String,
    pub title: String,
    pub platform: String,
    pub detected_console: Option<String>,
    pub thumb_url: String,
    pub score: i32,
}

#[derive(Debug, Clone, Default)]
pub struct LaunchBoxArtwork {
    pub front_url: Option<String>,
    pub back_url: Option<String>,
    pub spine_url: Option<String>,
    pub box3d_url: Option<String>,
    pub banner_url: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct LaunchBoxDetailsBundle {
    pub artwork: LaunchBoxArtwork,
    pub metadata: Option<GameMetadata>,
}

fn unescape_html(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .trim()
        .to_string()
}

fn extract_tag_inner(slice: &str, open_prefix: &str, close_tag: &str) -> Option<String> {
    let start = slice.find(open_prefix)?;
    let after_open = &slice[start + open_prefix.len()..];
    let gt = after_open.find('>')?;
    let body = &after_open[gt + 1..];
    let end = body.find(close_tag)?;
    Some(unescape_html(&body[..end]))
}

pub fn map_launchbox_platform_to_badge(platform: &str) -> Option<String> {
    let p = platform.to_lowercase();
    // PlayStation (home + handheld)
    if p.contains("playstation 5") {
        Some("PS5".to_string())
    } else if p.contains("playstation 4") {
        Some("PS4".to_string())
    } else if p.contains("playstation 3") {
        Some("PS3".to_string())
    } else if p.contains("playstation 2") {
        Some("PS2".to_string())
    } else if p.contains("playstation vita") || p == "ps vita" {
        Some("PS VITA".to_string())
    } else if p.contains("playstation portable") || p == "psp" {
        Some("PSP".to_string())
    } else if p.contains("playstation") {
        Some("PS1".to_string())
    // Nintendo (home + handheld)
    } else if p.contains("switch 2") {
        Some("SWITCH 2".to_string())
    } else if p.contains("nintendo switch") {
        Some("SWITCH 1".to_string())
    } else if p.contains("wii u") {
        Some("WII U".to_string())
    } else if p.contains("nintendo wii") || p == "wii" {
        Some("WII".to_string())
    } else if p.contains("gamecube") {
        Some("GCN".to_string())
    } else if p.contains("nintendo 3ds") || p == "3ds" {
        Some("3DS".to_string())
    } else if p.contains("nintendo ds") || p == "nds" {
        Some("NDS".to_string())
    } else if p.contains("game boy advance") {
        Some("GBA".to_string())
    } else if p.contains("game boy color") {
        Some("GBC".to_string())
    } else if p.contains("game boy") {
        Some("GB".to_string())
    } else if p.contains("nintendo 64") {
        Some("N64".to_string())
    } else if p.contains("super nintendo") || p == "snes" {
        Some("SNES".to_string())
    } else if p.contains("nintendo entertainment system") || p == "nes" {
        Some("NES".to_string())
    // Xbox
    } else if p.contains("xbox series") {
        Some("XBOX SERIES".to_string())
    } else if p.contains("xbox one") {
        Some("XBOX ONE".to_string())
    } else if p.contains("xbox 360") {
        Some("XBOX 360".to_string())
    } else if p.contains("xbox") {
        Some("XBOX".to_string())
    // PC / Windows
    } else if p.contains("windows") || p.contains("ms-dos") || p == "pc" {
        Some("PC".to_string())
    } else {
        None
    }
}

fn platform_match_bonus(
    platform: &str,
    detected_console: Option<&str>,
    preferred_badge: Option<&str>,
) -> i32 {
    let pref = preferred_badge.unwrap_or("").trim().to_uppercase();
    let plat_low = platform.to_lowercase();
    let is_windows = plat_low.contains("windows") || plat_low.contains("ms-dos");

    if [
        "PC",
        "STEAM",
        "EPIC",
        "RIOT",
        "MS STORE",
        "EA",
        "ROCKSTAR",
        "GOG",
        "UBISOFT",
    ]
    .contains(&pref.as_str())
    {
        return if is_windows { 24 } else { 0 };
    }

    if !pref.is_empty() && pref != "PORT" {
        if detected_console == Some(pref.as_str()) {
            return 24;
        }
        return 0;
    }

    // For unbadged titles, prefer Windows/PC over misclassifying PC downloads onto consoles
    if is_windows {
        14
    } else if detected_console.is_some() {
        6
    } else {
        0
    }
}

fn sanitize_launchbox_query(clean: &str) -> String {
    clean
        .replace('+', " ")
        .replace(':', " ")
        .replace(['\'', '’', '™', '®'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_launchbox_search_html(
    html: &str,
    score_against: &str,
    preferred_badge: Option<&str>,
) -> Vec<LaunchBoxHit> {
    let mut hits = Vec::new();
    let mut seen_slugs = HashSet::new();

    for chunk in html.split("href=\"/games/details/").skip(1) {
        let Some(slug_end) = chunk.find('"') else {
            continue;
        };
        let details_slug = chunk[..slug_end].trim().to_string();
        if details_slug.is_empty() || !seen_slugs.insert(details_slug.clone()) {
            continue;
        }

        let card_end = chunk.find("</a>").unwrap_or_else(|| chunk.len().min(3500));
        let card = &chunk[..card_end];

        let Some(title) = extract_tag_inner(card, "<h3", "</h3>") else {
            continue;
        };
        let after_h3 = card.find("</h3>").map(|i| &card[i + 5..]).unwrap_or(card);
        let platform = extract_tag_inner(after_h3, "<p", "</p>").unwrap_or_default();
        let detected_console = map_launchbox_platform_to_badge(&platform);

        let img_search_area = card
            .find("class=\"imgOver\"")
            .map(|i| &card[i..])
            .unwrap_or(card);
        let mut img_urls = Vec::new();
        for img_part in img_search_area
            .split("src=\"https://images.launchbox-app.com/")
            .skip(1)
        {
            if let Some(q) = img_part.find('"') {
                img_urls.push(format!("https://images.launchbox-app.com/{}", &img_part[..q]));
            }
        }
        if img_urls.is_empty() {
            for img_part in card.split("src=\"https://images.launchbox-app.com/").skip(1) {
                if let Some(q) = img_part.find('"') {
                    img_urls.push(format!("https://images.launchbox-app.com/{}", &img_part[..q]));
                }
            }
        }
        let Some(thumb_url) = img_urls.into_iter().next() else {
            continue;
        };

        let base_score = title_match_score(score_against, &title).unwrap_or(0) as i32;
        let bonus = platform_match_bonus(&platform, detected_console.as_deref(), preferred_badge);

        hits.push(LaunchBoxHit {
            details_slug,
            title,
            platform,
            detected_console,
            thumb_url,
            score: base_score + bonus,
        });

        if hits.len() >= 24 {
            break;
        }
    }

    hits.sort_by(|a, b| b.score.cmp(&a.score));
    hits
}

pub fn search_launchbox_hits(query: &str, preferred_badge: Option<&str>) -> Vec<LaunchBoxHit> {
    let clean = normalize_search_query(query);
    if title_tokens(&clean).is_empty() {
        return Vec::new();
    }
    let Ok(client) = http_client() else {
        return Vec::new();
    };

    let mut search_terms = Vec::new();
    let sanitized = sanitize_launchbox_query(&clean);
    if !sanitized.is_empty() {
        search_terms.push(sanitized.clone());
    }
    if let Some(prefix) = clean.split(['+', ':']).next() {
        let p = sanitize_launchbox_query(prefix.trim());
        if p.split_whitespace().count() >= 2 && !search_terms.contains(&p) {
            search_terms.push(p);
        }
    }

    for term in search_terms {
        let url = format!(
            "https://gamesdb.launchbox-app.com/games/results/{}",
            urlencoding::encode(&term)
        );
        let Ok(resp) = client.get(&url).send() else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(html) = resp.text() else {
            continue;
        };
        let hits = parse_launchbox_search_html(&html, &clean, preferred_badge);
        if !hits.is_empty() {
            return hits;
        }
    }

    Vec::new()
}

fn region_rank(title: &str) -> i32 {
    let t = title.to_lowercase();
    if t.contains("spain") {
        105
    } else if t.contains("north america") || t.contains("united states") || t.contains("world") {
        100
    } else if t.contains("europe") || t.contains("canada") {
        90
    } else if !t.contains('(') && !t.is_empty() {
        75
    } else if t.is_empty() {
        70
    } else {
        45
    }
}

enum LaunchBoxImgSlot {
    Front,
    Back,
    Spine,
    Box3d,
    Banner,
}

fn classify_launchbox_image(image_type: &str, region: &str) -> Option<(LaunchBoxImgSlot, i32)> {
    let low = image_type.to_lowercase();
    let r_rank = region_rank(region);
    let na_front_bonus = if region.to_lowercase().contains("north america")
        || region.to_lowercase().contains("united states")
    {
        12
    } else {
        0
    };

    if low.contains("box - 3d") && !low.contains("back") {
        let base = if low.contains("reconstructed") {
            160
        } else {
            200
        };
        return Some((LaunchBoxImgSlot::Box3d, base + r_rank + na_front_bonus));
    }
    if low.contains("box - front") && !low.contains("3d") {
        let base = if low.contains("fanart") {
            95
        } else if low.contains("reconstructed") {
            145
        } else {
            200
        };
        return Some((LaunchBoxImgSlot::Front, base + r_rank + na_front_bonus));
    }
    if low.contains("box - back") && !low.contains("3d") {
        let base = if low.contains("fanart") {
            110
        } else if low.contains("reconstructed") {
            145
        } else {
            200
        };
        return Some((LaunchBoxImgSlot::Back, base + r_rank));
    }
    if low.contains("box - spine") {
        return Some((LaunchBoxImgSlot::Spine, 200 + r_rank));
    }
    if low == "banner" {
        return Some((LaunchBoxImgSlot::Banner, 200 + r_rank));
    }
    if low.contains("steam banner") {
        return Some((LaunchBoxImgSlot::Banner, 175 + r_rank));
    }
    if low.contains("banner") && !low.contains("box") {
        return Some((LaunchBoxImgSlot::Banner, 120 + r_rank));
    }
    None
}

fn consider_artwork_candidate(
    best_front: &mut Option<(i32, String)>,
    best_back: &mut Option<(i32, String)>,
    best_spine: &mut Option<(i32, String)>,
    best_box3d: &mut Option<(i32, String)>,
    best_banner: &mut Option<(i32, String)>,
    image_type: &str,
    region: &str,
    img_url: String,
) {
    let Some((slot, rank)) = classify_launchbox_image(image_type, region) else {
        return;
    };
    let target = match slot {
        LaunchBoxImgSlot::Front => best_front,
        LaunchBoxImgSlot::Back => best_back,
        LaunchBoxImgSlot::Spine => best_spine,
        LaunchBoxImgSlot::Box3d => best_box3d,
        LaunchBoxImgSlot::Banner => best_banner,
    };
    if target.as_ref().map(|(r, _)| rank > *r).unwrap_or(true) {
        *target = Some((rank, img_url));
    }
}

fn extract_launchbox_nuxt_data(html: &str) -> Option<(Vec<serde_json::Value>, usize)> {
    let nuxt_pos = html.find("id=\"__NUXT_DATA__\"")?;
    let after_attr = &html[nuxt_pos..];
    let gt = after_attr.find('>')?;
    let body = &after_attr[gt + 1..];
    let end = body.find("</script>")?;
    let json_str = &body[..end];
    let arr = serde_json::from_str::<Vec<serde_json::Value>>(json_str).ok()?;
    let entity_idx = arr.iter().position(|v| {
        let Some(o) = v.as_object() else {
            return false;
        };
        o.contains_key("overview") && o.contains_key("gameGenres") && o.contains_key("platform")
    })?;
    Some((arr, entity_idx))
}

fn collect_nuxt_game_images(
    arr: &[serde_json::Value],
    entity: &serde_json::Map<String, serde_json::Value>,
) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let Some(images_arr) = entity
        .get("gameImages")
        .map(|v| nuxt_resolve(arr, v))
        .and_then(|v| v.as_array())
    else {
        return out;
    };
    for item in images_arr {
        let obj = nuxt_resolve(arr, item);
        let Some(file_name) = nuxt_str(arr, obj.get("fullGameImageFileName")) else {
            continue;
        };
        let img_type = nuxt_str(arr, obj.get("imageTypeName")).unwrap_or_default();
        let region = nuxt_str(arr, obj.get("regionName")).unwrap_or_default();
        let img_url = format!(
            "https://images.launchbox-app.com/{}",
            file_name.trim_start_matches('/')
        );
        out.push((img_type, region, img_url));
    }
    out
}

pub fn fetch_launchbox_game_artwork(details_slug: &str) -> LaunchBoxArtwork {
    let mut art = LaunchBoxArtwork::default();
    let trimmed = details_slug.trim().trim_start_matches('/');
    if trimmed.is_empty() {
        return art;
    }
    let Ok(client) = http_client() else {
        return art;
    };

    let url = format!("https://gamesdb.launchbox-app.com/games/images/{trimmed}");
    let Ok(resp) = client.get(&url).send() else {
        return art;
    };
    if !resp.status().is_success() {
        return art;
    }
    let Ok(html) = resp.text() else {
        return art;
    };

    let mut best_front: Option<(i32, String)> = None;
    let mut best_back: Option<(i32, String)> = None;
    let mut best_spine: Option<(i32, String)> = None;
    let mut best_box3d: Option<(i32, String)> = None;
    let mut best_banner: Option<(i32, String)> = None;

    for chunk in html.split("href=\"https://images.launchbox-app.com/").skip(1) {
        let Some(url_end) = chunk.find('"') else {
            continue;
        };
        let img_url = format!("https://images.launchbox-app.com/{}", &chunk[..url_end]);
        let tag_end = chunk.find('>').unwrap_or_else(|| chunk.len().min(600));
        let tag_body = &chunk[..tag_end];

        let Some(dt_idx) = tag_body.find("data-title=\"") else {
            continue;
        };
        let after_dt = &tag_body[dt_idx + "data-title=\"".len()..];
        let Some(dt_end) = after_dt.find('"') else {
            continue;
        };
        let data_title = unescape_html(&after_dt[..dt_end]);
        consider_artwork_candidate(
            &mut best_front,
            &mut best_back,
            &mut best_spine,
            &mut best_box3d,
            &mut best_banner,
            &data_title,
            &data_title,
            img_url,
        );
    }

    art.front_url = best_front.map(|(_, u)| u);
    art.back_url = best_back.map(|(_, u)| u);
    art.spine_url = best_spine.map(|(_, u)| u);
    art.box3d_url = best_box3d.map(|(_, u)| u);
    art.banner_url = best_banner.map(|(_, u)| u);
    art
}

/// Single-request parser for LaunchBox `/games/details/{slug}`: extracts BOTH metadata and
/// `entity.gameImages` (`Box - 3D`, `Box - Back`, `Box - Front`, `Box - Spine`, `Banner`), with
/// HTML fallback on `/games/images/{slug}` only when `gameImages` is absent.
pub fn fetch_launchbox_details_bundle(details_slug: &str) -> LaunchBoxDetailsBundle {
    let mut bundle = LaunchBoxDetailsBundle::default();
    let trimmed = details_slug.trim().trim_start_matches('/');
    if trimmed.is_empty() {
        return bundle;
    }
    let Ok(client) = http_client() else {
        return bundle;
    };
    let url = format!("https://gamesdb.launchbox-app.com/games/details/{trimmed}");
    let Ok(resp) = client.get(&url).send() else {
        return bundle;
    };
    if !resp.status().is_success() {
        return bundle;
    }
    let Ok(html) = resp.text() else {
        return bundle;
    };

    let mut meta = GameMetadata::default();
    let mut best_front: Option<(i32, String)> = None;
    let mut best_back: Option<(i32, String)> = None;
    let mut best_spine: Option<(i32, String)> = None;
    let mut best_box3d: Option<(i32, String)> = None;
    let mut best_banner: Option<(i32, String)> = None;

    if let Some((arr, entity_idx)) = extract_launchbox_nuxt_data(&html) {
        if let Some(entity) = arr.get(entity_idx).and_then(|v| v.as_object()) {
            meta.overview = nuxt_str(&arr, entity.get("overview"));
            meta.genres = nuxt_name_list(&arr, entity.get("gameGenres"));
            meta.developers = nuxt_name_list(&arr, entity.get("gameDevelopers"));
            meta.publishers = nuxt_name_list(&arr, entity.get("gamePublishers"));

            if let Some(plat_obj) = entity.get("platform").map(|v| nuxt_resolve(&arr, v)) {
                meta.platform = nuxt_str(&arr, plat_obj.get("name"));
            }
            if let Some(esrb_obj) = entity.get("esrbName").map(|v| nuxt_resolve(&arr, v)) {
                meta.esrb = nuxt_str(&arr, esrb_obj.get("name"));
            }
            if let Some(r) = entity
                .get("communityRating")
                .map(|v| nuxt_resolve(&arr, v))
                .and_then(|v| v.as_f64())
            {
                if r > 0.0 {
                    meta.rating = Some((r * 10.0).round() as f32 / 10.0);
                }
            }
            if let Some(mp) = entity
                .get("maxPlayers")
                .map(|v| nuxt_resolve(&arr, v))
                .and_then(|v| v.as_u64())
            {
                if mp > 0 {
                    meta.max_players = Some(mp as u32);
                }
            }
            if let Some(rd) = nuxt_str(&arr, entity.get("releaseDate")) {
                let clean_date = rd.split('T').next().unwrap_or(&rd).trim().to_string();
                if !clean_date.is_empty() {
                    meta.release_date = Some(clean_date);
                }
            }

            for (img_type, region, img_url) in collect_nuxt_game_images(&arr, entity) {
                consider_artwork_candidate(
                    &mut best_front,
                    &mut best_back,
                    &mut best_spine,
                    &mut best_box3d,
                    &mut best_banner,
                    &img_type,
                    &region,
                    img_url,
                );
            }
        }
    }

    if let Some(rd_idx) = html.find("Release Date") {
        let slice = &html[rd_idx..html.len().min(rd_idx + 400)];
        if let Some(dt_start) = slice.find("<time") {
            let after_t = &slice[dt_start..];
            if let Some(gt) = after_t.find('>') {
                let inner = &after_t[gt + 1..];
                if let Some(end) = inner.find("</time>") {
                    let pretty = unescape_html(&inner[..end]);
                    if !pretty.is_empty() {
                        meta.release_date = Some(pretty);
                    }
                }
            }
        }
    }

    bundle.artwork = LaunchBoxArtwork {
        front_url: best_front.map(|(_, u)| u),
        back_url: best_back.map(|(_, u)| u),
        spine_url: best_spine.map(|(_, u)| u),
        box3d_url: best_box3d.map(|(_, u)| u),
        banner_url: best_banner.map(|(_, u)| u),
    };

    if bundle.artwork.front_url.is_none()
        && bundle.artwork.back_url.is_none()
        && bundle.artwork.box3d_url.is_none()
        && bundle.artwork.banner_url.is_none()
    {
        bundle.artwork = fetch_launchbox_game_artwork(trimmed);
    }

    if meta.overview.is_some()
        || meta.release_date.is_some()
        || !meta.genres.is_empty()
        || !meta.developers.is_empty()
        || meta.rating.is_some()
    {
        let _ = translate_metadata_to_spanish(&mut meta);
        bundle.metadata = Some(meta);
    }

    bundle
}

pub struct CachedLaunchBoxBundle {
    pub front: Option<String>,
    pub back: Option<String>,
    pub spine: Option<String>,
    pub box3d: Option<String>,
    pub banner: Option<String>,
    pub metadata: Option<GameMetadata>,
}

/// Fetches and caches Front, Back, Spine, Box-3D PNG, Banner, and Spanish metadata for `details_slug` in one details GET.
pub fn fetch_and_cache_launchbox_bundle(details_slug: &str) -> CachedLaunchBoxBundle {
    let bundle = fetch_launchbox_details_bundle(details_slug);
    let art = bundle.artwork;
    let front = art
        .front_url
        .as_deref()
        .and_then(|u| cache_cover_from_url(u, Some(&format!("lb_front_{details_slug}"))).ok());
    let back = art
        .back_url
        .as_deref()
        .and_then(|u| cache_cover_from_url(u, Some(&format!("lb_back_{details_slug}"))).ok());
    let spine = art.spine_url.as_deref().and_then(|u| {
        cache_image_from_url_max_width(u, Some(&format!("lb_spine_{details_slug}")), 140).ok()
    });
    let box3d = art.box3d_url.as_deref().and_then(|u| {
        cache_png_from_url_max_width(u, Some(&format!("lb_box3d_{details_slug}")), 420).ok()
    });
    let banner = art.banner_url.as_deref().and_then(|u| {
        cache_image_from_url_max_width(u, Some(&format!("lb_banner_{details_slug}")), 760).ok()
    });
    CachedLaunchBoxBundle {
        front,
        back,
        spine,
        box3d,
        banner,
        metadata: bundle.metadata,
    }
}

/// Fetches all Box-3D PNG variants from top matching LaunchBox GamesDB detail pages.
pub fn search_launchbox_box3d_covers(
    query: &str,
    preferred_slug: Option<&str>,
) -> Vec<CoverCandidate> {
    let Ok(client) = http_client() else {
        return Vec::new();
    };

    let mut targets: Vec<(String, String, Option<String>)> = Vec::new();
    let mut seen_slugs = HashSet::new();

    if let Some(slug) = preferred_slug.map(str::trim).filter(|s| !s.is_empty()) {
        if seen_slugs.insert(slug.to_string()) {
            targets.push((slug.to_string(), query.trim().to_string(), None));
        }
    }

    for hit in search_launchbox_hits(query, None) {
        if targets.len() >= 3 {
            break;
        }
        if seen_slugs.insert(hit.details_slug.clone()) {
            let label = if hit.platform.trim().is_empty() {
                hit.title
            } else {
                format!("{} ({})", hit.title, hit.platform)
            };
            targets.push((hit.details_slug, label, hit.detected_console));
        }
    }

    let mut collected: Vec<(i32, CoverCandidate)> = Vec::new();
    let mut seen_urls = HashSet::new();

    for (slug, fallback_label, detected_console) in targets {
        let url = format!("https://gamesdb.launchbox-app.com/games/details/{slug}");
        let Ok(resp) = client.get(&url).send() else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(html) = resp.text() else {
            continue;
        };
        let Some((arr, entity_idx)) = extract_launchbox_nuxt_data(&html) else {
            continue;
        };
        let Some(entity) = arr.get(entity_idx).and_then(|v| v.as_object()) else {
            continue;
        };
        let entity_plat = entity
            .get("platform")
            .map(|v| nuxt_resolve(&arr, v))
            .and_then(|o| nuxt_str(&arr, o.get("name")));
        let effective_console = detected_console.or_else(|| {
            entity_plat
                .as_deref()
                .and_then(map_launchbox_platform_to_badge)
        });

        for (idx, (img_type, region, img_url)) in
            collect_nuxt_game_images(&arr, entity).into_iter().enumerate()
        {
            let low = img_type.to_lowercase();
            if !low.contains("box - 3d") || low.contains("back") {
                continue;
            }
            if !seen_urls.insert(img_url.clone()) {
                continue;
            }
            let title = if region.is_empty() {
                fallback_label.clone()
            } else {
                format!("{} · {}", fallback_label, region)
            };
            let rank = region_rank(&region);
            collected.push((
                rank,
                CoverCandidate {
                    id: format!("lb3d_{slug}_{idx}"),
                    title,
                    source: "LaunchBox 3D".to_string(),
                    thumb_url: img_url.clone(),
                    full_url: img_url,
                    detected_console: effective_console.clone(),
                    details_slug: Some(slug.clone()),
                },
            ));
        }
    }

    collected.sort_by(|a, b| b.0.cmp(&a.0));
    collected.into_iter().map(|(_, c)| c).collect()
}

/// Manual cover picker results from LaunchBox GamesDB (best matches first).
pub fn search_launchbox_covers(query: &str) -> Vec<CoverCandidate> {
    search_launchbox_hits(query, None)
        .into_iter()
        .take(16)
        .map(|hit| {
            let label = if hit.platform.trim().is_empty() {
                hit.title.clone()
            } else {
                format!("{} ({})", hit.title, hit.platform)
            };
            CoverCandidate {
                id: format!("lb_{}", hit.details_slug),
                title: label,
                source: "LaunchBox".to_string(),
                thumb_url: hit.thumb_url.clone(),
                full_url: hit.thumb_url,
                detected_console: hit.detected_console,
                details_slug: Some(hit.details_slug),
            }
        })
        .collect()
}

fn nuxt_resolve<'a>(arr: &'a [serde_json::Value], v: &'a serde_json::Value) -> &'a serde_json::Value {
    if let Some(idx) = v.as_u64() {
        arr.get(idx as usize).unwrap_or(v)
    } else {
        v
    }
}

fn nuxt_str(arr: &[serde_json::Value], v: Option<&serde_json::Value>) -> Option<String> {
    let raw = v?;
    let resolved = nuxt_resolve(arr, raw);
    resolved
        .as_str()
        .map(|s| s.replace("\r\n", "\n").trim().to_string())
        .filter(|s| !s.is_empty())
}

fn nuxt_name_list(arr: &[serde_json::Value], v: Option<&serde_json::Value>) -> Vec<String> {
    let Some(raw) = v else {
        return Vec::new();
    };
    let Some(items) = nuxt_resolve(arr, raw).as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        let obj = nuxt_resolve(arr, item);
        if let Some(name) = nuxt_str(arr, obj.get("name")) {
            if !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

// -------------------- SPANISH TRANSLATION FOR GAME METADATA --------------------

pub fn translate_genre_es(genre: &str) -> String {
    let trimmed = genre.trim();
    match trimmed.to_lowercase().as_str() {
        "racing" => "Carreras".to_string(),
        "action" => "Acción".to_string(),
        "adventure" => "Aventura".to_string(),
        "action-adventure" => "Acción y aventura".to_string(),
        "role-playing" | "rpg" => "Rol (RPG)".to_string(),
        "platform" | "platformer" => "Plataformas".to_string(),
        "fighting" => "Lucha".to_string(),
        "shooter" => "Disparos".to_string(),
        "first-person shooter" => "Disparos en 1ª persona".to_string(),
        "third-person shooter" => "Disparos en 3ª persona".to_string(),
        "sports" => "Deportes".to_string(),
        "strategy" => "Estrategia".to_string(),
        "simulation" => "Simulación".to_string(),
        "puzzle" => "Puzle".to_string(),
        "horror" => "Terror".to_string(),
        "survival" => "Supervivencia".to_string(),
        "survival horror" => "Survival Horror".to_string(),
        "sandbox" | "open world" => "Mundo abierto".to_string(),
        "stealth" => "Sigilo".to_string(),
        "music" => "Música".to_string(),
        "rhythm" => "Ritmo".to_string(),
        "party" => "Fiesta".to_string(),
        "beat 'em up" | "brawler" => "Beat 'em Up".to_string(),
        "flight simulator" => "Simulador de vuelo".to_string(),
        "life simulation" => "Simulación de vida".to_string(),
        "construction and management simulation" => "Gestión y construcción".to_string(),
        "vehicle simulation" => "Simulación de vehículos".to_string(),
        "visual novel" => "Novela visual".to_string(),
        "board game" => "Juego de mesa".to_string(),
        "card game" => "Juego de cartas".to_string(),
        "family" => "Familiar".to_string(),
        "education" => "Educativo".to_string(),
        "compilation" => "Recopilatorio".to_string(),
        "hack and slash" => "Hack and Slash".to_string(),
        "battle royale" => "Battle Royale".to_string(),
        "mmo" => "MMO".to_string(),
        "moba" => "MOBA".to_string(),
        "arcade" => "Arcade".to_string(),
        "indie" => "Indie".to_string(),
        "casual" => "Casual".to_string(),
        _ => trimmed.to_string(),
    }
}

fn spanish_month(month_en: &str) -> Option<&'static str> {
    match month_en.trim().to_lowercase().as_str() {
        "january" | "jan" | "01" | "1" => Some("enero"),
        "february" | "feb" | "02" | "2" => Some("febrero"),
        "march" | "mar" | "03" | "3" => Some("marzo"),
        "april" | "apr" | "04" | "4" => Some("abril"),
        "may" | "05" | "5" => Some("mayo"),
        "june" | "jun" | "06" | "6" => Some("junio"),
        "july" | "jul" | "07" | "7" => Some("julio"),
        "august" | "aug" | "08" | "8" => Some("agosto"),
        "september" | "sep" | "sept" | "09" | "9" => Some("septiembre"),
        "october" | "oct" | "10" => Some("octubre"),
        "november" | "nov" | "11" => Some("noviembre"),
        "december" | "dec" | "12" => Some("diciembre"),
        _ => None,
    }
}

pub fn translate_release_date_es(raw: &str) -> String {
    let trimmed = raw.trim();
    // 1) ISO YYYY-MM-DD
    if let Some((y, rest)) = trimmed.split_once('-') {
        if y.len() == 4 && y.chars().all(|c| c.is_ascii_digit()) {
            let parts: Vec<&str> = rest.split('-').collect();
            if parts.len() == 2 {
                if let (Some(m_es), Ok(d)) = (spanish_month(parts[0]), parts[1].parse::<u32>()) {
                    return format!("{d} de {m_es} de {y}");
                }
            }
        }
    }
    // 2) "June 21, 2019" or "June 2019"
    let cleaned = trimmed.replace(',', "");
    let tokens: Vec<&str> = cleaned.split_whitespace().collect();
    if tokens.len() == 3 {
        if let Some(m_es) = spanish_month(tokens[0]) {
            if let (Ok(d), true) = (
                tokens[1].parse::<u32>(),
                tokens[2].chars().all(|c| c.is_ascii_digit()),
            ) {
                return format!("{d} de {m_es} de {}", tokens[2]);
            }
        }
    } else if tokens.len() == 2 {
        if let Some(m_es) = spanish_month(tokens[0]) {
            if tokens[1].chars().all(|c| c.is_ascii_digit()) {
                return format!("{m_es} de {}", tokens[1]);
            }
        }
    }
    trimmed.to_string()
}

pub fn translate_esrb_es(raw: &str) -> String {
    let trimmed = raw.trim();
    let low = trimmed.to_lowercase();
    if low.starts_with("e10+") || low.contains("everyone 10+") {
        "E10+ · Mayores de 10".to_string()
    } else if low.starts_with("e -") || low.contains("everyone") {
        "E · Para todos".to_string()
    } else if low.starts_with("ec") || low.contains("early childhood") {
        "EC · Primera infancia".to_string()
    } else if low.starts_with("t -") || low.contains("teen") {
        "T · Adolescentes".to_string()
    } else if low.starts_with("m -") || low.contains("mature") {
        "M · Mayores de 17".to_string()
    } else if low.starts_with("ao") || low.contains("adults only") {
        "AO · Solo adultos".to_string()
    } else if low.starts_with("rp") || low.contains("rating pending") {
        "RP · Pendiente".to_string()
    } else {
        trimmed.to_string()
    }
}

fn translate_chunk_en_to_es(client: &Client, text: &str) -> Option<String> {
    let url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl=es&dt=t&q={}",
        urlencoding::encode(text)
    );
    let resp = client.get(&url).send().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let val: serde_json::Value = resp.json().ok()?;
    let sentences = val.get(0)?.as_array()?;
    let mut out = String::new();
    for s in sentences {
        if let Some(piece) = s.get(0).and_then(|x| x.as_str()) {
            out.push_str(piece);
        }
    }
    let trimmed = out.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn translate_text_to_spanish(text: &str) -> Option<String> {
    let normalized = text.replace("\r\n", "\n").trim().to_string();
    if normalized.is_empty() {
        return None;
    }
    let client = http_client().ok()?;

    // Group paragraphs cleanly into <= 1500 char requests so URLs stay safe and formatting is kept.
    let paragraphs: Vec<&str> = normalized.split("\n\n").collect();
    let mut translated_paragraphs: Vec<String> = Vec::with_capacity(paragraphs.len());
    let mut batch = String::new();

    let flush_batch = |buf: &mut String, out: &mut Vec<String>| -> bool {
        if buf.is_empty() {
            return true;
        }
        let chunk = std::mem::take(buf);
        let Some(es) = translate_chunk_en_to_es(&client, &chunk) else {
            return false;
        };
        out.push(es);
        true
    };

    for para in paragraphs {
        if !batch.is_empty() && batch.len() + para.len() + 2 > 1400 {
            if !flush_batch(&mut batch, &mut translated_paragraphs) {
                return None;
            }
        }
        if !batch.is_empty() {
            batch.push_str("\n\n");
        }
        batch.push_str(para);
    }
    if !flush_batch(&mut batch, &mut translated_paragraphs) {
        return None;
    }

    Some(translated_paragraphs.join("\n\n"))
}

pub fn translate_metadata_to_spanish(meta: &mut GameMetadata) -> bool {
    if meta.translated_es {
        return false;
    }
    meta.genres = meta.genres.iter().map(|g| translate_genre_es(g)).collect();
    if let Some(ref rd) = meta.release_date {
        meta.release_date = Some(translate_release_date_es(rd));
    }
    if let Some(ref esrb) = meta.esrb {
        meta.esrb = Some(translate_esrb_es(esrb));
    }

    let overview_ok = if let Some(ref ov) = meta.overview {
        if let Some(translated) = translate_text_to_spanish(ov) {
            meta.overview = Some(translated);
            true
        } else {
            false
        }
    } else {
        true
    };

    if overview_ok {
        meta.translated_es = true;
    }
    true
}

// -------------------- STEAM STORE SEARCH (NO API KEY) --------------------

#[derive(Deserialize)]
struct SteamStoreSearchResp {
    #[serde(default)]
    items: Vec<SteamStoreItem>,
}

#[derive(Deserialize)]
struct SteamStoreItem {
    id: u32,
    name: String,
    #[serde(default)]
    tiny_image: Option<String>,
}

#[derive(Deserialize)]
struct SteamBrowseEnvelope {
    response: Option<SteamBrowseResponse>,
}

#[derive(Deserialize)]
struct SteamBrowseResponse {
    #[serde(default)]
    store_items: Vec<SteamBrowseItem>,
}

#[derive(Deserialize)]
struct SteamBrowseItem {
    #[serde(default)]
    appid: u32,
    #[serde(default)]
    assets: Option<SteamBrowseAssets>,
}

#[derive(Deserialize)]
struct SteamBrowseAssets {
    #[serde(default)]
    asset_url_format: Option<String>,
    #[serde(default)]
    library_capsule: Option<String>,
    #[serde(default)]
    library_capsule_2x: Option<String>,
    #[serde(default)]
    main_capsule: Option<String>,
    #[serde(default)]
    header: Option<String>,
}

/// Resolves exact hashed Steam CDN vertical cover URLs for one or more AppIDs via `IStoreBrowseService`.
pub fn fetch_steam_vertical_cover_urls(app_ids: &[u32]) -> HashMap<u32, String> {
    let mut out = HashMap::new();
    if app_ids.is_empty() {
        return out;
    }
    let Ok(client) = http_client() else {
        return out;
    };

    let ids_json: Vec<serde_json::Value> = app_ids
        .iter()
        .map(|id| serde_json::json!({ "appid": id }))
        .collect();
    let payload = serde_json::json!({
        "ids": ids_json,
        "context": { "country_code": "US" },
        "data_request": { "include_assets": true }
    })
    .to_string();

    let url = format!(
        "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={}",
        urlencoding::encode(&payload)
    );
    let Ok(resp) = client.get(&url).send() else {
        return out;
    };
    let Ok(parsed) = resp.json::<SteamBrowseEnvelope>() else {
        return out;
    };
    let Some(items) = parsed.response.map(|r| r.store_items) else {
        return out;
    };

    for item in items {
        if item.appid == 0 {
            continue;
        }
        let Some(assets) = item.assets else {
            continue;
        };
        let Some(fmt) = assets
            .asset_url_format
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let best_file = [
            assets.library_capsule.as_deref(),
            assets.library_capsule_2x.as_deref(),
            assets.main_capsule.as_deref(),
            assets.header.as_deref(),
        ]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|s| !s.is_empty());

        if let Some(file) = best_file {
            let rel = fmt
                .replace("${FILENAME}", file)
                .trim_start_matches('/')
                .to_string();
            out.insert(
                item.appid,
                format!("https://shared.fastly.steamstatic.com/store_item_assets/{rel}"),
            );
        }
    }

    out
}

pub fn search_steam_store_covers(query: &str) -> Vec<CoverCandidate> {
    let clean = normalize_search_query(query);
    if clean.is_empty() {
        return Vec::new();
    }
    let Ok(client) = http_client() else {
        return Vec::new();
    };
    let url = format!(
        "https://store.steampowered.com/api/storesearch/?term={}&l=english&cc=US",
        urlencoding::encode(&clean)
    );
    let Ok(resp) = client.get(&url).send() else {
        return Vec::new();
    };
    let Ok(parsed) = resp.json::<SteamStoreSearchResp>() else {
        return Vec::new();
    };

    let items: Vec<SteamStoreItem> = parsed.items.into_iter().take(8).collect();
    let app_ids: Vec<u32> = items.iter().map(|i| i.id).collect();
    let resolved_urls = fetch_steam_vertical_cover_urls(&app_ids);

    items
        .into_iter()
        .filter_map(|item| {
            let url = resolved_urls.get(&item.id).cloned().or_else(|| {
                item.tiny_image
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from)
            })?;
            Some(CoverCandidate {
                id: format!("steam_{}", item.id),
                title: item.name,
                source: "Steam".to_string(),
                thumb_url: url.clone(),
                full_url: url,
                detected_console: None,
                details_slug: None,
            })
        })
        .collect()
}

// -------------------- EPIC GAMES CATALOG SCRAPER --------------------

#[derive(Deserialize)]
struct EpicAutocompleteResp {
    #[serde(default)]
    elements: Vec<EpicElement>,
}

#[derive(Deserialize)]
struct EpicElement {
    id: String,
    title: String,
    #[serde(default, rename = "keyImages")]
    key_images: Vec<EpicKeyImage>,
}

#[derive(Deserialize)]
struct EpicKeyImage {
    #[serde(rename = "type")]
    img_type: String,
    url: String,
}

fn pick_epic_tall_image(images: &[EpicKeyImage]) -> Option<String> {
    const PRIORITY: &[&str] = &[
        "OfferImageTall",
        "DieselStoreFrontTall",
        "Thumbnail",
        "CodeRedemption_340x440",
        "OfferImageWide",
    ];
    for wanted in PRIORITY {
        if let Some(found) = images.iter().find(|img| {
            img.img_type.eq_ignore_ascii_case(wanted)
                && (img.url.starts_with("http://") || img.url.starts_with("https://"))
        }) {
            return Some(found.url.clone());
        }
    }
    None
}

pub fn search_epic_store_covers(query: &str) -> Vec<CoverCandidate> {
    let clean = normalize_search_query(query);
    if clean.is_empty() {
        return Vec::new();
    }
    let Ok(client) = http_client() else {
        return Vec::new();
    };
    let url = format!(
        "https://api.egdata.app/autocomplete?query={}",
        urlencoding::encode(&clean)
    );
    let Ok(resp) = client.get(&url).send() else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(parsed) = resp.json::<EpicAutocompleteResp>() else {
        return Vec::new();
    };

    parsed
        .elements
        .into_iter()
        .filter_map(|el| {
            let img_url = pick_epic_tall_image(&el.key_images)?;
            Some(CoverCandidate {
                id: format!("epic_{}", el.id),
                title: el.title,
                source: "Epic Games".to_string(),
                thumb_url: img_url.clone(),
                full_url: img_url,
                detected_console: Some("PC".to_string()),
                details_slug: None,
            })
        })
        .take(6)
        .collect()
}

// -------------------- STEAMGRIDDB API V2 (OPTIONAL KEY) --------------------

#[derive(Deserialize)]
struct SgdbSearchResp {
    success: bool,
    #[serde(default)]
    data: Vec<SgdbGame>,
}

#[derive(Deserialize)]
struct SgdbGame {
    id: u64,
    name: String,
}

#[derive(Deserialize)]
struct SgdbGridsResp {
    success: bool,
    #[serde(default)]
    data: Vec<SgdbGrid>,
}

#[derive(Deserialize)]
struct SgdbGrid {
    id: u64,
    url: String,
    thumb: String,
}

pub fn search_steamgriddb_covers(query: &str, api_key: &str) -> Vec<CoverCandidate> {
    let key = api_key.trim();
    let clean = normalize_search_query(query);
    if key.is_empty() || clean.is_empty() {
        return Vec::new();
    }
    let Ok(client) = http_client() else {
        return Vec::new();
    };

    let search_url = format!(
        "https://www.steamgriddb.com/api/v2/search/autocomplete/{}",
        urlencoding::encode(&clean)
    );
    let Ok(search_resp) = client.get(&search_url).bearer_auth(key).send() else {
        return Vec::new();
    };
    let Ok(search_json) = search_resp.json::<SgdbSearchResp>() else {
        return Vec::new();
    };
    if !search_json.success || search_json.data.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    for game in search_json.data.into_iter().take(2) {
        let grids_url = format!(
            "https://www.steamgriddb.com/api/v2/grids/game/{}?dimensions=600x900,342x482&types=static",
            game.id
        );
        if let Ok(g_resp) = client.get(&grids_url).bearer_auth(key).send() {
            if let Ok(g_json) = g_resp.json::<SgdbGridsResp>() {
                if g_json.success {
                    for grid in g_json.data.into_iter().take(6) {
                        out.push(CoverCandidate {
                            id: format!("sgdb_{}", grid.id),
                            title: game.name.clone(),
                            source: "SteamGridDB".to_string(),
                            thumb_url: grid.thumb,
                            full_url: grid.url,
                            detected_console: None,
                            details_slug: None,
                        });
                    }
                }
            }
        }
    }
    out
}

// -------------------- AUTOMATIC COVER + BACK COVER + SPINE DETECTION --------------------

pub struct AutoCoverResult {
    pub cover_path: Option<String>,
    pub back_cover_path: Option<String>,
    pub spine_cover_path: Option<String>,
    pub box3d_cover_path: Option<String>,
    pub banner_path: Option<String>,
    pub launchbox_slug: Option<String>,
    pub detected_console: Option<String>,
    pub metadata: Option<GameMetadata>,
}

/// Primary source: LaunchBox GamesDB (Box - Front, Box - Back, Box - Spine, Box - 3D PNG, Banner + metadata),
/// followed by optional SteamGridDB (if API key configured) and Steam Store fallback.
pub fn auto_fetch_cover_and_console(
    title: &str,
    preferred_badge: Option<&str>,
    sgdb_api_key: &str,
) -> AutoCoverResult {
    let clean = normalize_search_query(title);
    let mut res = AutoCoverResult {
        cover_path: None,
        back_cover_path: None,
        spine_cover_path: None,
        box3d_cover_path: None,
        banner_path: None,
        launchbox_slug: None,
        detected_console: None,
        metadata: None,
    };
    if title_tokens(&clean).is_empty() {
        return res;
    }

    // 1) LaunchBox GamesDB: Front + Back + Spine + Box-3D PNG + Banner + Console + Metadata
    let lb_hits = search_launchbox_hits(&clean, preferred_badge);
    if let Some(best) = lb_hits
        .into_iter()
        .find(|h| title_match_score(&clean, &h.title).unwrap_or(0) >= STRICT_MATCH)
    {
        let bundle = fetch_and_cache_launchbox_bundle(&best.details_slug);
        let front = bundle.front.or_else(|| {
            cache_cover_from_url(&best.thumb_url, Some(&format!("lb_thumb_{}", best.details_slug)))
                .ok()
        });
        res.cover_path = front;
        res.back_cover_path = bundle.back;
        res.spine_cover_path = bundle.spine;
        res.box3d_cover_path = bundle.box3d;
        res.banner_path = bundle.banner;
        res.launchbox_slug = Some(best.details_slug);
        res.detected_console = best.detected_console;
        res.metadata = bundle.metadata;
        if res.cover_path.is_some() {
            return res;
        }
    }

    let try_cache = |cand: &CoverCandidate| cache_cover_from_url(&cand.full_url, Some(&cand.id)).ok();

    // 2) SteamGridDB (optional API key)
    if !sgdb_api_key.trim().is_empty() {
        for cand in search_steamgriddb_covers(&clean, sgdb_api_key)
            .iter()
            .filter(|c| title_match_score(&clean, &c.title).unwrap_or(0) >= STRICT_MATCH)
            .take(2)
        {
            if let Some(saved) = try_cache(cand) {
                res.cover_path = Some(saved);
                return res;
            }
        }
    }

    // 3) Steam Store Search (vertical library art for PC games)
    for cand in search_steam_store_covers(&clean)
        .iter()
        .filter(|c| title_match_score(&clean, &c.title).unwrap_or(0) >= STRICT_MATCH)
    {
        if let Some(saved) = try_cache(cand) {
            res.cover_path = Some(saved);
            return res;
        }
    }

    // 4) Epic Games Store fallback
    for cand in search_epic_store_covers(&clean)
        .iter()
        .filter(|c| title_match_score(&clean, &c.title).unwrap_or(0) >= STRICT_MATCH)
    {
        if let Some(saved) = try_cache(cand) {
            res.cover_path = Some(saved);
            if res.detected_console.is_none() {
                res.detected_console = Some("PC".to_string());
            }
            return res;
        }
    }

    res
}
