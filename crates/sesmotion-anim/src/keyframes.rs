//! Keyframe tracks and interpolation for numbers, colors, and units.

use crate::easing::{Easing, EasingError};
use crate::time::{seconds_to_frames, TimeError};
use sesmotion_core::{Color, KeyframeTrack, PropError, PropKind, PropValue, Unit};
use std::fmt;

/// Errors returned when evaluating keyframe tracks.
#[derive(Debug, Clone, PartialEq)]
pub enum AnimError {
    /// Keyframe track has no keyframes.
    EmptyTrack(String),
    /// Keyframe timestamps are not monotonically non-decreasing.
    UnsortedKeyframes(String),
    /// Values cannot be interpolated together (e.g., `Px` with `Percent`).
    IncompatibleInterpolation {
        /// Property name.
        prop: String,
        /// Explanation.
        detail: String,
    },
    /// Animation starts or ends outside its scene duration.
    TimeOutOfScene {
        /// Item ID.
        item_id: String,
        /// Animation end time in seconds.
        end_seconds: f64,
        /// Scene duration in seconds.
        scene_duration: f64,
    },
    /// Unknown animation preset name.
    UnknownPreset(String),
    /// Time conversion error.
    Time(TimeError),
    /// Easing parse error.
    Easing(EasingError),
    /// Property parse error.
    Prop(PropError),
}

impl fmt::Display for AnimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrack(prop) => write!(f, "keyframe track for '{prop}' is empty"),
            Self::UnsortedKeyframes(prop) => {
                write!(f, "keyframes for '{prop}' must be sorted by time")
            }
            Self::IncompatibleInterpolation { prop, detail } => {
                write!(f, "cannot interpolate '{prop}': {detail}")
            }
            Self::TimeOutOfScene {
                item_id,
                end_seconds,
                scene_duration,
            } => write!(
                f,
                "animation on '{item_id}' ends at {end_seconds}s outside scene duration {scene_duration}s"
            ),
            Self::UnknownPreset(name) => write!(f, "unknown animation preset '{name}'"),
            Self::Time(e) => write!(f, "{e}"),
            Self::Easing(e) => write!(f, "{e}"),
            Self::Prop(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for AnimError {}

impl From<TimeError> for AnimError {
    fn from(err: TimeError) -> Self {
        Self::Time(err)
    }
}

impl From<EasingError> for AnimError {
    fn from(err: EasingError) -> Self {
        Self::Easing(err)
    }
}

impl From<PropError> for AnimError {
    fn from(err: PropError) -> Self {
        Self::Prop(err)
    }
}

/// Linearly interpolates between two finite numbers.
#[must_use]
pub fn interpolate_number(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Interpolates between two [`Color`] values.
///
/// # Errors
/// Returns [`AnimError::IncompatibleInterpolation`] if a concrete RGBA color is mixed with a theme token.
pub fn interpolate_color(prop: &str, a: &Color, b: &Color, t: f64) -> Result<Color, AnimError> {
    match (a, b) {
        (
            Color::Rgba {
                r: r1,
                g: g1,
                b: b1,
                a: a1,
            },
            Color::Rgba {
                r: r2,
                g: g2,
                b: b2,
                a: a2,
            },
        ) => {
            let lerp_u8 = |c1: u8, c2: u8| -> u8 {
                interpolate_number(f64::from(c1), f64::from(c2), t)
                    .round()
                    .clamp(0.0, 255.0) as u8
            };
            Ok(Color::Rgba {
                r: lerp_u8(*r1, *r2),
                g: lerp_u8(*g1, *g2),
                b: lerp_u8(*b1, *b2),
                a: lerp_u8(*a1, *a2),
            })
        }
        (Color::Token(t1), Color::Token(t2)) => {
            if t < 0.5 {
                Ok(Color::Token(t1.clone()))
            } else {
                Ok(Color::Token(t2.clone()))
            }
        }
        _ => Err(AnimError::IncompatibleInterpolation {
            prop: prop.to_owned(),
            detail: "cannot interpolate between concrete RGBA and theme token".to_owned(),
        }),
    }
}

/// Interpolates between two [`Unit`] values of the same variant.
///
/// # Errors
/// Returns [`AnimError::IncompatibleInterpolation`] if `Px` and `Percent` are mixed.
pub fn interpolate_unit(prop: &str, a: Unit, b: Unit, t: f64) -> Result<Unit, AnimError> {
    match (a, b) {
        (Unit::Px(v1), Unit::Px(v2)) => Ok(Unit::Px(interpolate_number(v1, v2, t))),
        (Unit::Percent(v1), Unit::Percent(v2)) => Ok(Unit::Percent(interpolate_number(v1, v2, t))),
        _ => Err(AnimError::IncompatibleInterpolation {
            prop: prop.to_owned(),
            detail: "cannot interpolate between px and % units".to_owned(),
        }),
    }
}

/// Interpolates between two [`PropValue`]s at progress `t`.
///
/// # Errors
/// Returns [`AnimError::IncompatibleInterpolation`] if the two values have incompatible types.
pub fn interpolate_prop_value(
    prop: &str,
    a: &PropValue,
    b: &PropValue,
    t: f64,
) -> Result<PropValue, AnimError> {
    match (a, b) {
        (PropValue::Number(v1), PropValue::Number(v2)) => {
            Ok(PropValue::Number(interpolate_number(*v1, *v2, t)))
        }
        (PropValue::Integer(v1), PropValue::Integer(v2)) => {
            let v = interpolate_number(*v1 as f64, *v2 as f64, t).round() as i64;
            Ok(PropValue::Integer(v))
        }
        (PropValue::Unit(u1), PropValue::Unit(u2)) => {
            Ok(PropValue::Unit(interpolate_unit(prop, *u1, *u2, t)?))
        }
        (PropValue::Color(c1), PropValue::Color(c2)) => {
            Ok(PropValue::Color(interpolate_color(prop, c1, c2, t)?))
        }
        (PropValue::Text(s1), PropValue::Text(s2)) if prop == "points" => {
            if let (Some(p1), Some(p2)) = (parse_point_list(s1), parse_point_list(s2)) {
                let morphed = morph_point_lists(&p1, &p2, t);
                let out = morphed
                    .into_iter()
                    .map(|[x, y]| format!("{x:.2},{y:.2}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                Ok(PropValue::Text(out))
            } else if t < 1.0 {
                Ok(a.clone())
            } else {
                Ok(b.clone())
            }
        }
        (PropValue::Bool(_), PropValue::Bool(_))
        | (PropValue::Text(_), PropValue::Text(_))
        | (PropValue::Anchor(_), PropValue::Anchor(_)) => {
            if t < 1.0 {
                Ok(a.clone())
            } else {
                Ok(b.clone())
            }
        }
        _ => Err(AnimError::IncompatibleInterpolation {
            prop: prop.to_owned(),
            detail: "mismatched property value types".to_owned(),
        }),
    }
}

/// Evaluates a [`KeyframeTrack`] at `(frame, subframe)` for an animation starting at `start_frame`.
///
/// # Errors
/// Returns [`AnimError`] on empty/unsorted tracks, invalid subframe, or incompatible values.
pub fn evaluate_keyframe_track(
    track: &KeyframeTrack,
    kind: PropKind,
    fps: u32,
    start_frame: u64,
    frame: u64,
    subframe: f64,
) -> Result<PropValue, AnimError> {
    if track.keyframes.is_empty() {
        return Err(AnimError::EmptyTrack(track.prop.clone()));
    }
    if !subframe.is_finite() || !(0.0..1.0).contains(&subframe) {
        return Err(AnimError::Time(TimeError::InvalidSubframe(subframe)));
    }

    let mut frames = Vec::with_capacity(track.keyframes.len());
    let mut values = Vec::with_capacity(track.keyframes.len());
    for kf in &track.keyframes {
        let f = start_frame.saturating_add(seconds_to_frames(kf.t, fps)?);
        if let Some(&prev) = frames.last() {
            if f < prev {
                return Err(AnimError::UnsortedKeyframes(track.prop.clone()));
            }
        }
        let val = PropValue::parse(&track.prop, kind, &kf.value)?;
        frames.push(f);
        values.push(val);
    }

    let t_frame = (frame as f64) + subframe;
    if t_frame <= frames[0] as f64 {
        return Ok(values[0].clone());
    }
    let last_idx = frames.len() - 1;
    if t_frame >= frames[last_idx] as f64 {
        return Ok(values[last_idx].clone());
    }

    for i in 0..last_idx {
        let f0 = frames[i] as f64;
        let f1 = frames[i + 1] as f64;
        if t_frame <= f1 {
            if (f1 - f0).abs() < 1e-12 {
                return Ok(values[i + 1].clone());
            }
            let raw_t = ((t_frame - f0) / (f1 - f0)).clamp(0.0, 1.0);
            let ease = match &track.keyframes[i].ease {
                Some(name) => Easing::parse(name)?,
                None => Easing::Linear,
            };
            let eased_t = ease.sample(raw_t);
            return interpolate_prop_value(&track.prop, &values[i], &values[i + 1], eased_t);
        }
    }

    Ok(values[last_idx].clone())
}

fn parse_point_list(raw: &str) -> Option<Vec<[f64; 2]>> {
    let mut pts = Vec::new();
    for tok in raw.split_whitespace() {
        let (xs, ys) = tok.split_once(',')?;
        let x = xs.trim().parse::<f64>().ok()?;
        let y = ys.trim().parse::<f64>().ok()?;
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        pts.push([x, y]);
    }
    if pts.is_empty() {
        None
    } else {
        Some(pts)
    }
}

fn sample_polyline_at(pts: &[[f64; 2]], t: f64) -> [f64; 2] {
    if pts.len() == 1 {
        return pts[0];
    }
    let pos = t.clamp(0.0, 1.0) * ((pts.len() - 1) as f64);
    let i0 = (pos.floor() as usize).min(pts.len() - 2);
    let f = pos - (i0 as f64);
    [
        pts[i0][0] + (pts[i0 + 1][0] - pts[i0][0]) * f,
        pts[i0][1] + (pts[i0 + 1][1] - pts[i0][1]) * f,
    ]
}

fn morph_point_lists(a: &[[f64; 2]], b: &[[f64; 2]], t: f64) -> Vec<[f64; 2]> {
    let n = a.len().max(b.len()).max(2);
    (0..n)
        .map(|i| {
            let u = (i as f64) / ((n - 1) as f64);
            let pa = sample_polyline_at(a, u);
            let pb = sample_polyline_at(b, u);
            [pa[0] + (pb[0] - pa[0]) * t, pa[1] + (pb[1] - pa[1]) * t]
        })
        .collect()
}
