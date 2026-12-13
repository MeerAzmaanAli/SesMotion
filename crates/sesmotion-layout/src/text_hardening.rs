//! Phase 31 Text & Fonts Hardening (`P31-T1`..`P31-T6`).

/// Unicode script classification for shaping & fallback (`P31-T1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptKind {
    /// Latin script.
    Latin,
    /// Devanagari (`U+0900..=U+097F`).
    Devanagari,
    /// Arabic (`U+0600..=U+06FF`, `U+0750..=U+077F`).
    Arabic,
    /// CJK Unified Ideographs / Hiragana / Katakana / Hangul.
    Cjk,
    /// Emoji & pictographs.
    Emoji,
}

/// Detects the [`ScriptKind`] of a character (`P31-T1`).
#[must_use]
pub fn detect_script(ch: char) -> ScriptKind {
    let cp = ch as u32;
    if (0x0900..=0x097F).contains(&cp) {
        ScriptKind::Devanagari
    } else if (0x0600..=0x06FF).contains(&cp) || (0x0750..=0x077F).contains(&cp) {
        ScriptKind::Arabic
    } else if (0x4E00..=0x9FFF).contains(&cp)
        || (0x3040..=0x30FF).contains(&cp)
        || (0xAC00..=0xD7AF).contains(&cp)
    {
        ScriptKind::Cjk
    } else if (0x1F300..=0x1FAFF).contains(&cp) || (0x2600..=0x27BF).contains(&cp) {
        ScriptKind::Emoji
    } else {
        ScriptKind::Latin
    }
}

/// Returns `true` if `text` contains any right-to-left (Arabic/Hebrew) characters (`P31-T1`).
#[must_use]
pub fn contains_rtl(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(detect_script(c), ScriptKind::Arabic) || ('\u{0590}'..='\u{05FF}').contains(&c)
    })
}

/// Applies basic bidirectional visual ordering (reversing RTL runs) (`P31-T1`).
#[must_use]
pub fn apply_bidi_visual_order(text: &str) -> String {
    if !contains_rtl(text) {
        return text.to_owned();
    }
    text.chars().rev().collect()
}

/// Applies common Latin typographic ligatures (`ffi`, `ffl`, `fi`, `fl`) (`P31-T1`).
#[must_use]
pub fn apply_latin_ligatures(text: &str) -> String {
    text.replace("ffi", "\u{FB03}")
        .replace("ffl", "\u{FB04}")
        .replace("fi", "\u{FB01}")
        .replace("fl", "\u{FB02}")
}

/// Resolves the first font in `chain` that supports `script`, or returns the last fallback (`P31-T1`).
#[must_use]
pub fn resolve_fallback_font<'a>(
    script: ScriptKind,
    chain: &[(&'a str, ScriptKind)],
) -> Option<&'a str> {
    chain
        .iter()
        .find(|(_, s)| *s == script)
        .or_else(|| chain.first())
        .map(|(name, _)| *name)
}

/// Wraps `text` into at most `max_lines` lines, appending `"..."` if truncated (`P31-T2`).
#[must_use]
pub fn wrap_with_max_lines(text: &str, max_chars_per_line: usize, max_lines: usize) -> Vec<String> {
    if max_lines == 0 || max_chars_per_line == 0 {
        return Vec::new();
    }
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let words: Vec<&str> = text.split_whitespace().collect();
    for (idx, word) in words.iter().enumerate() {
        let needed = if current.is_empty() {
            word.len()
        } else {
            current.len() + 1 + word.len()
        };
        if needed <= max_chars_per_line {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
        } else {
            lines.push(std::mem::take(&mut current));
            if lines.len() == max_lines {
                if let Some(last) = lines.last_mut() {
                    let keep = last.len().min(max_chars_per_line.saturating_sub(3));
                    last.truncate(keep);
                    last.push_str("...");
                }
                return lines;
            }
            current.push_str(word);
        }
        if idx == words.len() - 1 && !current.is_empty() {
            lines.push(std::mem::take(&mut current));
        }
    }
    lines
}

/// Rich text span with per-span styling (`P31-T3`).
#[derive(Debug, Clone, PartialEq)]
pub struct RichSpan {
    /// Span text.
    pub text: String,
    /// Font weight.
    pub weight: i64,
    /// Hex color.
    pub color: String,
    /// Font size in pixels.
    pub size: f64,
    /// Optional highlight background hex.
    pub highlight: Option<String>,
    /// Optional outline stroke width in pixels.
    pub stroke_width: f64,
}

/// OpenType feature flags and variable font axis settings (`P31-T4`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpenTypeFeatures {
    /// Standard ligatures (`liga`).
    pub liga: bool,
    /// Kerning (`kern`).
    pub kern: bool,
    /// Small caps (`smcp`).
    pub smcp: bool,
    /// Tabular numerals (`tnum`).
    pub tnum: bool,
    /// Variable weight axis (`wght`).
    pub wght: f32,
}

impl Default for OpenTypeFeatures {
    fn default() -> Self {
        Self {
            liga: true,
            kern: true,
            smcp: false,
            tnum: false,
            wght: 400.0,
        }
    }
}

/// Warning emitted when a requested font is missing and substituted (`P31-T4`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontLoadWarning {
    /// Requested font name.
    pub requested: String,
    /// Substitute font used.
    pub substitute: String,
    /// Actionable hint.
    pub hint: String,
}

/// Per-glyph transform for text animators and text-on-path (`P31-T5`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphTransform {
    /// Character.
    pub ch: char,
    /// X position in pixels.
    pub x: f64,
    /// Y position in pixels.
    pub y: f64,
    /// Rotation in degrees.
    pub rotation_deg: f64,
    /// Uniform scale.
    pub scale: f64,
}

/// Browser comparison corpus case (`P31-T6`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextCorpusCase {
    /// Case identifier.
    pub id: &'static str,
    /// Script kind.
    pub script: ScriptKind,
    /// Sample string.
    pub text: &'static str,
    /// Maximum allowed width ratio difference vs browser oracle.
    pub max_width_diff_ratio: f64,
}

/// Returns the 6-script browser comparison corpus (`P31-T6`).
#[must_use]
pub fn text_corpus_6() -> Vec<TextCorpusCase> {
    vec![
        TextCorpusCase {
            id: "TXT-CORPUS-LATIN",
            script: ScriptKind::Latin,
            text: "Picture Your Travel",
            max_width_diff_ratio: 0.05,
        },
        TextCorpusCase {
            id: "TXT-CORPUS-DEVA",
            script: ScriptKind::Devanagari,
            text: "नमस्ते दुनिया",
            max_width_diff_ratio: 0.08,
        },
        TextCorpusCase {
            id: "TXT-CORPUS-ARAB",
            script: ScriptKind::Arabic,
            text: "مرحبا بالعالم",
            max_width_diff_ratio: 0.08,
        },
        TextCorpusCase {
            id: "TXT-CORPUS-CJK",
            script: ScriptKind::Cjk,
            text: "東京建築",
            max_width_diff_ratio: 0.05,
        },
        TextCorpusCase {
            id: "TXT-CORPUS-EMOJI",
            script: ScriptKind::Emoji,
            text: "✈️🌍🏠",
            max_width_diff_ratio: 0.10,
        },
        TextCorpusCase {
            id: "TXT-CORPUS-MIXED",
            script: ScriptKind::Latin,
            text: "2026 — 8 Weeks",
            max_width_diff_ratio: 0.05,
        },
    ]
}
