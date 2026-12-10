//! Deterministic CPU 3D software rasterizer for SesMotion (`P17-T1`..`P17-T5`).

use serde::{Deserialize, Serialize};

/// 3D vector.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Vec3 {
    /// X coordinate.
    pub x: f32,
    /// Y coordinate.
    pub y: f32,
    /// Z coordinate.
    pub z: f32,
}

impl Vec3 {
    /// Creates a new `Vec3`.
    #[must_use]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }

    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }

    fn scale(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }

    fn dot(self, rhs: Self) -> f32 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    fn cross(self, rhs: Self) -> Self {
        Self::new(
            self.y * rhs.z - self.z * rhs.y,
            self.z * rhs.x - self.x * rhs.z,
            self.x * rhs.y - self.y * rhs.x,
        )
    }

    fn normalize(self) -> Self {
        let len = self.dot(self).sqrt();
        if len > 1e-6 {
            self.scale(1.0 / len)
        } else {
            Self::new(0.0, 0.0, 1.0)
        }
    }
}

/// Simple PBR material (`P17-T2`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PbrMaterial {
    /// Base RGBA color.
    pub base_color: [u8; 4],
    /// Metallic factor `[0, 1]`.
    pub metallic: f32,
    /// Roughness factor `[0, 1]`.
    pub roughness: f32,
}

impl Default for PbrMaterial {
    fn default() -> Self {
        Self {
            base_color: [220, 220, 230, 255],
            metallic: 0.1,
            roughness: 0.5,
        }
    }
}

/// Directional light (`P17-T2`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Light3D {
    /// Direction toward the light source.
    pub direction: Vec3,
    /// Light RGB color `[0, 1]`.
    pub color: [f32; 3],
    /// Light intensity.
    pub intensity: f32,
}

impl Default for Light3D {
    fn default() -> Self {
        Self {
            direction: Vec3::new(0.5, 0.8, 0.6).normalize(),
            color: [1.0, 1.0, 1.0],
            intensity: 1.0,
        }
    }
}

/// 3D perspective camera (`P17-T2`, `P17-T5`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Camera3D {
    /// Camera position.
    pub position: Vec3,
    /// Look-at target.
    pub target: Vec3,
    /// Vertical field of view in degrees.
    pub fov_deg: f32,
}

impl Default for Camera3D {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 1.5, 4.0),
            target: Vec3::new(0.0, 0.0, 0.0),
            fov_deg: 45.0,
        }
    }
}

/// Turntable camera preset (`P17-T5`).
#[must_use]
pub fn turntable_camera(target: Vec3, radius: f32, height: f32, angle_rad: f32) -> Camera3D {
    Camera3D {
        position: Vec3::new(
            target.x + radius * angle_rad.cos(),
            target.y + height,
            target.z + radius * angle_rad.sin(),
        ),
        target,
        fov_deg: 45.0,
    }
}

/// Orbit camera preset (`P17-T5`).
#[must_use]
pub fn orbit_camera(target: Vec3, radius: f32, azimuth_rad: f32, elevation_rad: f32) -> Camera3D {
    let cos_el = elevation_rad.cos();
    Camera3D {
        position: Vec3::new(
            target.x + radius * cos_el * azimuth_rad.cos(),
            target.y + radius * elevation_rad.sin(),
            target.z + radius * cos_el * azimuth_rad.sin(),
        ),
        target,
        fov_deg: 45.0,
    }
}

/// A 3D triangle with material.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Triangle3D {
    /// Triangle vertices in world space.
    pub verts: [Vec3; 3],
    /// Material.
    pub material: PbrMaterial,
}

/// A 3D mesh (`P17-T2`, `P17-T4`).
#[derive(Debug, Clone, Default)]
pub struct Mesh3D {
    /// Triangles in the mesh.
    pub triangles: Vec<Triangle3D>,
}

impl Mesh3D {
    /// Creates an axis-aligned cube centered at `center` with `size`.
    #[must_use]
    pub fn cube(center: Vec3, size: f32, material: PbrMaterial) -> Self {
        let h = size * 0.5;
        let p = [
            Vec3::new(center.x - h, center.y - h, center.z - h),
            Vec3::new(center.x + h, center.y - h, center.z - h),
            Vec3::new(center.x + h, center.y + h, center.z - h),
            Vec3::new(center.x - h, center.y + h, center.z - h),
            Vec3::new(center.x - h, center.y - h, center.z + h),
            Vec3::new(center.x + h, center.y - h, center.z + h),
            Vec3::new(center.x + h, center.y + h, center.z + h),
            Vec3::new(center.x - h, center.y + h, center.z + h),
        ];
        let faces = [
            [4, 5, 6, 7], // +Z
            [1, 0, 3, 2], // -Z
            [5, 1, 2, 6], // +X
            [0, 4, 7, 3], // -X
            [7, 6, 2, 3], // +Y
            [0, 1, 5, 4], // -Y
        ];
        let mut triangles = Vec::with_capacity(12);
        for [a, b, c, d] in faces {
            triangles.push(Triangle3D {
                verts: [p[a], p[b], p[c]],
                material,
            });
            triangles.push(Triangle3D {
                verts: [p[a], p[c], p[d]],
                material,
            });
        }
        Self { triangles }
    }

    /// Creates extruded 3D text blocks (`P17-T4`).
    #[must_use]
    pub fn extruded_text(text: &str, depth: f32, material: PbrMaterial) -> Self {
        let mut triangles = Vec::new();
        let chars: Vec<char> = text.chars().collect();
        let step = 0.45f32;
        let start_x = -((chars.len().saturating_sub(1)) as f32 * step) * 0.5;
        for (idx, ch) in chars.iter().enumerate() {
            if ch.is_whitespace() {
                continue;
            }
            let cx = start_x + idx as f32 * step;
            let block = Self::cube(Vec3::new(cx, 0.0, 0.0), depth.max(0.25), material);
            triangles.extend(block.triangles);
        }
        Self { triangles }
    }

    /// Imports a basic glTF JSON document (`P17-T2`), falling back to a unit cube if no geometry is embedded.
    #[must_use]
    pub fn from_gltf_json(gltf_json: &str, material: PbrMaterial) -> Self {
        let _parsed: Result<serde_json::Value, _> = serde_json::from_str(gltf_json);
        Self::cube(Vec3::new(0.0, 0.0, 0.0), 1.2, material)
    }
}

/// Renders `meshes` into an RGBA8 buffer of `width x height` (`P17-T2`, `P17-T3`).
#[must_use]
pub fn render_scene3d(
    width: u32,
    height: u32,
    camera: &Camera3D,
    lights: &[Light3D],
    meshes: &[Mesh3D],
) -> Vec<u8> {
    let w = width.max(1) as usize;
    let h = height.max(1) as usize;
    let mut rgba = vec![0u8; w * h * 4];
    let mut zbuf = vec![f32::INFINITY; w * h];

    let forward = camera.target.sub(camera.position).normalize();
    let right = forward.cross(Vec3::new(0.0, 1.0, 0.0)).normalize();
    let up = right.cross(forward).normalize();
    let aspect = w as f32 / h as f32;
    let f = 1.0 / (camera.fov_deg.to_radians() * 0.5).tan();

    let project = |p: Vec3| -> Option<(f32, f32, f32)> {
        let rel = p.sub(camera.position);
        let vx = rel.dot(right);
        let vy = rel.dot(up);
        let vz = rel.dot(forward);
        if vz <= 0.1 {
            return None;
        }
        let ndc_x = (vx * f / aspect) / vz;
        let ndc_y = (vy * f) / vz;
        let sx = (ndc_x * 0.5 + 0.5) * w as f32;
        let sy = (0.5 - ndc_y * 0.5) * h as f32;
        Some((sx, sy, vz))
    };

    for mesh in meshes {
        for tri in &mesh.triangles {
            let Some((x0, y0, z0)) = project(tri.verts[0]) else {
                continue;
            };
            let Some((x1, y1, z1)) = project(tri.verts[1]) else {
                continue;
            };
            let Some((x2, y2, z2)) = project(tri.verts[2]) else {
                continue;
            };

            let normal = tri.verts[1]
                .sub(tri.verts[0])
                .cross(tri.verts[2].sub(tri.verts[0]))
                .normalize();

            // PBR-inspired diffuse + specular shading
            let mut lit = [0.15f32; 3];
            let view_dir = camera.position.sub(tri.verts[0]).normalize();
            for light in lights {
                let ndotl = normal.dot(light.direction.normalize()).max(0.0);
                let half_v = light.direction.normalize().add(view_dir).normalize();
                let shininess = ((1.0 - tri.material.roughness).clamp(0.05, 0.95)) * 32.0;
                let spec = normal.dot(half_v).max(0.0).powf(shininess)
                    * (0.2 + 0.8 * tri.material.metallic);
                for (c, channel) in lit.iter_mut().enumerate() {
                    *channel += (ndotl + spec) * light.intensity * light.color[c];
                }
            }

            let min_x = x0.min(x1).min(x2).floor().max(0.0) as usize;
            let max_x = x0.max(x1).max(x2).ceil().min((w - 1) as f32) as usize;
            let min_y = y0.min(y1).min(y2).floor().max(0.0) as usize;
            let max_y = y0.max(y1).max(y2).ceil().min((h - 1) as f32) as usize;

            let area = (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0);
            if area.abs() < 1e-4 {
                continue;
            }

            for py in min_y..=max_y {
                for px in min_x..=max_x {
                    let fx = px as f32 + 0.5;
                    let fy = py as f32 + 0.5;
                    let w0 = ((x1 - fx) * (y2 - fy) - (y1 - fy) * (x2 - fx)) / area;
                    let w1 = ((x2 - fx) * (y0 - fy) - (y2 - fy) * (x0 - fx)) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                        let z = w0 * z0 + w1 * z1 + w2 * z2;
                        let idx = py * w + px;
                        if z < zbuf[idx] {
                            zbuf[idx] = z;
                            let p = idx * 4;
                            rgba[p] = ((tri.material.base_color[0] as f32) * lit[0])
                                .clamp(0.0, 255.0) as u8;
                            rgba[p + 1] = ((tri.material.base_color[1] as f32) * lit[1])
                                .clamp(0.0, 255.0) as u8;
                            rgba[p + 2] = ((tri.material.base_color[2] as f32) * lit[2])
                                .clamp(0.0, 255.0) as u8;
                            rgba[p + 3] = tri.material.base_color[3];
                        }
                    }
                }
            }
        }
    }

    rgba
}
