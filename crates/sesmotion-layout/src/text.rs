//! Text shaping, word wrapping, alignment, letter spacing, highlight, and auto-fit.

use ab_glyph::{Font, FontVec, ScaleFont};

/// Horizontal text alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    /// Align text to the left edge.
    Left,
    /// Center text horizontally.
    Center,
    /// Align text to the right edge.
    Right,
}

impl TextAlign {
    /// Parses an alignment string (`"left"`, `"center"`, `"right"`).
    #[must_use]
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "left" => Self::Left,
            "right" => Self::Right,
            _ => Self::Center,
        }
    }
}

/// Optional character-range highlight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighlightRange {
    /// Inclusive start character index.
    pub start: usize,
    /// Exclusive end character index.
    pub end: usize,
}

/// Resolved text styling and box constraints.
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    /// Target font size in pixels.
    pub size: f64,
    /// Font weight (e.g. 400 regular, 700 bold).
    pub weight: i64,
    /// Extra tracking between characters in pixels.
    pub letter_spacing: f64,
    /// Line height multiplier (e.g. `1.2`).
    pub line_height: f64,
    /// Horizontal alignment.
    pub align: TextAlign,
    /// Maximum box width in pixels.
    pub max_width: f64,
    /// Maximum box height in pixels (used by `auto_fit`).
    pub max_height: f64,
    /// Whether to shrink/grow font size to fit `max_width` x `max_height`.
    pub auto_fit: bool,
    /// Minimum font size for `auto_fit`.
    pub min_size: f64,
    /// Maximum font size for `auto_fit`.
    pub max_size: f64,
    /// Optional highlight range.
    pub highlight: Option<HighlightRange>,
}

/// Single positioned glyph within a laid-out line.
#[derive(Debug, Clone, PartialEq)]
pub struct PositionedGlyph {
    /// Character.
    pub ch: char,
    /// X offset relative to the text box left edge.
    pub x: f64,
    /// Baseline/top Y offset relative to the text box top edge.
    pub y: f64,
    /// Horizontal advance in pixels (excluding letter spacing).
    pub advance: f64,
    /// Whether this glyph falls inside the highlight range.
    pub is_highlighted: bool,
}

/// Single wrapped line of text.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLine {
    /// Line string.
    pub text: String,
    /// Total width of this line in pixels.
    pub width: f64,
    /// Starting X offset within the text box.
    pub x_offset: f64,
    /// Top Y offset within the text box.
    pub y_offset: f64,
    /// Positioned glyphs.
    pub glyphs: Vec<PositionedGlyph>,
}

/// Complete laid-out text block.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLayout {
    /// Final resolved font size (after `auto_fit` if enabled).
    pub font_size: f64,
    /// Line height in pixels.
    pub line_height_px: f64,
    /// Maximum line width in pixels.
    pub total_width: f64,
    /// Total height of all lines in pixels.
    pub total_height: f64,
    /// Wrapped lines.
    pub lines: Vec<TextLine>,
}

/// Font metrics provider for text layout.
pub trait FontMetrics {
    /// Returns the horizontal advance width in pixels for `ch` at `size_px`.
    fn advance(&self, ch: char, size_px: f64) -> f64;
}

/// Built-in deterministic monospace/proportional fallback font metrics.
#[derive(Debug, Default, Clone, Copy)]
pub struct BuiltinFont;

impl FontMetrics for BuiltinFont {
    fn advance(&self, ch: char, size_px: f64) -> f64 {
        let ratio = match ch {
            ' ' => 0.35,
            'i' | 'l' | '!' | '|' | '.' | ',' | ':' | ';' | '\'' => 0.32,
            'f' | 'j' | 'r' | 't' => 0.42,
            'm' | 'w' | 'M' | 'W' => 0.78,
            _ => 0.58,
        };
        size_px * ratio
    }
}

/// `ab_glyph`-backed font metrics for real TTF/OTF font files.
#[derive(Debug)]
pub struct AbGlyphFont {
    font: FontVec,
}

impl AbGlyphFont {
    /// Loads a TTF/OTF font from raw bytes.
    ///
    /// # Errors
    /// Returns `ab_glyph::InvalidFont` if the bytes are not a valid font.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, ab_glyph::InvalidFont> {
        let font = FontVec::try_from_vec(bytes)?;
        Ok(Self { font })
    }

    /// Returns a reference to the underlying `ab_glyph::FontVec`.
    #[must_use]
    pub fn inner(&self) -> &FontVec {
        &self.font
    }
}

impl FontMetrics for AbGlyphFont {
    fn advance(&self, ch: char, size_px: f64) -> f64 {
        let scaled = self.font.as_scaled(size_px as f32);
        let glyph_id = self.font.glyph_id(ch);
        f64::from(scaled.h_advance(glyph_id))
    }
}

/// Lays out `text` with wrapping, alignment, letter spacing, highlight, and optional `auto_fit`.
#[must_use]
pub fn layout_text(text: &str, style: &TextStyle, font: &dyn FontMetrics) -> TextLayout {
    if !style.auto_fit {
        return layout_at_size(text, style, style.size.max(1.0), font);
    }

    let mut lo = style.min_size.max(1.0);
    let mut hi = style.max_size.max(lo);
    let mut best = layout_at_size(text, style, lo, font);

    for _ in 0..16 {
        let mid = (lo + hi) * 0.5;
        let candidate = layout_at_size(text, style, mid, font);
        if candidate.total_width <= style.max_width + 0.5
            && candidate.total_height <= style.max_height + 0.5
        {
            best = candidate;
            lo = mid;
        } else {
            hi = mid;
        }
    }
    best
}

fn layout_at_size(
    text: &str,
    style: &TextStyle,
    font_size: f64,
    font: &dyn FontMetrics,
) -> TextLayout {
    let line_height_px = font_size * style.line_height.max(0.5);
    let bold_scale = if style.weight >= 600 { 1.04 } else { 1.0 };

    let measure_char = |ch: char| -> f64 { font.advance(ch, font_size) * bold_scale };
    let measure_str = |s: &str| -> f64 {
        let chars: Vec<char> = s.chars().collect();
        if chars.is_empty() {
            return 0.0;
        }
        let sum: f64 = chars.iter().map(|&c| measure_char(c)).sum();
        let spacing = style.letter_spacing * ((chars.len().saturating_sub(1)) as f64);
        (sum + spacing).max(0.0)
    };

    // Wrap lines by paragraph then word.
    let mut raw_lines: Vec<(String, usize)> = Vec::new();
    let mut global_char_offset = 0usize;

    for para in text.split('\n') {
        if para.is_empty() {
            raw_lines.push((String::new(), global_char_offset));
            global_char_offset += 1;
            continue;
        }

        let mut current = String::new();
        let mut current_start = global_char_offset;
        let mut word_offset = global_char_offset;

        for word in para.split(' ') {
            if current.is_empty() {
                current.push_str(word);
            } else {
                let candidate = format!("{current} {word}");
                if measure_str(&candidate) <= style.max_width || style.max_width <= 0.0 {
                    current = candidate;
                } else {
                    raw_lines.push((current, current_start));
                    current = word.to_owned();
                    current_start = word_offset;
                }
            }
            word_offset += word.chars().count() + 1;
        }
        raw_lines.push((current, current_start));
        global_char_offset += para.chars().count() + 1;
    }

    let mut lines = Vec::with_capacity(raw_lines.len());
    let mut total_width = 0.0_f64;

    for (line_idx, (line_str, start_char)) in raw_lines.into_iter().enumerate() {
        let width = measure_str(&line_str);
        total_width = total_width.max(width);
        let x_offset = match style.align {
            TextAlign::Left => 0.0,
            TextAlign::Center => ((style.max_width - width) * 0.5).max(0.0),
            TextAlign::Right => (style.max_width - width).max(0.0),
        };
        let y_offset = (line_idx as f64) * line_height_px;

        let mut glyphs = Vec::new();
        let mut cursor_x = x_offset;
        for (i, ch) in line_str.chars().enumerate() {
            let adv = measure_char(ch);
            let char_idx = start_char + i;
            let is_highlighted = style
                .highlight
                .is_some_and(|h| char_idx >= h.start && char_idx < h.end);
            glyphs.push(PositionedGlyph {
                ch,
                x: cursor_x,
                y: y_offset,
                advance: adv,
                is_highlighted,
            });
            cursor_x += adv + style.letter_spacing;
        }

        lines.push(TextLine {
            text: line_str,
            width,
            x_offset,
            y_offset,
            glyphs,
        });
    }

    let total_height = (lines.len() as f64) * line_height_px;
    TextLayout {
        font_size,
        line_height_px,
        total_width,
        total_height,
        lines,
    }
}
