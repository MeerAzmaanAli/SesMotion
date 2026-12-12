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

/// Compiled 2D vector path with arc-length look-up table (`P20-T1`).
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledPath {
    points: Vec<(f64, f64)>,
    cum_len: Vec<f64>,
    total_length: f64,
    closed: bool,
}

impl CompiledPath {
    /// Builds a compiled path from an ordered polyline, computing cumulative arc lengths.
    ///
    /// Returns an error if fewer than 1 point is provided or if any coordinate is non-finite.
    pub fn from_polyline(mut points: Vec<(f64, f64)>, closed: bool) -> Result<Self, String> {
        if points.is_empty() {
            return Err("path must contain at least one point".to_owned());
        }
        for &(x, y) in &points {
            if !x.is_finite() || !y.is_finite() {
                return Err("path contains non-finite coordinates".to_owned());
            }
        }
        if closed && points.len() >= 2 {
            if let (Some(&first), Some(&last)) = (points.first(), points.last()) {
                if (first.0 - last.0).abs() > 1e-6 || (first.1 - last.1).abs() > 1e-6 {
                    points.push(first);
                }
            }
        }
        let mut cum_len = Vec::with_capacity(points.len());
        cum_len.push(0.0);
        let mut acc = 0.0;
        for pair in points.windows(2) {
            let dx = pair[1].0 - pair[0].0;
            let dy = pair[1].1 - pair[0].1;
            acc += (dx * dx + dy * dy).sqrt();
            cum_len.push(acc);
        }
        Ok(Self {
            points,
            cum_len,
            total_length: acc,
            closed,
        })
    }

    /// Compiles a [`sesmotion_core::PathAsset`] into a [`CompiledPath`] with arc-length LUT.
    pub fn compile(asset: &sesmotion_core::PathAsset) -> Result<Self, String> {
        use sesmotion_core::PathAsset;
        match asset {
            PathAsset::Bezier { segments, closed } => compile_bezier_segments(segments, *closed),
            PathAsset::Polyline { points, closed } => {
                let pts = points.iter().map(|p| (p[0], p[1])).collect();
                Self::from_polyline(pts, *closed)
            }
            PathAsset::Arc {
                center,
                radius,
                radius_y,
                start_deg,
                end_deg,
            } => compile_arc(
                (center[0], center[1]),
                *radius,
                radius_y.unwrap_or(*radius),
                *start_deg,
                *end_deg,
            ),
            PathAsset::Svg { d } => compile_svg_path_d(d),
            PathAsset::Shape {
                shape,
                origin,
                width,
                height,
                direction,
                cycles,
                rotation_deg,
            } => compile_named_shape(
                *shape,
                (origin[0], origin[1]),
                *width,
                *height,
                *direction,
                *cycles,
                *rotation_deg,
            ),
        }
    }

    /// Total arc length of the compiled path in pixels.
    #[must_use]
    pub fn length(&self) -> f64 {
        self.total_length
    }

    /// Whether the path is closed.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Returns the underlying sampled polyline points.
    #[must_use]
    pub fn points(&self) -> &[(f64, f64)] {
        &self.points
    }

    /// Returns the cumulative arc-length array parallel to [`Self::points`].
    #[must_use]
    pub fn cumulative_lengths(&self) -> &[f64] {
        &self.cum_len
    }

    /// Evaluates the path by normalized index parameter `t` in `0.0..=1.0` (not arc-length).
    #[must_use]
    pub fn sample_raw(&self, t: f64) -> (f64, f64) {
        if self.points.len() <= 1 {
            return self.points.first().copied().unwrap_or((0.0, 0.0));
        }
        let u = t.clamp(0.0, 1.0);
        let max_idx = self.points.len() - 1;
        let scaled = u * (max_idx as f64);
        let idx = (scaled.floor() as usize).min(max_idx);
        if idx >= max_idx {
            return self.points[max_idx];
        }
        let frac = scaled - (idx as f64);
        let a = self.points[idx];
        let b = self.points[idx + 1];
        (a.0 + (b.0 - a.0) * frac, a.1 + (b.1 - a.1) * frac)
    }

    /// Evaluates the path at normalized arc-length `u` in `0.0..=1.0` (constant speed).
    #[must_use]
    pub fn sample_by_arc_length(&self, u: f64) -> (f64, f64) {
        let (pos, _) = self.sample_with_tangent(u);
        pos
    }

    /// Evaluates the path at arc-length `u` with [`LoopMode`] applied.
    #[must_use]
    pub fn sample_by_arc_length_looped(&self, u: f64, mode: LoopMode) -> (f64, f64) {
        self.sample_by_arc_length(apply_loop(u, mode))
    }

    /// Returns the unit tangent vector `(tx, ty)` at normalized arc-length `u` in `0.0..=1.0`.
    #[must_use]
    pub fn tangent_by_arc_length(&self, u: f64) -> (f64, f64) {
        let (_, tan) = self.sample_with_tangent(u);
        tan
    }

    /// Returns the tangent angle in degrees (`atan2(ty, tx).to_degrees()`) at `u`.
    #[must_use]
    pub fn angle_deg_by_arc_length(&self, u: f64) -> f64 {
        let (tx, ty) = self.tangent_by_arc_length(u);
        ty.atan2(tx).to_degrees()
    }

    /// Evaluates both position and unit tangent at normalized arc-length `u` in `0.0..=1.0`.
    #[must_use]
    pub fn sample_with_tangent(&self, u: f64) -> ((f64, f64), (f64, f64)) {
        if self.points.len() <= 1 || self.total_length <= 1e-9 {
            let pt = self.points.first().copied().unwrap_or((0.0, 0.0));
            return (pt, (1.0, 0.0));
        }
        let u_clamped = u.clamp(0.0, 1.0);
        let target_s = u_clamped * self.total_length;

        // Binary search for the segment containing target_s.
        let idx = match self.cum_len.binary_search_by(|s| s.total_cmp(&target_s)) {
            Ok(i) => {
                if i + 1 >= self.points.len() {
                    self.points.len() - 2
                } else {
                    i
                }
            }
            Err(i) => i.saturating_sub(1).min(self.points.len() - 2),
        };

        let s0 = self.cum_len[idx];
        let s1 = self.cum_len[idx + 1];
        let seg_len = s1 - s0;
        let a = self.points[idx];
        let b = self.points[idx + 1];
        let frac = if seg_len > 1e-9 {
            ((target_s - s0) / seg_len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let pos = (a.0 + (b.0 - a.0) * frac, a.1 + (b.1 - a.1) * frac);
        let tangent = segment_tangent(&self.points, idx);
        (pos, tangent)
    }

    /// Samples `count` evenly spaced points by arc length from `u = 0.0..=1.0`.
    #[must_use]
    pub fn sample_evenly(&self, count: usize) -> Vec<(f64, f64)> {
        if count == 0 {
            return Vec::new();
        }
        if count == 1 {
            return vec![self.sample_by_arc_length(0.0)];
        }
        (0..count)
            .map(|i| {
                let u = (i as f64) / ((count - 1) as f64);
                self.sample_by_arc_length(u)
            })
            .collect()
    }

    /// Converts this compiled path back into a [`sesmotion_core::PathAsset::Polyline`].
    #[must_use]
    pub fn to_path_asset(&self) -> sesmotion_core::PathAsset {
        sesmotion_core::PathAsset::Polyline {
            points: self.points.iter().map(|&(x, y)| [x, y]).collect(),
            closed: self.closed,
        }
    }

    /// Returns a new [`CompiledPath`] with point order reversed (`P20-T5`).
    pub fn reverse(&self) -> Result<Self, String> {
        let mut pts = self.points.clone();
        pts.reverse();
        Self::from_polyline(pts, self.closed)
    }

    /// Splits this path at normalized arc-length `u` in `0.0..=1.0` into `(first, second)` (`P20-T5`).
    pub fn split(&self, u: f64) -> Result<(Self, Self), String> {
        if self.points.len() <= 1 || self.total_length <= 1e-9 {
            let pt = self.points.first().copied().unwrap_or((0.0, 0.0));
            return Ok((
                Self::from_polyline(vec![pt], false)?,
                Self::from_polyline(vec![pt], false)?,
            ));
        }
        let target_s = u.clamp(0.0, 1.0) * self.total_length;
        let idx = match self.cum_len.binary_search_by(|s| s.total_cmp(&target_s)) {
            Ok(i) => i.min(self.points.len() - 2),
            Err(i) => i.saturating_sub(1).min(self.points.len() - 2),
        };
        let s0 = self.cum_len[idx];
        let s1 = self.cum_len[idx + 1];
        let seg_len = s1 - s0;
        let frac = if seg_len > 1e-9 {
            ((target_s - s0) / seg_len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let a = self.points[idx];
        let b = self.points[idx + 1];
        let mid = (a.0 + (b.0 - a.0) * frac, a.1 + (b.1 - a.1) * frac);

        let mut left = self.points[..=idx].to_vec();
        if left
            .last()
            .is_none_or(|p| (p.0 - mid.0).abs() > 1e-6 || (p.1 - mid.1).abs() > 1e-6)
        {
            left.push(mid);
        }
        let mut right = vec![mid];
        for &p in &self.points[idx + 1..] {
            if right
                .last()
                .is_none_or(|q| (q.0 - p.0).abs() > 1e-6 || (q.1 - p.1).abs() > 1e-6)
            {
                right.push(p);
            }
        }
        Ok((
            Self::from_polyline(left, false)?,
            Self::from_polyline(right, false)?,
        ))
    }

    /// Offsets the path laterally along its smoothed normal by `distance` pixels (`P20-T5`).
    pub fn offset(&self, distance: f64) -> Result<Self, String> {
        if !distance.is_finite() {
            return Err("offset distance must be finite".to_owned());
        }
        if self.points.len() <= 1 || distance.abs() < 1e-9 {
            return Self::from_polyline(self.points.clone(), self.closed);
        }
        let n = self.points.len();
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let (tx, ty) = if i == 0 {
                segment_tangent(&self.points, 0)
            } else if i + 1 == n {
                segment_tangent(&self.points, n - 2)
            } else {
                let t1 = segment_tangent(&self.points, i - 1);
                let t2 = segment_tangent(&self.points, i);
                let sx = t1.0 + t2.0;
                let sy = t1.1 + t2.1;
                let sl = (sx * sx + sy * sy).sqrt();
                if sl > 1e-9 {
                    (sx / sl, sy / sl)
                } else {
                    t2
                }
            };
            let nx = -ty;
            let ny = tx;
            out.push((
                self.points[i].0 + nx * distance,
                self.points[i].1 + ny * distance,
            ));
        }
        Self::from_polyline(out, self.closed)
    }

    /// Simplifies the path using Ramer-Douglas-Peucker with `tolerance` in pixels (`P20-T5`).
    pub fn simplify(&self, tolerance: f64) -> Result<Self, String> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return Err("simplify tolerance must be finite and >= 0".to_owned());
        }
        if self.points.len() <= 2 {
            return Self::from_polyline(self.points.clone(), self.closed);
        }
        let simplified = rdp_simplify(&self.points, tolerance);
        Self::from_polyline(simplified, self.closed)
    }

    /// Rounds sharp corners using Chaikin subdivision (`iterations` clamped to `1..=5`) (`P20-T5`).
    pub fn smooth_corners(&self, iterations: usize) -> Result<Self, String> {
        if self.points.len() <= 2 {
            return Self::from_polyline(self.points.clone(), self.closed);
        }
        let iters = iterations.clamp(1, 5);
        let mut pts = self.points.clone();
        if self.closed && pts.len() >= 2 {
            if let (Some(&f), Some(&l)) = (pts.first(), pts.last()) {
                if (f.0 - l.0).abs() < 1e-6 && (f.1 - l.1).abs() < 1e-6 {
                    pts.pop();
                }
            }
        }
        for _ in 0..iters {
            if pts.len() < 3 {
                break;
            }
            let mut next = Vec::with_capacity(pts.len() * 2);
            if self.closed {
                for i in 0..pts.len() {
                    let a = pts[i];
                    let b = pts[(i + 1) % pts.len()];
                    next.push((0.75 * a.0 + 0.25 * b.0, 0.75 * a.1 + 0.25 * b.1));
                    next.push((0.25 * a.0 + 0.75 * b.0, 0.25 * a.1 + 0.75 * b.1));
                }
            } else {
                next.push(pts[0]);
                for pair in pts.windows(2) {
                    let a = pair[0];
                    let b = pair[1];
                    next.push((0.75 * a.0 + 0.25 * b.0, 0.75 * a.1 + 0.25 * b.1));
                    next.push((0.25 * a.0 + 0.75 * b.0, 0.25 * a.1 + 0.75 * b.1));
                }
                if let Some(&last) = pts.last() {
                    next.push(last);
                }
            }
            pts = next;
        }
        Self::from_polyline(pts, self.closed)
    }
}

fn rdp_simplify(points: &[(f64, f64)], tolerance: f64) -> Vec<(f64, f64)> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let start = points[0];
    let end = points[points.len() - 1];
    let mut max_dist = 0.0_f64;
    let mut max_idx = 0usize;
    for (i, &p) in points.iter().enumerate().take(points.len() - 1).skip(1) {
        let d = point_line_dist(p, start, end);
        if d > max_dist {
            max_dist = d;
            max_idx = i;
        }
    }
    if max_dist > tolerance {
        let mut left = rdp_simplify(&points[..=max_idx], tolerance);
        let right = rdp_simplify(&points[max_idx..], tolerance);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![start, end]
    }
}

fn point_line_dist(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-12 {
        return ((p.0 - a.0).powi(2) + (p.1 - a.1).powi(2)).sqrt();
    }
    ((dy * p.0 - dx * p.1 + b.0 * a.1 - b.1 * a.0).abs()) / len_sq.sqrt()
}

fn segment_tangent(points: &[(f64, f64)], idx: usize) -> (f64, f64) {
    let mut k = idx;
    while k + 1 < points.len() {
        let dx = points[k + 1].0 - points[k].0;
        let dy = points[k + 1].1 - points[k].1;
        let len = (dx * dx + dy * dy).sqrt();
        if len > 1e-9 {
            return (dx / len, dy / len);
        }
        k += 1;
    }
    let mut back = idx;
    while back > 0 {
        let dx = points[back].0 - points[back - 1].0;
        let dy = points[back].1 - points[back - 1].1;
        let len = (dx * dx + dy * dy).sqrt();
        if len > 1e-9 {
            return (dx / len, dy / len);
        }
        back -= 1;
    }
    (1.0, 0.0)
}

fn eval_cubic(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
    u: f64,
) -> (f64, f64) {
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

fn compile_bezier_segments(
    segments: &[sesmotion_core::BezierSegment],
    closed: bool,
) -> Result<CompiledPath, String> {
    if segments.is_empty() {
        return Err("bezier path must contain at least one segment".to_owned());
    }
    const STEPS_PER_SEG: usize = 32;
    let mut pts = Vec::with_capacity(segments.len() * STEPS_PER_SEG + 1);
    for (idx, seg) in segments.iter().enumerate() {
        let p0 = (seg.p0[0], seg.p0[1]);
        let p1 = (seg.p1[0], seg.p1[1]);
        let p2 = (seg.p2[0], seg.p2[1]);
        let p3 = (seg.p3[0], seg.p3[1]);
        let start_step = usize::from(idx > 0);
        for step in start_step..=STEPS_PER_SEG {
            let u = (step as f64) / (STEPS_PER_SEG as f64);
            pts.push(eval_cubic(p0, p1, p2, p3, u));
        }
    }
    CompiledPath::from_polyline(pts, closed)
}

fn compile_arc(
    center: (f64, f64),
    rx: f64,
    ry: f64,
    start_deg: f64,
    end_deg: f64,
) -> Result<CompiledPath, String> {
    if !rx.is_finite() || !ry.is_finite() || rx < 0.0 || ry < 0.0 {
        return Err("arc radius must be finite and non-negative".to_owned());
    }
    let span = (end_deg - start_deg).abs();
    let steps = ((span / 5.0).ceil() as usize).clamp(16, 256);
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let u = (i as f64) / (steps as f64);
        let rad = (start_deg + (end_deg - start_deg) * u).to_radians();
        pts.push((center.0 + rx * rad.cos(), center.1 + ry * rad.sin()));
    }
    let closed = (span - 360.0).abs() < 1e-4;
    CompiledPath::from_polyline(pts, closed)
}

/// Parses an SVG path `d` string (`M`, `L`, `H`, `V`, `C`, `S`, `Q`, `T`, `A`, `Z`) into a [`CompiledPath`].
fn compile_svg_path_d(d: &str) -> Result<CompiledPath, String> {
    let tokens = tokenize_svg_path(d)?;
    if tokens.is_empty() {
        return Err("SVG path `d` string is empty".to_owned());
    }

    let mut pts: Vec<(f64, f64)> = Vec::new();
    let mut cur = (0.0_f64, 0.0_f64);
    let mut subpath_start = (0.0_f64, 0.0_f64);
    let mut last_cubic_ctrl: Option<(f64, f64)> = None;
    let mut last_quad_ctrl: Option<(f64, f64)> = None;
    let mut closed = false;
    let mut idx = 0usize;
    let mut cmd = ' ';

    while idx < tokens.len() {
        match &tokens[idx] {
            SvgToken::Cmd(c) => {
                cmd = *c;
                idx += 1;
                if cmd == 'Z' || cmd == 'z' {
                    if !pts.is_empty()
                        && ((cur.0 - subpath_start.0).abs() > 1e-6
                            || (cur.1 - subpath_start.1).abs() > 1e-6)
                    {
                        pts.push(subpath_start);
                    }
                    cur = subpath_start;
                    closed = true;
                    last_cubic_ctrl = None;
                    last_quad_ctrl = None;
                }
            }
            SvgToken::Num(_) => {
                if cmd == ' ' {
                    return Err("SVG path `d` must start with a command letter".to_owned());
                }
                match cmd {
                    'M' | 'm' => {
                        let (x, y) = read_pair(&tokens, &mut idx)?;
                        let next = if cmd == 'm' {
                            (cur.0 + x, cur.1 + y)
                        } else {
                            (x, y)
                        };
                        cur = next;
                        subpath_start = next;
                        pts.push(cur);
                        cmd = if cmd == 'm' { 'l' } else { 'L' };
                        last_cubic_ctrl = None;
                        last_quad_ctrl = None;
                    }
                    'L' | 'l' => {
                        let (x, y) = read_pair(&tokens, &mut idx)?;
                        cur = if cmd == 'l' {
                            (cur.0 + x, cur.1 + y)
                        } else {
                            (x, y)
                        };
                        pts.push(cur);
                        last_cubic_ctrl = None;
                        last_quad_ctrl = None;
                    }
                    'H' | 'h' => {
                        let x = read_num(&tokens, &mut idx)?;
                        cur.0 = if cmd == 'h' { cur.0 + x } else { x };
                        pts.push(cur);
                        last_cubic_ctrl = None;
                        last_quad_ctrl = None;
                    }
                    'V' | 'v' => {
                        let y = read_num(&tokens, &mut idx)?;
                        cur.1 = if cmd == 'v' { cur.1 + y } else { y };
                        pts.push(cur);
                        last_cubic_ctrl = None;
                        last_quad_ctrl = None;
                    }
                    'C' | 'c' => {
                        let (x1, y1) = read_pair(&tokens, &mut idx)?;
                        let (x2, y2) = read_pair(&tokens, &mut idx)?;
                        let (x, y) = read_pair(&tokens, &mut idx)?;
                        let (p1, p2, p3) = if cmd == 'c' {
                            (
                                (cur.0 + x1, cur.1 + y1),
                                (cur.0 + x2, cur.1 + y2),
                                (cur.0 + x, cur.1 + y),
                            )
                        } else {
                            ((x1, y1), (x2, y2), (x, y))
                        };
                        append_cubic(&mut pts, cur, p1, p2, p3);
                        cur = p3;
                        last_cubic_ctrl = Some(p2);
                        last_quad_ctrl = None;
                    }
                    'S' | 's' => {
                        let (x2, y2) = read_pair(&tokens, &mut idx)?;
                        let (x, y) = read_pair(&tokens, &mut idx)?;
                        let p1 = match last_cubic_ctrl {
                            Some(ctrl) => (2.0 * cur.0 - ctrl.0, 2.0 * cur.1 - ctrl.1),
                            None => cur,
                        };
                        let (p2, p3) = if cmd == 's' {
                            ((cur.0 + x2, cur.1 + y2), (cur.0 + x, cur.1 + y))
                        } else {
                            ((x2, y2), (x, y))
                        };
                        append_cubic(&mut pts, cur, p1, p2, p3);
                        cur = p3;
                        last_cubic_ctrl = Some(p2);
                        last_quad_ctrl = None;
                    }
                    'Q' | 'q' => {
                        let (x1, y1) = read_pair(&tokens, &mut idx)?;
                        let (x, y) = read_pair(&tokens, &mut idx)?;
                        let (ctrl, end) = if cmd == 'q' {
                            ((cur.0 + x1, cur.1 + y1), (cur.0 + x, cur.1 + y))
                        } else {
                            ((x1, y1), (x, y))
                        };
                        append_quad(&mut pts, cur, ctrl, end);
                        cur = end;
                        last_quad_ctrl = Some(ctrl);
                        last_cubic_ctrl = None;
                    }
                    'T' | 't' => {
                        let (x, y) = read_pair(&tokens, &mut idx)?;
                        let ctrl = match last_quad_ctrl {
                            Some(q) => (2.0 * cur.0 - q.0, 2.0 * cur.1 - q.1),
                            None => cur,
                        };
                        let end = if cmd == 't' {
                            (cur.0 + x, cur.1 + y)
                        } else {
                            (x, y)
                        };
                        append_quad(&mut pts, cur, ctrl, end);
                        cur = end;
                        last_quad_ctrl = Some(ctrl);
                        last_cubic_ctrl = None;
                    }
                    'A' | 'a' => {
                        let rx = read_num(&tokens, &mut idx)?;
                        let ry = read_num(&tokens, &mut idx)?;
                        let x_rot = read_num(&tokens, &mut idx)?;
                        let large_arc = read_num(&tokens, &mut idx)? != 0.0;
                        let sweep = read_num(&tokens, &mut idx)? != 0.0;
                        let (x, y) = read_pair(&tokens, &mut idx)?;
                        let end = if cmd == 'a' {
                            (cur.0 + x, cur.1 + y)
                        } else {
                            (x, y)
                        };
                        append_svg_arc(&mut pts, cur, rx, ry, x_rot, large_arc, sweep, end);
                        cur = end;
                        last_cubic_ctrl = None;
                        last_quad_ctrl = None;
                    }
                    other => {
                        return Err(format!("unsupported SVG path command '{other}'"));
                    }
                }
            }
        }
    }

    CompiledPath::from_polyline(pts, closed)
}

#[derive(Debug)]
enum SvgToken {
    Cmd(char),
    Num(f64),
}

fn tokenize_svg_path(d: &str) -> Result<Vec<SvgToken>, String> {
    let mut tokens = Vec::new();
    let bytes = d.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c.is_ascii_whitespace() || c == ',' {
            i += 1;
            continue;
        }
        if c.is_ascii_alphabetic() {
            tokens.push(SvgToken::Cmd(c));
            i += 1;
            continue;
        }
        let start = i;
        if c == '+' || c == '-' {
            i += 1;
        }
        let mut seen_dot = false;
        let mut seen_exp = false;
        while i < bytes.len() {
            let ch = bytes[i] as char;
            if ch.is_ascii_digit() {
                i += 1;
            } else if ch == '.' && !seen_dot && !seen_exp {
                seen_dot = true;
                i += 1;
            } else if (ch == 'e' || ch == 'E') && !seen_exp {
                seen_exp = true;
                i += 1;
                if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
                    i += 1;
                }
            } else {
                break;
            }
        }
        let slice = &d[start..i];
        let val = slice
            .parse::<f64>()
            .map_err(|e| format!("invalid SVG path number '{slice}': {e}"))?;
        tokens.push(SvgToken::Num(val));
    }
    Ok(tokens)
}

fn read_num(tokens: &[SvgToken], idx: &mut usize) -> Result<f64, String> {
    match tokens.get(*idx) {
        Some(SvgToken::Num(v)) => {
            *idx += 1;
            Ok(*v)
        }
        _ => Err("unexpected end or token while reading SVG path number".to_owned()),
    }
}

fn read_pair(tokens: &[SvgToken], idx: &mut usize) -> Result<(f64, f64), String> {
    let x = read_num(tokens, idx)?;
    let y = read_num(tokens, idx)?;
    Ok((x, y))
}

fn append_cubic(
    pts: &mut Vec<(f64, f64)>,
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
) {
    const STEPS: usize = 24;
    if pts.is_empty() {
        pts.push(p0);
    }
    for s in 1..=STEPS {
        let u = (s as f64) / (STEPS as f64);
        pts.push(eval_cubic(p0, p1, p2, p3, u));
    }
}

fn append_quad(pts: &mut Vec<(f64, f64)>, p0: (f64, f64), p1: (f64, f64), p2: (f64, f64)) {
    const STEPS: usize = 20;
    if pts.is_empty() {
        pts.push(p0);
    }
    for s in 1..=STEPS {
        let u = (s as f64) / (STEPS as f64);
        let inv = 1.0 - u;
        let x = inv * inv * p0.0 + 2.0 * inv * u * p1.0 + u * u * p2.0;
        let y = inv * inv * p0.1 + 2.0 * inv * u * p1.1 + u * u * p2.1;
        pts.push((x, y));
    }
}

#[allow(clippy::too_many_arguments)]
fn append_svg_arc(
    pts: &mut Vec<(f64, f64)>,
    start: (f64, f64),
    rx_in: f64,
    ry_in: f64,
    x_axis_rot_deg: f64,
    large_arc: bool,
    sweep: bool,
    end: (f64, f64),
) {
    if (start.0 - end.0).abs() < 1e-9 && (start.1 - end.1).abs() < 1e-9 {
        return;
    }
    let mut rx = rx_in.abs();
    let mut ry = ry_in.abs();
    if rx < 1e-9 || ry < 1e-9 {
        pts.push(end);
        return;
    }
    let phi = x_axis_rot_deg.to_radians();
    let cos_phi = phi.cos();
    let sin_phi = phi.sin();
    let dx2 = (start.0 - end.0) * 0.5;
    let dy2 = (start.1 - end.1) * 0.5;
    let x1p = cos_phi * dx2 + sin_phi * dy2;
    let y1p = -sin_phi * dx2 + cos_phi * dy2;

    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }

    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let x1p2 = x1p * x1p;
    let y1p2 = y1p * y1p;
    let num = (rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2).max(0.0);
    let den = (rx2 * y1p2 + ry2 * x1p2).max(1e-12);
    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
    let coef = sign * (num / den).sqrt();
    let cxp = coef * ((rx * y1p) / ry);
    let cyp = coef * (-(ry * x1p) / rx);

    let cx = cos_phi * cxp - sin_phi * cyp + (start.0 + end.0) * 0.5;
    let cy = sin_phi * cxp + cos_phi * cyp + (start.1 + end.1) * 0.5;

    let angle_between = |ux: f64, uy: f64, vx: f64, vy: f64| -> f64 {
        let dot = ux * vx + uy * vy;
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy))
            .sqrt()
            .max(1e-12);
        let cos_a = (dot / len).clamp(-1.0, 1.0);
        let a = cos_a.acos();
        if ux * vy - uy * vx < 0.0 {
            -a
        } else {
            a
        }
    };

    let v1x = (x1p - cxp) / rx;
    let v1y = (y1p - cyp) / ry;
    let v2x = (-x1p - cxp) / rx;
    let v2y = (-y1p - cyp) / ry;

    let theta1 = angle_between(1.0, 0.0, v1x, v1y);
    let mut dtheta = angle_between(v1x, v1y, v2x, v2y);
    if !sweep && dtheta > 0.0 {
        dtheta -= std::f64::consts::TAU;
    } else if sweep && dtheta < 0.0 {
        dtheta += std::f64::consts::TAU;
    }

    let steps = ((dtheta.abs().to_degrees() / 5.0).ceil() as usize).clamp(12, 128);
    for i in 1..=steps {
        let t = theta1 + dtheta * ((i as f64) / (steps as f64));
        let ex = rx * t.cos();
        let ey = ry * t.sin();
        let px = cos_phi * ex - sin_phi * ey + cx;
        let py = sin_phi * ex + cos_phi * ey + cy;
        pts.push((px, py));
    }
}

fn compile_named_shape(
    shape: sesmotion_core::NamedPathShape,
    origin: (f64, f64),
    width: f64,
    height: f64,
    direction: f64,
    cycles: f64,
    rotation_deg: f64,
) -> Result<CompiledPath, String> {
    use sesmotion_core::NamedPathShape;
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height < 0.0 {
        return Err("named path shape width must be > 0 and height >= 0".to_owned());
    }
    let dir = if direction < 0.0 { -1.0 } else { 1.0 };
    let cyc = cycles.max(1.0);
    let mut pts = Vec::new();
    let mut closed = false;

    match shape {
        NamedPathShape::Arc => {
            const STEPS: usize = 64;
            let rx = width * 0.5;
            let ry = height;
            for i in 0..=STEPS {
                let u = (i as f64) / (STEPS as f64);
                let angle = std::f64::consts::PI * (1.0 - u);
                let x = origin.0 + rx * angle.cos();
                let y = origin.1 - dir * ry * angle.sin();
                pts.push((x, y));
            }
        }
        NamedPathShape::SCurve => {
            const STEPS: usize = 64;
            let hw = width * 0.5;
            let hh = height * 0.5 * dir;
            let p0 = (origin.0 - hw, origin.1 - hh);
            let p1 = (origin.0, origin.1 - hh);
            let p2 = (origin.0, origin.1 + hh);
            let p3 = (origin.0 + hw, origin.1 + hh);
            for i in 0..=STEPS {
                let u = (i as f64) / (STEPS as f64);
                pts.push(eval_cubic(p0, p1, p2, p3, u));
            }
        }
        NamedPathShape::Loop => {
            const STEPS: usize = 96;
            let rx = width * 0.5;
            let ry = height * 0.5;
            for i in 0..=STEPS {
                let t = dir * std::f64::consts::TAU * (i as f64) / (STEPS as f64);
                let x = origin.0 + rx * t.sin();
                let y = origin.1 + ry * (2.0 * t).sin();
                pts.push((x, y));
            }
            closed = true;
        }
        NamedPathShape::Orbit => {
            const STEPS: usize = 96;
            let rx = width * 0.5;
            let ry = height * 0.5;
            for i in 0..=STEPS {
                let t = dir * std::f64::consts::TAU * (i as f64) / (STEPS as f64);
                pts.push((origin.0 + rx * t.cos(), origin.1 + ry * t.sin()));
            }
            closed = true;
        }
        NamedPathShape::Zigzag => {
            let teeth = (cyc.round() as usize).max(1);
            let total_segs = teeth * 2;
            let start_x = origin.0 - width * 0.5;
            let amp = height * 0.5 * dir;
            for i in 0..=total_segs {
                let u = (i as f64) / (total_segs as f64);
                let x = start_x + width * u;
                let y = if i == 0 || i == total_segs {
                    origin.1
                } else if i % 2 == 1 {
                    origin.1 - amp
                } else {
                    origin.1 + amp
                };
                pts.push((x, y));
            }
        }
        NamedPathShape::Spiral => {
            let steps = ((cyc * 48.0).ceil() as usize).clamp(48, 512);
            let max_rx = width * 0.5;
            let max_ry = height * 0.5;
            for i in 0..=steps {
                let u = (i as f64) / (steps as f64);
                let theta = dir * cyc * std::f64::consts::TAU * u;
                pts.push((
                    origin.0 + max_rx * u * theta.cos(),
                    origin.1 + max_ry * u * theta.sin(),
                ));
            }
        }
        NamedPathShape::Wave => {
            let steps = ((cyc * 32.0).ceil() as usize).clamp(48, 512);
            let start_x = origin.0 - width * 0.5;
            let amp = height * 0.5 * dir;
            for i in 0..=steps {
                let u = (i as f64) / (steps as f64);
                let x = start_x + width * u;
                let y = origin.1 - amp * (cyc * std::f64::consts::TAU * u).sin();
                pts.push((x, y));
            }
        }
    }

    if rotation_deg.abs() > 1e-9 {
        let rad = rotation_deg.to_radians();
        let c = rad.cos();
        let s = rad.sin();
        for p in &mut pts {
            let dx = p.0 - origin.0;
            let dy = p.1 - origin.1;
            p.0 = origin.0 + dx * c - dy * s;
            p.1 = origin.1 + dx * s + dy * c;
        }
    }

    CompiledPath::from_polyline(pts, closed)
}
