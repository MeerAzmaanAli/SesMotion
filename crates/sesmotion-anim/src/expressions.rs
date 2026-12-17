//! Expression engine (`P24-T1`), property link dependency graph (`P24-T2`), and nested precomps (`P24-T3`).

use std::collections::{HashMap, HashSet};

/// Error returned by expression evaluation or dependency graph resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExprError {
    /// Cyclic property dependency detected (`E_EXPR_CYCLE`).
    Cycle(String),
    /// Unknown identifier or function in expression.
    InvalidExpr(String),
}

impl std::fmt::Display for ExprError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cycle(msg) => write!(f, "E_EXPR_CYCLE: {msg}"),
            Self::InvalidExpr(msg) => write!(f, "E_EXPR_INVALID: {msg}"),
        }
    }
}

impl std::error::Error for ExprError {}

/// Evaluation context for expressions (`P24-T1`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExprContext {
    /// Current time in seconds.
    pub time: f64,
    /// Current frame index.
    pub frame: u32,
    /// Base property value before expression.
    pub value: f64,
    /// Layer/item index.
    pub index: usize,
    /// Deterministic seed.
    pub seed: u64,
}

/// Deterministic 1D value noise in `[-1.0, 1.0]` (`P24-T1`).
#[must_use]
pub fn seeded_noise(seed: u64, x: f64) -> f64 {
    let xi = x.floor() as i64;
    let xf = x - x.floor();
    let u = xf * xf * (3.0 - 2.0 * xf);
    let hash = |n: i64| -> f64 {
        let mut h = seed ^ (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 31;
        ((h & 0xFFFF) as f64 / 32767.5) - 1.0
    };
    let a = hash(xi);
    let b = hash(xi + 1);
    a + (b - a) * u
}

/// Deterministic `wiggle(freq, amp)` around `ctx.value` (`P24-T1`).
#[must_use]
pub fn expr_wiggle(ctx: &ExprContext, freq_hz: f64, amp: f64) -> f64 {
    let phase = ctx.time * freq_hz.max(0.0) + (ctx.index as f64) * 13.37;
    ctx.value + seeded_noise(ctx.seed, phase) * amp
}

/// Maps `ctx.time` into a looping time within `[0.0, duration_s]` (`P24-T1`).
#[must_use]
pub fn expr_loop(time: f64, duration_s: f64, mode: &str) -> f64 {
    if duration_s <= 0.0 || time <= 0.0 {
        return 0.0;
    }
    let cycle = (time / duration_s).floor();
    let rem = time % duration_s;
    match mode {
        "pingpong" => {
            if (cycle as i64) % 2 == 1 {
                duration_s - rem
            } else {
                rem
            }
        }
        _ => rem,
    }
}

/// Linear remap with clamping (`P24-T1`).
#[must_use]
pub fn expr_linear(t: f64, t_min: f64, t_max: f64, v_min: f64, v_max: f64) -> f64 {
    if (t_max - t_min).abs() < 1e-9 {
        return v_min;
    }
    let u = ((t - t_min) / (t_max - t_min)).clamp(0.0, 1.0);
    v_min + (v_max - v_min) * u
}

/// Smoothstep ease remap (`P24-T1`).
#[must_use]
pub fn expr_ease(t: f64, t_min: f64, t_max: f64, v_min: f64, v_max: f64) -> f64 {
    if (t_max - t_min).abs() < 1e-9 {
        return v_min;
    }
    let u = ((t - t_min) / (t_max - t_min)).clamp(0.0, 1.0);
    let s = u * u * (3.0 - 2.0 * u);
    v_min + (v_max - v_min) * s
}

/// Clamps `v` to `[min, max]` (`P24-T1`).
#[must_use]
pub fn expr_clamp(v: f64, min: f64, max: f64) -> f64 {
    v.clamp(min, max)
}

/// Evaluates a single expression string against `ctx` and `linked_values` (`P24-T1`, `P54`).
///
/// Supports `+`, `-`, `*`, `/`, `%`, unary `-`, parentheses, identifiers (`time`, `frame`, `value`, `index`),
/// linked property references (`item.prop`), and nested function calls (`wiggle`, `clamp`, `linear`, `ease`, `noise`, `sin`, `cos`, `abs`).
///
/// # Errors
/// Returns [`ExprError::InvalidExpr`] if the expression cannot be parsed.
pub fn eval_expr(
    expr: &str,
    ctx: &ExprContext,
    linked_values: &HashMap<String, f64>,
) -> Result<f64, ExprError> {
    let mut parser = ExprParser {
        src: expr.trim(),
        pos: 0,
        ctx,
        linked_values,
    };
    let val = parser.parse_add_sub()?;
    parser.skip_ws();
    if parser.pos != parser.src.len() {
        return Err(ExprError::InvalidExpr(format!(
            "unsupported expression: '{}'",
            expr.trim()
        )));
    }
    Ok(val)
}

struct ExprParser<'a> {
    src: &'a str,
    pos: usize,
    ctx: &'a ExprContext,
    linked_values: &'a HashMap<String, f64>,
}

impl<'a> ExprParser<'a> {
    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.rest().chars().next() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn parse_add_sub(&mut self) -> Result<f64, ExprError> {
        let mut lhs = self.parse_mul_div()?;
        loop {
            self.skip_ws();
            if self.rest().starts_with('+') {
                self.pos += 1;
                lhs += self.parse_mul_div()?;
            } else if self.rest().starts_with('-') {
                self.pos += 1;
                lhs -= self.parse_mul_div()?;
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_mul_div(&mut self) -> Result<f64, ExprError> {
        let mut lhs = self.parse_unary()?;
        loop {
            self.skip_ws();
            if self.rest().starts_with('*') {
                self.pos += 1;
                lhs *= self.parse_unary()?;
            } else if self.rest().starts_with('/') {
                self.pos += 1;
                let rhs = self.parse_unary()?;
                lhs = if rhs.abs() < 1e-12 { 0.0 } else { lhs / rhs };
            } else if self.rest().starts_with('%') {
                self.pos += 1;
                let rhs = self.parse_unary()?;
                lhs = if rhs.abs() < 1e-12 { 0.0 } else { lhs % rhs };
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<f64, ExprError> {
        self.skip_ws();
        if self.rest().starts_with('-') {
            self.pos += 1;
            return Ok(-self.parse_unary()?);
        }
        if self.rest().starts_with('+') {
            self.pos += 1;
            return self.parse_unary();
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<f64, ExprError> {
        self.skip_ws();
        if self.rest().starts_with('(') {
            self.pos += 1;
            let v = self.parse_add_sub()?;
            self.skip_ws();
            if !self.rest().starts_with(')') {
                return Err(ExprError::InvalidExpr(format!(
                    "missing ')' in expression: '{}'",
                    self.src
                )));
            }
            self.pos += 1;
            return Ok(v);
        }

        // Number literal
        let start = self.pos;
        let mut has_digit = false;
        let mut has_dot = false;
        for ch in self.rest().chars() {
            if ch.is_ascii_digit() {
                has_digit = true;
                self.pos += 1;
            } else if ch == '.' && !has_dot && has_digit {
                has_dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if has_digit {
            let num_str = &self.src[start..self.pos];
            return num_str
                .parse::<f64>()
                .map_err(|_| ExprError::InvalidExpr(format!("invalid number '{num_str}'")));
        }
        self.pos = start;

        // Identifier or function call (allows dots for `item.prop`)
        let id_start = self.pos;
        for ch in self.rest().chars() {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        let ident = &self.src[id_start..self.pos];
        if ident.is_empty() {
            return Err(ExprError::InvalidExpr(format!(
                "unsupported expression: '{}'",
                self.src
            )));
        }

        self.skip_ws();
        if self.rest().starts_with('(') {
            self.pos += 1;
            let mut args = Vec::new();
            self.skip_ws();
            if !self.rest().starts_with(')') {
                loop {
                    args.push(self.parse_add_sub()?);
                    self.skip_ws();
                    if self.rest().starts_with(',') {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
            }
            self.skip_ws();
            if !self.rest().starts_with(')') {
                return Err(ExprError::InvalidExpr(format!(
                    "missing ')' after {ident}(...)"
                )));
            }
            self.pos += 1;
            return match (ident, args.as_slice()) {
                ("wiggle", [freq, amp]) => Ok(expr_wiggle(self.ctx, *freq, *amp)),
                ("clamp", [v, lo, hi]) => Ok(expr_clamp(*v, *lo, *hi)),
                ("linear", [t, t0, t1, v0, v1]) => Ok(expr_linear(*t, *t0, *t1, *v0, *v1)),
                ("ease", [t, t0, t1, v0, v1]) => Ok(expr_ease(*t, *t0, *t1, *v0, *v1)),
                ("noise", [x]) => Ok(seeded_noise(self.ctx.seed, *x)),
                ("sin", [x]) => Ok(x.sin()),
                ("cos", [x]) => Ok(x.cos()),
                ("abs", [x]) => Ok(x.abs()),
                _ => Err(ExprError::InvalidExpr(format!(
                    "unsupported expression: '{}'",
                    self.src
                ))),
            };
        }

        match ident {
            "time" => Ok(self.ctx.time),
            "frame" => Ok(f64::from(self.ctx.frame)),
            "value" => Ok(self.ctx.value),
            "index" => Ok(self.ctx.index as f64),
            other => self.linked_values.get(other).copied().ok_or_else(|| {
                ExprError::InvalidExpr(format!("unsupported expression: '{other}'"))
            }),
        }
    }
}

/// Property dependency graph with cycle detection (`P24-T2`).
#[derive(Debug, Default, Clone)]
pub struct PropertyLinkGraph {
    deps: HashMap<String, Vec<String>>,
}

impl PropertyLinkGraph {
    /// Creates an empty [`PropertyLinkGraph`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers that `target` depends on `source`.
    pub fn add_link(&mut self, target: impl Into<String>, source: impl Into<String>) {
        self.deps
            .entry(target.into())
            .or_default()
            .push(source.into());
    }

    /// Returns a topological evaluation order, or [`ExprError::Cycle`] (`E_EXPR_CYCLE`) on cycle.
    ///
    /// # Errors
    /// Returns [`ExprError::Cycle`] if any cycle exists.
    pub fn topological_order(&self) -> Result<Vec<String>, ExprError> {
        let mut visiting = HashSet::new();
        let mut visited = HashSet::new();
        let mut order = Vec::new();
        let mut keys: Vec<&String> = self.deps.keys().collect();
        keys.sort();
        for k in keys {
            self.dfs(k, &mut visiting, &mut visited, &mut order)?;
        }
        Ok(order)
    }

    fn dfs(
        &self,
        node: &str,
        visiting: &mut HashSet<String>,
        visited: &mut HashSet<String>,
        order: &mut Vec<String>,
    ) -> Result<(), ExprError> {
        if visited.contains(node) {
            return Ok(());
        }
        if !visiting.insert(node.to_owned()) {
            return Err(ExprError::Cycle(format!("cycle involving '{node}'")));
        }
        if let Some(sources) = self.deps.get(node) {
            for src in sources {
                self.dfs(src, visiting, visited, order)?;
            }
        }
        visiting.remove(node);
        visited.insert(node.to_owned());
        order.push(node.to_owned());
        Ok(())
    }
}

/// Nested precomposition with its own timeline and canvas size (`P24-T3`).
#[derive(Debug, Clone, PartialEq)]
pub struct Precomp {
    /// Precomp identifier.
    pub id: String,
    /// Canvas width in pixels.
    pub width: u32,
    /// Canvas height in pixels.
    pub height: u32,
    /// Precomp frame rate.
    pub fps: u32,
    /// Precomp duration in seconds.
    pub duration_s: f64,
    /// Start offset in parent timeline (seconds).
    pub time_offset_s: f64,
    /// Child nested precomps.
    pub nested: Vec<Precomp>,
}

impl Precomp {
    /// Resolves `parent_time_s` into this precomp's local time, or `None` if outside `[0, duration_s]`.
    #[must_use]
    pub fn resolve_local_time(&self, parent_time_s: f64) -> Option<f64> {
        let local = parent_time_s - self.time_offset_s;
        if local < 0.0 || local > self.duration_s {
            None
        } else {
            Some(local)
        }
    }

    /// Recursively resolves a nested child precomp's local time from the root `parent_time_s`.
    #[must_use]
    pub fn resolve_nested_time(&self, child_id: &str, parent_time_s: f64) -> Option<f64> {
        let local = self.resolve_local_time(parent_time_s)?;
        for child in &self.nested {
            if child.id == child_id {
                return child.resolve_local_time(local);
            }
            if let Some(t) = child.resolve_nested_time(child_id, local) {
                return Some(t);
            }
        }
        None
    }
}

/// Time-remapping keyframe (`P24-T4`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeRemapKey {
    /// Composition time in seconds.
    pub comp_time_s: f64,
    /// Target source time in seconds.
    pub source_time_s: f64,
}

/// Evaluates piecewise-linear time remapping / speed ramps (`P24-T4`).
#[must_use]
pub fn evaluate_time_remap(keys: &[TimeRemapKey], comp_time_s: f64) -> f64 {
    if keys.is_empty() {
        return comp_time_s;
    }
    if comp_time_s <= keys[0].comp_time_s {
        return keys[0].source_time_s;
    }
    for win in keys.windows(2) {
        let a = win[0];
        let b = win[1];
        if comp_time_s <= b.comp_time_s {
            let dt = (b.comp_time_s - a.comp_time_s).max(1e-9);
            let u = ((comp_time_s - a.comp_time_s) / dt).clamp(0.0, 1.0);
            return a.source_time_s + (b.source_time_s - a.source_time_s) * u;
        }
    }
    keys[keys.len() - 1].source_time_s
}

/// 2D transform for null objects and parenting with offset (`P24-T5`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform2D {
    /// X position in pixels.
    pub x: f64,
    /// Y position in pixels.
    pub y: f64,
    /// Rotation in degrees.
    pub rotation_deg: f64,
    /// Horizontal scale factor.
    pub scale_x: f64,
    /// Vertical scale factor.
    pub scale_y: f64,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            rotation_deg: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
        }
    }
}

/// Resolves a child's world transform from a `parent` (e.g. null object) and `child_offset` (`P24-T5`).
#[must_use]
pub fn resolve_parent_transform(parent: &Transform2D, child_offset: &Transform2D) -> Transform2D {
    let rad = parent.rotation_deg.to_radians();
    let cos_r = rad.cos();
    let sin_r = rad.sin();
    let sx = child_offset.x * parent.scale_x;
    let sy = child_offset.y * parent.scale_y;
    Transform2D {
        x: parent.x + (sx * cos_r - sy * sin_r),
        y: parent.y + (sx * sin_r + sy * cos_r),
        rotation_deg: parent.rotation_deg + child_offset.rotation_deg,
        scale_x: parent.scale_x * child_offset.scale_x,
        scale_y: parent.scale_y * child_offset.scale_y,
    }
}

/// Temporal cubic Hermite evaluation with keyframe tangents (`P24-T6`).
#[must_use]
pub fn hermite_temporal_eval(
    t0: f64,
    v0: f64,
    out_slope: f64,
    t1: f64,
    v1: f64,
    in_slope: f64,
    t: f64,
) -> f64 {
    let dt = (t1 - t0).max(1e-9);
    let u = ((t - t0) / dt).clamp(0.0, 1.0);
    let u2 = u * u;
    let u3 = u2 * u;
    let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
    let h10 = u3 - 2.0 * u2 + u;
    let h01 = -2.0 * u3 + 3.0 * u2;
    let h11 = u3 - u2;
    h00 * v0 + h10 * dt * out_slope + h01 * v1 + h11 * dt * in_slope
}

/// Spatial cubic Bezier evaluation for 2D motion paths (`P24-T6`).
#[must_use]
pub fn bezier_spatial_eval(
    p0: [f64; 2],
    c1: [f64; 2],
    c2: [f64; 2],
    p1: [f64; 2],
    u: f64,
) -> [f64; 2] {
    let u = u.clamp(0.0, 1.0);
    let inv = 1.0 - u;
    let w0 = inv * inv * inv;
    let w1 = 3.0 * inv * inv * u;
    let w2 = 3.0 * inv * u * u;
    let w3 = u * u * u;
    [
        w0 * p0[0] + w1 * c1[0] + w2 * c2[0] + w3 * p1[0],
        w0 * p0[1] + w1 * c1[1] + w2 * c2[1] + w3 * p1[1],
    ]
}
