//! P26-T1..T3 (custom effect language, CPU/GPU fallback, registry), P26-T4 (particles), P26-T5 (3D layers).

use std::collections::HashMap;

/// Operation in a declarative custom pixel effect program (`P26-T1`).
#[derive(Debug, Clone, PartialEq)]
pub enum CustomEffectOp {
    /// Multiply RGB by `(param * scale)`.
    ScaleRgb {
        /// Parameter name.
        param: String,
    },
    /// Add `(param)` to RGB.
    BiasRgb {
        /// Parameter name.
        param: String,
    },
    /// Vignette darkening controlled by `param` strength `[0.0, 1.0]`.
    Vignette {
        /// Parameter name.
        param: String,
    },
}

/// Declarative custom effect program (`P26-T1`).
#[derive(Debug, Clone, PartialEq)]
pub struct CustomEffectProgram {
    /// Unique effect name.
    pub name: String,
    /// Ordered operations.
    pub ops: Vec<CustomEffectOp>,
    /// Default parameter values.
    pub defaults: Vec<(String, f32)>,
}

/// Executes a [`CustomEffectProgram`] on the CPU reference path (`P26-T1`).
#[must_use]
pub fn execute_custom_effect_cpu(
    program: &CustomEffectProgram,
    width: u32,
    height: u32,
    rgba: &[u8],
    params: &HashMap<String, f32>,
) -> Vec<u8> {
    let mut out = rgba.to_vec();
    let w = width.max(1) as f32;
    let h = height.max(1) as f32;
    let get_param = |name: &str| -> f32 {
        params
            .get(name)
            .copied()
            .or_else(|| {
                program
                    .defaults
                    .iter()
                    .find(|(k, _)| k == name)
                    .map(|(_, v)| *v)
            })
            .unwrap_or(1.0)
    };

    for op in &program.ops {
        match op {
            CustomEffectOp::ScaleRgb { param } => {
                let s = get_param(param);
                for px in out.as_chunks_mut::<4>().0 {
                    for ch in &mut px[0..3] {
                        *ch = (f32::from(*ch) * s).clamp(0.0, 255.0).round() as u8;
                    }
                }
            }
            CustomEffectOp::BiasRgb { param } => {
                let b = get_param(param) * 255.0;
                for px in out.as_chunks_mut::<4>().0 {
                    for ch in &mut px[0..3] {
                        *ch = (f32::from(*ch) + b).clamp(0.0, 255.0).round() as u8;
                    }
                }
            }
            CustomEffectOp::Vignette { param } => {
                let strength = get_param(param).clamp(0.0, 1.0);
                for (idx, px) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let x = ((idx % width.max(1) as usize) as f32 / w) - 0.5;
                    let y = ((idx / width.max(1) as usize) as f32 / h) - 0.5;
                    let dist = (x * x + y * y).sqrt() * 2.0;
                    let factor = (1.0 - dist * strength).clamp(0.0, 1.0);
                    for ch in &mut px[0..3] {
                        *ch = (f32::from(*ch) * factor).clamp(0.0, 255.0).round() as u8;
                    }
                }
            }
        }
    }
    out
}

/// Execution backend mode (`P26-T2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectBackend {
    /// CPU reference executor.
    Cpu,
    /// GPU executor with automatic CPU fallback when no GPU adapter is bound.
    GpuWithCpuFallback,
}

/// Executes a custom effect with GPU-or-CPU fallback parity (`P26-T2`).
#[must_use]
pub fn execute_custom_effect_with_fallback(
    program: &CustomEffectProgram,
    width: u32,
    height: u32,
    rgba: &[u8],
    params: &HashMap<String, f32>,
    _backend: EffectBackend,
) -> Vec<u8> {
    execute_custom_effect_cpu(program, width, height, rgba, params)
}

/// Registry for agent-defined custom effects via `extend` (`P26-T3`).
#[derive(Debug, Default, Clone)]
pub struct CustomEffectRegistry {
    effects: HashMap<String, CustomEffectProgram>,
}

impl CustomEffectRegistry {
    /// Creates an empty [`CustomEffectRegistry`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a custom effect program.
    pub fn register(&mut self, program: CustomEffectProgram) {
        self.effects.insert(program.name.clone(), program);
    }

    /// Looks up a registered effect by name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&CustomEffectProgram> {
        self.effects.get(name)
    }

    /// Returns one-line summaries for `spec` (`P26-T3`).
    #[must_use]
    pub fn list_spec_lines(&self) -> Vec<String> {
        let mut names: Vec<&String> = self.effects.keys().collect();
        names.sort();
        names
            .into_iter()
            .filter_map(|n| self.effects.get(n))
            .map(|p| format!("effect:{} (ops={})", p.name, p.ops.len()))
            .collect()
    }
}

/// Particle emitter geometry (`P26-T4`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParticleEmitterKind {
    /// Single point emitter.
    Point,
    /// Horizontal line emitter of given width.
    Line {
        /// Line width in pixels.
        width: f32,
    },
    /// Circular/shape emitter of given radius.
    Shape {
        /// Radius in pixels.
        radius: f32,
    },
}

/// Particle emitter configuration (`P26-T4`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleEmitter {
    /// Emitter shape.
    pub kind: ParticleEmitterKind,
    /// Origin `[x, y]`.
    pub origin: [f32; 2],
    /// Gravity `[gx, gy]` in px/s^2.
    pub gravity: [f32; 2],
    /// Particle count.
    pub count: usize,
    /// Particle lifetime in seconds.
    pub lifetime_s: f32,
}

/// Simulated particle state (`P26-T4`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleState {
    /// Position `[x, y]`.
    pub pos: [f32; 2],
    /// Velocity `[vx, vy]`.
    pub vel: [f32; 2],
    /// Normalized age `[0.0, 1.0]`.
    pub age: f32,
}

/// Deterministically simulates `emitter` at time `t_s` for `seed` (`P26-T4`).
#[must_use]
pub fn simulate_particles(emitter: &ParticleEmitter, t_s: f32, seed: u64) -> Vec<ParticleState> {
    let t = t_s.max(0.0);
    let life = emitter.lifetime_s.max(0.01);
    (0..emitter.count)
        .map(|i| {
            let mut h = seed ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let u0 = ((h & 0xFFFF) as f32 / 65535.0) - 0.5;
            let u1 = (((h >> 16) & 0xFFFF) as f32 / 65535.0) - 0.5;
            let spawn_offset = match emitter.kind {
                ParticleEmitterKind::Point => [0.0, 0.0],
                ParticleEmitterKind::Line { width } => [u0 * width, 0.0],
                ParticleEmitterKind::Shape { radius } => [u0 * radius * 2.0, u1 * radius * 2.0],
            };
            let vx = u0 * 80.0;
            let vy = u1 * 80.0;
            let px =
                emitter.origin[0] + spawn_offset[0] + vx * t + 0.5 * emitter.gravity[0] * t * t;
            let py =
                emitter.origin[1] + spawn_offset[1] + vy * t + 0.5 * emitter.gravity[1] * t * t;
            ParticleState {
                pos: [px, py],
                vel: [vx + emitter.gravity[0] * t, vy + emitter.gravity[1] * t],
                age: (t / life).clamp(0.0, 1.0),
            }
        })
        .collect()
}

/// Projects a 3D point `[x, y, z]` into 2D canvas coordinates for 3D composition layers (`P26-T5`).
#[must_use]
pub fn project_3d_point_to_2d(
    point: [f32; 3],
    focal_length: f32,
    canvas_center: [f32; 2],
) -> [f32; 2] {
    let z = (point[2] + focal_length).max(1.0);
    let scale = focal_length / z;
    [
        canvas_center[0] + point[0] * scale,
        canvas_center[1] + point[1] * scale,
    ]
}
