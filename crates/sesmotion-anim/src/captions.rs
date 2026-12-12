//! Word timing import (SRT / JSON) and kinetic caption item generation (`P11-T3`).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sesmotion_core::{Animation, Item, ItemType, MarkerStub, TimingOffset};

use crate::keyframes::AnimError;

/// A single timed word entry for kinetic captions (`P11-T3`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WordTimestamp {
    /// Word text.
    pub word: String,
    /// Start time in seconds.
    pub start: f64,
    /// End time in seconds.
    pub end: f64,
    /// Whether this word is stressed (triggers `scale_on_stress` when used).
    #[serde(default)]
    pub stress: bool,
}

/// Styling options for [`build_caption_items`].
#[derive(Debug, Clone, PartialEq)]
pub struct CaptionStyle {
    /// Horizontal position (`x`).
    pub x: String,
    /// Vertical position (`y`).
    pub y: String,
    /// Font size in pixels.
    pub size: f64,
    /// Text fill color or theme token.
    pub fill: String,
    /// Animation preset name (`pop_on_beat`, `word_highlight`, `scale_on_stress`, or `fade_in`).
    pub preset: String,
}

impl Default for CaptionStyle {
    fn default() -> Self {
        Self {
            x: "50%".to_owned(),
            y: "78%".to_owned(),
            size: 48.0,
            fill: "$fg".to_owned(),
            preset: "word_highlight".to_owned(),
        }
    }
}

/// Parses a JSON array of [`WordTimestamp`]s (`P11-T3`).
///
/// # Errors
/// Returns [`AnimError`] if JSON parsing fails or any timestamp has `end < start`.
pub fn parse_word_timings_json(raw: &str) -> Result<Vec<WordTimestamp>, AnimError> {
    let words: Vec<WordTimestamp> =
        serde_json::from_str(raw).map_err(|e| AnimError::IncompatibleInterpolation {
            prop: "word_timings".to_owned(),
            detail: format!("invalid word-timing JSON: {e}"),
        })?;
    for w in &words {
        if w.start < 0.0 || w.end < w.start {
            return Err(AnimError::IncompatibleInterpolation {
                prop: "word_timings".to_owned(),
                detail: format!(
                    "invalid timing [{}, {}] for word '{}'",
                    w.start, w.end, w.word
                ),
            });
        }
    }
    Ok(words)
}

/// Parses an `.srt` subtitle string into [`WordTimestamp`]s (`P11-T3`).
///
/// Multi-word cues are split evenly across the cue's `[start, end]` interval.
///
/// # Errors
/// Returns [`AnimError`] if an SRT timestamp is malformed.
pub fn parse_srt_word_timings(srt: &str) -> Result<Vec<WordTimestamp>, AnimError> {
    let normalized = srt.replace("\r\n", "\n");
    let mut out = Vec::new();
    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if lines.len() < 2 {
            continue;
        }
        let arrow_idx = lines.iter().position(|l| l.contains("-->"));
        let Some(idx) = arrow_idx else {
            continue;
        };
        let Some((start_str, end_str)) = lines[idx].split_once("-->") else {
            continue;
        };
        let start = parse_srt_time(start_str.trim())?;
        let end = parse_srt_time(end_str.trim())?;
        if end <= start {
            continue;
        }
        let text = lines[idx + 1..].join(" ");
        let words: Vec<&str> = text.split_whitespace().collect();
        if words.is_empty() {
            continue;
        }
        let step = (end - start) / (words.len() as f64);
        for (i, word) in words.into_iter().enumerate() {
            let ws = start + (i as f64) * step;
            let we = ws + step;
            out.push(WordTimestamp {
                word: word.to_owned(),
                start: ws,
                end: we,
                stress: false,
            });
        }
    }
    Ok(out)
}

fn parse_srt_time(s: &str) -> Result<f64, AnimError> {
    let (hms, ms_str) = s
        .split_once(',')
        .or_else(|| s.split_once('.'))
        .ok_or_else(|| AnimError::IncompatibleInterpolation {
            prop: "srt_time".to_owned(),
            detail: format!("invalid SRT timestamp '{s}'"),
        })?;
    let parts: Vec<&str> = hms.split(':').collect();
    if parts.len() != 3 {
        return Err(AnimError::IncompatibleInterpolation {
            prop: "srt_time".to_owned(),
            detail: format!("expected HH:MM:SS in '{s}'"),
        });
    }
    let h: f64 = parts[0]
        .parse()
        .map_err(|_| AnimError::IncompatibleInterpolation {
            prop: "srt_time".to_owned(),
            detail: format!("invalid hours in '{s}'"),
        })?;
    let m: f64 = parts[1]
        .parse()
        .map_err(|_| AnimError::IncompatibleInterpolation {
            prop: "srt_time".to_owned(),
            detail: format!("invalid minutes in '{s}'"),
        })?;
    let sec: f64 = parts[2]
        .parse()
        .map_err(|_| AnimError::IncompatibleInterpolation {
            prop: "srt_time".to_owned(),
            detail: format!("invalid seconds in '{s}'"),
        })?;
    let ms: f64 = ms_str
        .parse()
        .map_err(|_| AnimError::IncompatibleInterpolation {
            prop: "srt_time".to_owned(),
            detail: format!("invalid milliseconds in '{s}'"),
        })?;
    Ok(h * 3600.0 + m * 60.0 + sec + ms / 1000.0)
}

/// Builds timed caption [`Item`]s and [`MarkerStub`]s from [`WordTimestamp`]s (`P11-T3`).
#[must_use]
pub fn build_caption_items(
    words: &[WordTimestamp],
    id_prefix: &str,
    style: &CaptionStyle,
) -> (Vec<Item>, Vec<MarkerStub>) {
    let mut items = Vec::with_capacity(words.len());
    let mut markers = Vec::with_capacity(words.len());

    for (idx, w) in words.iter().enumerate() {
        let marker_name = format!("{id_prefix}_word_{idx}");
        markers.push(MarkerStub {
            name: marker_name.clone(),
            at: w.start,
            kind: Some("word".to_owned()),
        });

        let mut props = IndexMap::new();
        props.insert("x".to_owned(), json!(style.x));
        props.insert("y".to_owned(), json!(style.y));
        props.insert("width".to_owned(), json!("80%"));
        props.insert("height".to_owned(), json!(style.size * 1.6));
        props.insert("text".to_owned(), json!(w.word));
        props.insert("size".to_owned(), json!(style.size));
        props.insert("fill".to_owned(), json!(style.fill));

        let preset = if w.stress {
            "scale_on_stress".to_owned()
        } else {
            style.preset.clone()
        };
        let dur = (w.end - w.start).max(0.05);

        items.push(Item {
            id: format!("{id_prefix}_{idx}"),
            item_type: ItemType::Text,
            props,
            z: None,
            pivot: None,
            anims: vec![Animation {
                preset: Some(preset),
                track: None,
                at: Some(TimingOffset::Relative(format!("@{marker_name}"))),
                dur: Some(dur),
                ease: Some("out_cubic".to_owned()),
                stagger: None,
                follow_path: None,
                motion: None,
            }],
            children: Vec::new(),
        });
    }

    (items, markers)
}
