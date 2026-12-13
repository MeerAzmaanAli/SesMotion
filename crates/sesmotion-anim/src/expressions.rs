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

/// Evaluates a single expression string against `ctx` and `linked_values` (`P24-T1`).
///
/// # Errors
/// Returns [`ExprError::InvalidExpr`] if the expression cannot be parsed.
pub fn eval_expr(
    expr: &str,
    ctx: &ExprContext,
    linked_values: &HashMap<String, f64>,
) -> Result<f64, ExprError> {
    let trimmed = expr.trim();
    match trimmed {
        "time" => return Ok(ctx.time),
        "frame" => return Ok(f64::from(ctx.frame)),
        "value" => return Ok(ctx.value),
        "index" => return Ok(ctx.index as f64),
        _ => {}
    }
    if let Some(&v) = linked_values.get(trimmed) {
        return Ok(v);
    }
    if let Ok(num) = trimmed.parse::<f64>() {
        return Ok(num);
    }
    if let Some(inner) = trimmed
        .strip_prefix("wiggle(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 2 {
            let freq = eval_expr(parts[0], ctx, linked_values)?;
            let amp = eval_expr(parts[1], ctx, linked_values)?;
            return Ok(expr_wiggle(ctx, freq, amp));
        }
    }
    if let Some(inner) = trimmed
        .strip_prefix("clamp(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 3 {
            let v = eval_expr(parts[0], ctx, linked_values)?;
            let lo = eval_expr(parts[1], ctx, linked_values)?;
            let hi = eval_expr(parts[2], ctx, linked_values)?;
            return Ok(expr_clamp(v, lo, hi));
        }
    }
    if let Some(inner) = trimmed
        .strip_prefix("linear(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 5 {
            let t = eval_expr(parts[0], ctx, linked_values)?;
            let t0 = eval_expr(parts[1], ctx, linked_values)?;
            let t1 = eval_expr(parts[2], ctx, linked_values)?;
            let v0 = eval_expr(parts[3], ctx, linked_values)?;
            let v1 = eval_expr(parts[4], ctx, linked_values)?;
            return Ok(expr_linear(t, t0, t1, v0, v1));
        }
    }
    if let Some(inner) = trimmed
        .strip_prefix("ease(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 5 {
            let t = eval_expr(parts[0], ctx, linked_values)?;
            let t0 = eval_expr(parts[1], ctx, linked_values)?;
            let t1 = eval_expr(parts[2], ctx, linked_values)?;
            let v0 = eval_expr(parts[3], ctx, linked_values)?;
            let v1 = eval_expr(parts[4], ctx, linked_values)?;
            return Ok(expr_ease(t, t0, t1, v0, v1));
        }
    }
    if let Some(inner) = trimmed
        .strip_prefix("noise(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let x = eval_expr(inner, ctx, linked_values)?;
        return Ok(seeded_noise(ctx.seed, x));
    }
    Err(ExprError::InvalidExpr(format!(
        "unsupported expression: '{trimmed}'"
    )))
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
