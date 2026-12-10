//! Deterministic time conversion between file seconds and engine integer frames.

use std::fmt;

/// Errors returned by time conversions.
#[derive(Debug, Clone, PartialEq)]
pub enum TimeError {
    /// FPS must be greater than zero.
    InvalidFps(u32),
    /// Seconds value must be finite and non-negative.
    NegativeOrNonFiniteSeconds(f64),
    /// Subframe fraction must be in `0.0..1.0`.
    InvalidSubframe(f64),
}

impl fmt::Display for TimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFps(fps) => write!(f, "invalid fps {fps}: must be > 0"),
            Self::NegativeOrNonFiniteSeconds(s) => {
                write!(f, "invalid time {s}s: must be finite and >= 0")
            }
            Self::InvalidSubframe(sf) => {
                write!(f, "invalid subframe {sf}: must be in 0.0..1.0")
            }
        }
    }
}

impl std::error::Error for TimeError {}

/// Converts seconds to the nearest integer frame at `fps`.
///
/// # Errors
/// Returns [`TimeError`] if `fps == 0` or `seconds` is negative/non-finite.
pub fn seconds_to_frames(seconds: f64, fps: u32) -> Result<u64, TimeError> {
    if fps == 0 {
        return Err(TimeError::InvalidFps(fps));
    }
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(TimeError::NegativeOrNonFiniteSeconds(seconds));
    }
    let frames = (seconds * f64::from(fps)).round();
    Ok(frames.max(0.0) as u64)
}

/// Converts an integer frame count to seconds at `fps`.
///
/// # Errors
/// Returns [`TimeError::InvalidFps`] if `fps == 0`.
pub fn frames_to_seconds(frames: u64, fps: u32) -> Result<f64, TimeError> {
    if fps == 0 {
        return Err(TimeError::InvalidFps(fps));
    }
    Ok((frames as f64) / f64::from(fps))
}

/// Frame-exact time span `[start, end)` inside a scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameRange {
    /// Inclusive start frame.
    pub start: u64,
    /// Exclusive end frame.
    pub end: u64,
}

impl FrameRange {
    /// Builds a [`FrameRange`] from `(at, dur)` in seconds at `fps`.
    ///
    /// # Errors
    /// Returns [`TimeError`] if `fps == 0` or either time is negative/non-finite.
    pub fn from_seconds(at: f64, dur: f64, fps: u32) -> Result<Self, TimeError> {
        let start = seconds_to_frames(at, fps)?;
        let len = seconds_to_frames(dur, fps)?;
        Ok(Self {
            start,
            end: start.saturating_add(len),
        })
    }

    /// Computes normalized progress in `0.0..=1.0` at `(frame, subframe)`.
    ///
    /// # Errors
    /// Returns [`TimeError::InvalidSubframe`] if `subframe` is not in `0.0..1.0`.
    pub fn progress(&self, frame: u64, subframe: f64) -> Result<f64, TimeError> {
        if !subframe.is_finite() || !(0.0..1.0).contains(&subframe) {
            return Err(TimeError::InvalidSubframe(subframe));
        }
        let t = (frame as f64) + subframe;
        let s = self.start as f64;
        let e = self.end as f64;
        if t <= s {
            return Ok(0.0);
        }
        if self.end <= self.start || t >= e {
            return Ok(1.0);
        }
        Ok(((t - s) / (e - s)).clamp(0.0, 1.0))
    }
}
