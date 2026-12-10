//! TrueType/OpenType font discovery, caching, and `ab_glyph` metrics (`assets/fonts/`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use sesmotion_layout::FontMetrics;

static FONT_CACHE: OnceLock<Mutex<HashMap<String, Option<Arc<FontVec>>>>> = OnceLock::new();

fn normalize_name(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn font_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    dirs.push(PathBuf::from("assets/fonts"));
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs.push(parent.join("assets/fonts"));
            dirs.push(parent.join("../../assets/fonts"));
            dirs.push(parent.join("../../../assets/fonts"));
        }
    }
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    dirs.push(manifest_dir.join("../../assets/fonts"));
    dirs
}

/// Lists all available font stems in `assets/fonts/`.
#[must_use]
pub fn list_available_fonts() -> Vec<String> {
    let mut names = Vec::new();
    for dir in font_dirs() {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(str::to_ascii_lowercase);
                if matches!(ext.as_deref(), Some("ttf" | "otf")) {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        if !names.iter().any(|n| n == stem) {
                            names.push(stem.to_owned());
                        }
                    }
                }
            }
            if !names.is_empty() {
                break;
            }
        }
    }
    names.sort();
    names
}

fn find_font_path(name: &str, weight: i64) -> Option<PathBuf> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let direct = Path::new(trimmed);
    if direct.is_file() {
        return Some(direct.to_path_buf());
    }

    let target = normalize_name(trimmed);
    let want_bold = weight >= 600;

    for dir in font_dirs() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut candidates: Vec<(String, PathBuf)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase);
            if matches!(ext.as_deref(), Some("ttf" | "otf")) {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    candidates.push((normalize_name(stem), path));
                }
            }
        }

        // 1. Exact normalized stem match (e.g. "Outfit-Bold" -> "outfitbold")
        if let Some((_, path)) = candidates.iter().find(|(norm, _)| *norm == target) {
            return Some(path.clone());
        }

        // 2. Family prefix match with weight preference
        let suffix = if want_bold { "bold" } else { "regular" };
        let preferred = format!("{target}{suffix}");
        if let Some((_, path)) = candidates.iter().find(|(norm, _)| *norm == preferred) {
            return Some(path.clone());
        }
        let regular_fallback = format!("{target}regular");
        if let Some((_, path)) = candidates
            .iter()
            .find(|(norm, _)| *norm == regular_fallback)
        {
            return Some(path.clone());
        }
        if let Some((_, path)) = candidates
            .iter()
            .find(|(norm, _)| norm.starts_with(&target))
        {
            return Some(path.clone());
        }
    }
    None
}

/// Resolves and caches a TrueType/OpenType font by family/stem name or file path.
#[must_use]
pub fn resolve_font(name: &str, weight: i64) -> Option<Arc<FontVec>> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let key = format!(
        "{}@{}",
        normalize_name(trimmed),
        if weight >= 600 { "bold" } else { "reg" }
    );
    let cache = FONT_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(cached) = guard.get(&key) {
            return cached.clone();
        }
    }

    let loaded = find_font_path(trimmed, weight).and_then(|path| {
        let bytes = std::fs::read(path).ok()?;
        FontVec::try_from_vec(bytes).ok().map(Arc::new)
    });

    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, loaded.clone());
    }
    loaded
}

/// [`FontMetrics`] adapter backed by an `ab_glyph::FontVec`.
pub struct TrueTypeFontMetrics {
    /// Loaded font data.
    pub font: Arc<FontVec>,
}

impl FontMetrics for TrueTypeFontMetrics {
    fn advance(&self, ch: char, size_px: f64) -> f64 {
        let scaled = self.font.as_scaled(PxScale::from(size_px as f32));
        let glyph_id = self.font.glyph_id(ch);
        f64::from(scaled.h_advance(glyph_id))
    }
}
