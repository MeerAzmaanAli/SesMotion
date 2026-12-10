//! Simple motion paths (line and cubic Bezier) and loop modes (`P8-T3`).

/// Loop behavior for normalized or unbounded progress `t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopMode {
    /// Clamp to `0.0..=1.0` without repeating.
    #[default]
    Once,
    /// Wrap `t` modulo `1.0`.
    Loop,
    /// Alternate forward (`0 -> 1`) and backward (`1 -> 0`).
    PingPong,
}

/// Maps `t` according to `mode` into `0.0..=1.0`.
#[must_use]
pub fn apply_loop(t: f64, mode: LoopMode) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    match mode {
        LoopMode::Once => t.clamp(0.0, 1.0),
        LoopMode::Loop => {
            let frac = t.fract();
            if frac == 0.0 && t > 0.0 {
                1.0
            } else {
                frac
            }
        }
        LoopMode::PingPong => {
            let cycle = t.rem_euclid(2.0);
            if cycle <= 1.0 {
                cycle
            } else {
                2.0 - cycle
            }
        }
    }
}

/// 2D motion path (`P8-T3`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MotionPath {
    /// Straight line from `start` to `end`.
    Line {
        /// Start `(x, y)`.
        start: (f64, f64),
        /// End `(x, y)`.
        end: (f64, f64),
    },
    /// Cubic Bezier curve with control points `p0`, `p1`, `p2`, `p3`.
    CubicBezier {
        /// Start point.
        p0: (f64, f64),
        /// First control point.
        p1: (f64, f64),
        /// Second control point.
        p2: (f64, f64),
        /// End point.
        p3: (f64, f64),
    },
}

impl MotionPath {
    /// Evaluates the path at `t` clamped to `0.0..=1.0`.
    #[must_use]
    pub fn sample(&self, t: f64) -> (f64, f64) {
        let u = t.clamp(0.0, 1.0);
        match *self {
            Self::Line { start, end } => (
                start.0 + (end.0 - start.0) * u,
                start.1 + (end.1 - start.1) * u,
            ),
            Self::CubicBezier { p0, p1, p2, p3 } => {
                let inv = 1.0 - u;
                let inv2 = inv * inv;
                let u2 = u * u;
                let w0 = inv2 * inv;
                let w1 = 3.0 * inv2 * u;
                let w2 = 3.0 * inv * u2;
                let w3 = u2 * u;
                (
                    w0 * p0.0 + w1 * p1.0 + w2 * p2.0 + w3 * p3.0,
                    w0 * p0.1 + w1 * p1.1 + w2 * p2.1 + w3 * p3.1,
                )
            }
        }
    }

    /// Evaluates the path at `t` with [`LoopMode`] applied.
    #[must_use]
    pub fn sample_looped(&self, t: f64, mode: LoopMode) -> (f64, f64) {
        self.sample(apply_loop(t, mode))
    }
}
