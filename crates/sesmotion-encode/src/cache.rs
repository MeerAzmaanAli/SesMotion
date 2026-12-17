//! Scene-level frame cache keyed by content hash.

use crate::pipeline::{
    fnv1a_64, render_sample_scaled, resolve_background, ExportProgress, ExportStats,
};
use crate::{EncodeError, FrameSink};
use indexmap::IndexMap;
use rayon::prelude::*;
use sesmotion_anim::{evaluate_project, total_project_frames, TimelineSample};
use sesmotion_core::{ItemRegistry, Project, Scene};
use sesmotion_render::{FrameBuffer, Renderer, Rgba8};
use std::collections::HashMap;

/// Cache key combining a scene's content hash and its local integer frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SceneCacheKey {
    /// Content hash of the scene, resolution, fps, background, and theme.
    pub scene_hash: u64,
    /// Local frame index within the scene.
    pub local_frame: u64,
}

/// In-memory frame cache keyed by [`SceneCacheKey`].
#[derive(Debug, Default, Clone)]
pub struct FrameCache {
    entries: HashMap<SceneCacheKey, FrameBuffer>,
}

impl FrameCache {
    /// Creates an empty [`FrameCache`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of cached frames.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the cache is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Clears all cached frames.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Looks up a cached frame.
    #[must_use]
    pub fn get(&self, key: &SceneCacheKey) -> Option<&FrameBuffer> {
        self.entries.get(key)
    }

    /// Inserts a rendered frame into the cache.
    pub fn insert(&mut self, key: SceneCacheKey, frame: FrameBuffer) {
        self.entries.insert(key, frame);
    }

    /// Iterates over all cached entries.
    #[must_use]
    pub fn entries(&self) -> &HashMap<SceneCacheKey, FrameBuffer> {
        &self.entries
    }
}

/// Computes a deterministic content hash for `scene` and its render configuration.
///
/// # Errors
/// Returns [`EncodeError::Encode`] if serialization fails.
pub fn scene_content_hash(
    scene: &Scene,
    width: u32,
    height: u32,
    fps: u32,
    bg: Rgba8,
    theme: &IndexMap<String, Rgba8>,
) -> Result<u64, EncodeError> {
    let scene_bytes = serde_json::to_vec(scene).map_err(|e| EncodeError::Encode(e.to_string()))?;
    let mut buf = scene_bytes;
    buf.extend_from_slice(&width.to_le_bytes());
    buf.extend_from_slice(&height.to_le_bytes());
    buf.extend_from_slice(&fps.to_le_bytes());
    buf.extend_from_slice(&[bg.r, bg.g, bg.b, bg.a]);
    for (k, v) in theme {
        buf.extend_from_slice(k.as_bytes());
        buf.extend_from_slice(&[v.r, v.g, v.b, v.a]);
    }
    hash_scene_data_sources(&scene.items, &mut buf);
    Ok(fnv1a_64(&buf))
}

fn hash_scene_data_sources(items: &[sesmotion_core::Item], buf: &mut Vec<u8>) {
    for item in items {
        if let Some(src) = item.props.get("data_src").and_then(|v| v.as_str()) {
            if !src.trim().is_empty() {
                if let Ok(bytes) = std::fs::read(src.trim()) {
                    buf.extend_from_slice(&bytes);
                }
            }
        }
        hash_scene_data_sources(&item.children, buf);
    }
}

/// Exports `project` using `cache` so unchanged scenes are not re-rendered.
///
/// # Errors
/// Returns [`EncodeError`] if evaluation, rendering, or writing fails.
#[allow(clippy::too_many_arguments)]
pub fn export_project_cached(
    project: &Project,
    registry: &ItemRegistry,
    renderer: &(dyn Renderer + Sync),
    theme: &IndexMap<String, Rgba8>,
    sink: &mut dyn FrameSink,
    cache: &mut FrameCache,
    resolution_scale: f64,
    mut progress_cb: Option<&mut dyn FnMut(ExportProgress)>,
) -> Result<ExportStats, EncodeError> {
    if project.canvas.motion_blur.is_some_and(|mb| mb.samples > 1) {
        return crate::pipeline::export_project(
            project,
            registry,
            renderer,
            theme,
            sink,
            resolution_scale,
            progress_cb,
        );
    }
    let scale = resolution_scale.clamp(0.1, 4.0);
    let width = ((f64::from(project.canvas.width) * scale).round() as u32).max(1);
    let height = ((f64::from(project.canvas.height) * scale).round() as u32).max(1);
    let bg = resolve_background(project, theme);
    let total_frames =
        total_project_frames(project).map_err(|e| EncodeError::Encode(e.to_string()))?;

    let mut scene_hashes = HashMap::with_capacity(project.scenes.len());
    for scene in &project.scenes {
        let h = scene_content_hash(scene, width, height, project.canvas.fps, bg, theme)?;
        scene_hashes.insert(scene.id.as_str(), h);
    }

    let chunk_size = (rayon::current_num_threads().max(1) * 4) as u64;
    let mut rendered_frames = 0_u64;
    let mut cache_hits = 0_u64;
    let mut frame_hashes = Vec::with_capacity(total_frames as usize);

    let mut start = 0_u64;
    while start < total_frames {
        let end = (start + chunk_size).min(total_frames);
        let indices: Vec<u64> = (start..end).collect();

        // Evaluate samples and check cache first.
        let mut samples = Vec::with_capacity(indices.len());
        let mut miss_indices = Vec::new();
        for &f in &indices {
            let sample = evaluate_project(project, registry, f, 0.0)
                .map_err(|e| EncodeError::Encode(e.to_string()))?;
            let cached_fb = match &sample {
                TimelineSample::Single(eval) => {
                    let sh = scene_hashes
                        .get(eval.scene_id.as_str())
                        .copied()
                        .unwrap_or(0);
                    let key = SceneCacheKey {
                        scene_hash: sh,
                        local_frame: eval.frame,
                    };
                    cache.get(&key).cloned().map(|fb| (key, fb))
                }
                TimelineSample::Transition { .. } => None,
            };
            if cached_fb.is_none() {
                miss_indices.push(samples.len());
            }
            samples.push((sample, cached_fb));
        }

        // Render only cache misses in parallel.
        let rendered_misses: Vec<(usize, Result<FrameBuffer, EncodeError>)> = miss_indices
            .par_iter()
            .map(|&slot| {
                let res = render_sample_scaled(
                    &samples[slot].0,
                    registry,
                    renderer,
                    project.canvas.width.max(1),
                    project.canvas.height.max(1),
                    width,
                    height,
                    bg,
                    theme,
                    &project.paths,
                );
                (slot, res)
            })
            .collect();

        let mut rendered_map: HashMap<usize, FrameBuffer> =
            HashMap::with_capacity(rendered_misses.len());
        for (slot, res) in rendered_misses {
            rendered_map.insert(slot, res?);
        }

        for (slot, (sample, cached_fb)) in samples.into_iter().enumerate() {
            let fb = if let Some((_, fb)) = cached_fb {
                cache_hits += 1;
                fb
            } else {
                let fb = rendered_map.remove(&slot).ok_or_else(|| {
                    EncodeError::Encode("missing rendered frame from parallel worker".to_owned())
                })?;
                if let TimelineSample::Single(eval) = &sample {
                    let sh = scene_hashes
                        .get(eval.scene_id.as_str())
                        .copied()
                        .unwrap_or(0);
                    cache.insert(
                        SceneCacheKey {
                            scene_hash: sh,
                            local_frame: eval.frame,
                        },
                        fb.clone(),
                    );
                }
                rendered_frames += 1;
                fb
            };

            frame_hashes.push(fnv1a_64(&fb.rgba));
            sink.write_frame(&fb)?;
            if let Some(cb) = progress_cb.as_deref_mut() {
                cb(ExportProgress {
                    frame: start + slot as u64 + 1,
                    total_frames,
                });
            }
        }

        start = end;
    }

    sink.finish()?;
    Ok(ExportStats {
        total_frames,
        rendered_frames,
        cache_hits,
        frame_hashes,
    })
}
