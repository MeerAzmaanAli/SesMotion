//! Easing curves, cubic-bezier solver, and damped spring evaluation.

use std::fmt;

/// Errors returned when parsing an easing specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EasingError {
    /// Unknown easing name or malformed `cubic_bezier(...)`.
    InvalidEasing(String),
}

impl fmt::Display for EasingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEasing(s) => write!(f, "invalid easing '{s}'"),
        }
    }
}

impl std::error::Error for EasingError {}

/// Damped spring parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringParams {
    /// Spring stiffness (`k`, default `180.0`).
    pub stiffness: f64,
    /// Damping coefficient (`c`, default `18.0`).
    pub damping: f64,
    /// Mass (`m`, default `1.0`).
    pub mass: f64,
}

impl Default for SpringParams {
    fn default() -> Self {
        Self {
            stiffness: 180.0,
            damping: 18.0,
            mass: 1.0,
        }
    }
}

/// Supported easing curves in SesMotion v1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Easing {
    /// Constant velocity.
    Linear,
    /// Step/hold (0 until `t >= 1.0`).
    Hold,
    /// Quadratic ease-in.
    InQuad,
    /// Quadratic ease-out.
    OutQuad,
    /// Quadratic ease-in-out.
    InOutQuad,
    /// Cubic ease-in.
    InCubic,
    /// Cubic ease-out.
    OutCubic,
    /// Cubic ease-in-out.
    InOutCubic,
    /// Exponential ease-in.
    InExpo,
    /// Exponential ease-out.
    OutExpo,
    /// Exponential ease-in-out.
    InOutExpo,
    /// Anticipation ease-in.
    InBack,
    /// Overshoot ease-out.
    OutBack,
    /// Custom cubic Bezier curve `(x1, y1, x2, y2)`.
    CubicBezier(f64, f64, f64, f64),
    /// Damped spring curve.
    Spring(SpringParams),
}

impl Easing {
    /// Parses an easing name or `cubic_bezier(x1, y1, x2, y2)`.
    ///
    /// # Errors
    /// Returns [`EasingError::InvalidEasing`] if the string is not recognized.
    pub fn parse(raw: &str) -> Result<Self, EasingError> {
        let s = raw.trim();
        match s {
            "linear" => Ok(Self::Linear),
            "hold" | "step" => Ok(Self::Hold),
            "in_quad" => Ok(Self::InQuad),
            "out_quad" => Ok(Self::OutQuad),
            "in_out_quad" => Ok(Self::InOutQuad),
            "in_cubic" => Ok(Self::InCubic),
            "out_cubic" => Ok(Self::OutCubic),
            "in_out_cubic" => Ok(Self::InOutCubic),
            "in_expo" => Ok(Self::InExpo),
            "out_expo" => Ok(Self::OutExpo),
            "in_out_expo" => Ok(Self::InOutExpo),
            "in_back" => Ok(Self::InBack),
            "out_back" => Ok(Self::OutBack),
            "spring" => Ok(Self::Spring(SpringParams::default())),
            _ => {
                if let Some(inner) = s
                    .strip_prefix("cubic_bezier(")
                    .and_then(|r| r.strip_suffix(')'))
                {
                    let nums: Vec<f64> = inner
                        .split(',')
                        .map(|p| p.trim().parse::<f64>())
                        .collect::<Result<Vec<_>, _>>()
                        .map_err(|_| EasingError::InvalidEasing(s.to_owned()))?;
                    if nums.len() == 4
                        && nums.iter().all(|n| n.is_finite())
                        && (0.0..=1.0).contains(&nums[0])
                        && (0.0..=1.0).contains(&nums[2])
                    {
                        return Ok(Self::CubicBezier(nums[0], nums[1], nums[2], nums[3]));
                    }
                }
                Err(EasingError::InvalidEasing(s.to_owned()))
            }
        }
    }

    /// Evaluates the easing curve at normalized time `t` (clamped to `0.0..=1.0`).
    ///
    /// Every curve is guaranteed to return `0.0` at `t <= 0.0` and `1.0` at `t >= 1.0`.
    #[must_use]
    pub fn sample(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        if t <= 0.0 {
            return 0.0;
        }
        if t >= 1.0 {
            return 1.0;
        }
        match self {
            Self::Linear => t,
            Self::Hold => 0.0,
            Self::InQuad => t * t,
            Self::OutQuad => 1.0 - (1.0 - t) * (1.0 - t),
            Self::InOutQuad => {
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
                }
            }
            Self::InCubic => t * t * t,
            Self::OutCubic => 1.0 - (1.0 - t).powi(3),
            Self::InOutCubic => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
            Self::InExpo => 2.0_f64.powf(10.0 * t - 10.0),
            Self::OutExpo => 1.0 - 2.0_f64.powf(-10.0 * t),
            Self::InOutExpo => {
                if t < 0.5 {
                    2.0_f64.powf(20.0 * t - 10.0) / 2.0
                } else {
                    (2.0 - 2.0_f64.powf(-20.0 * t + 10.0)) / 2.0
                }
            }
            Self::InBack => {
                const C1: f64 = 1.70158;
                const C3: f64 = C1 + 1.0;
                C3 * t * t * t - C1 * t * t
            }
            Self::OutBack => {
                const C1: f64 = 1.70158;
                const C3: f64 = C1 + 1.0;
                1.0 + C3 * (t - 1.0).powi(3) + C1 * (t - 1.0).powi(2)
            }
            Self::CubicBezier(x1, y1, x2, y2) => eval_cubic_bezier(t, x1, y1, x2, y2),
            Self::Spring(params) => eval_spring(t, params),
        }
    }
}

fn eval_cubic_bezier(x: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let sample_x = |u: f64| -> f64 {
        let inv = 1.0 - u;
        3.0 * inv * inv * u * x1 + 3.0 * inv * u * u * x2 + u * u * u
    };
    let sample_y = |u: f64| -> f64 {
        let inv = 1.0 - u;
        3.0 * inv * inv * u * y1 + 3.0 * inv * u * u * y2 + u * u * u
    };

    // Bisection solver on monotonic X(u) in [0, 1].
    let mut lo = 0.0;
    let mut hi = 1.0;
    for _ in 0..24 {
        let mid = (lo + hi) * 0.5;
        if sample_x(mid) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    sample_y((lo + hi) * 0.5)
}

fn eval_spring(t: f64, p: SpringParams) -> f64 {
    let m = p.mass.max(0.01);
    let k = p.stiffness.max(0.1);
    let c = p.damping.max(0.0);
    let omega0 = (k / m).sqrt();
    let zeta = c / (2.0 * (k * m).sqrt());

    let raw = |tau: f64| -> f64 {
        if zeta < 1.0 - 1e-6 {
            let omega_d = omega0 * (1.0 - zeta * zeta).sqrt();
            let decay = (-zeta * omega0 * tau).exp();
            1.0 - decay
                * ((omega_d * tau).cos() + (zeta * omega0 / omega_d) * (omega_d * tau).sin())
        } else if (zeta - 1.0).abs() <= 1e-6 {
            let decay = (-omega0 * tau).exp();
            1.0 - decay * (1.0 + omega0 * tau)
        } else {
            let s = (zeta * zeta - 1.0).sqrt();
            let r1 = -omega0 * (zeta - s);
            let r2 = -omega0 * (zeta + s);
            let c1 = r2 / (r2 - r1);
            let c2 = -r1 / (r2 - r1);
            1.0 - (c1 * (r1 * tau).exp() + c2 * (r2 * tau).exp())
        }
    };

    // Normalize over 1.0 second so t=1 hits 1.0 cleanly.
    let end_val = raw(1.0);
    if end_val.abs() < 1e-9 {
        t
    } else {
        raw(t) / end_val
    }
}
