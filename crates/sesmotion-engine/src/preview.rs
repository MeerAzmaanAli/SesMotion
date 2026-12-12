//! Multi-frame preview, contact sheet generation, and text scene description (`P5-T5`).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use sesmotion_anim::seconds_to_frames;
use sesmotion_core::{ItemRegistry, Project, StructuredError};
use sesmotion_encode::{export_png_file, render_project_frame};
use sesmotion_render::{FrameBuffer, Rgba8, SoftwareRenderer};
use std::path::Path;

/// Description of one previewed frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviewFrameSummary {
    /// Requested timestamp in seconds.
    pub time_s: f64,
    /// Integer frame index.
    pub frame: u64,
    /// Human/agent-readable description of items at this timestamp.
    pub description: String,
}

/// Output of [`render_preview`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviewResult {
    /// Per-frame descriptions.
    pub frames: Vec<PreviewFrameSummary>,
    /// Contact sheet path, if written.
    pub contact_sheet: Option<String>,
}

/// Renders chosen frame times, builds a text description, and optionally writes a contact sheet PNG.
///
/// # Errors
/// Returns [`StructuredError`] on rendering or I/O failure.
pub fn render_preview(
    project: &Project,
    registry: &ItemRegistry,
    theme: &IndexMap<String, Rgba8>,
    times_s: &[f64],
    contact_sheet_path: Option<&Path>,
    preview_width: Option<u32>,
) -> Result<PreviewResult, StructuredError> {
    let target_w = preview_width.unwrap_or(270).max(32);
    let scale = f64::from(target_w) / f64::from(project.canvas.width.max(1));
    let mut rendered_fbs = Vec::with_capacity(times_s.len());
    let mut summaries = Vec::with_capacity(times_s.len());

    for &t in times_s {
        let frame = seconds_to_frames(t.max(0.0), project.canvas.fps).map_err(|e| {
            StructuredError::new(
                "E_INVALID_TIME",
                "preview.times",
                e.to_string(),
                "Provide non-negative finite frame times in seconds.",
            )
        })?;
        let mut fb =
            render_project_frame(project, registry, &SoftwareRenderer, theme, frame, scale)
                .map_err(|e| {
                    StructuredError::new(
                        "E_PREVIEW_FAILED",
                        "preview",
                        e.to_string(),
                        "Check project scenes and item properties.",
                    )
                })?;
        crate::inspect::draw_paths_overlay(&mut fb, project, scale);
        let desc = describe_project_at(project, t);
        summaries.push(PreviewFrameSummary {
            time_s: t,
            frame,
            description: desc,
        });
        rendered_fbs.push(fb);
    }

    let contact_sheet = if let Some(out_path) = contact_sheet_path {
        if !rendered_fbs.is_empty() {
            let sheet = build_contact_sheet(&rendered_fbs);
            export_png_file(&sheet, out_path).map_err(|e| {
                StructuredError::new(
                    "E_IO_WRITE",
                    out_path.display().to_string(),
                    e.to_string(),
                    "Verify the contact sheet output path is writable.",
                )
            })?;
        }
        Some(out_path.display().to_string())
    } else {
        None
    };

    Ok(PreviewResult {
        frames: summaries,
        contact_sheet,
    })
}

fn describe_project_at(project: &Project, time_s: f64) -> String {
    let mut cursor = 0.0_f64;
    for scene in &project.scenes {
        let end = cursor + scene.duration;
        if time_s <= end || scene.id == project.scenes.last().map_or("", |s| s.id.as_str()) {
            let ids: Vec<&str> = scene.items.iter().map(|i| i.id.as_str()).collect();
            return format!(
                "scene '{}' at {:.2}s ({} top-level items: [{}])",
                scene.id,
                time_s,
                ids.len(),
                ids.join(", ")
            );
        }
        cursor = end;
    }
    format!("empty project at {time_s:.2}s")
}

fn build_contact_sheet(frames: &[FrameBuffer]) -> FrameBuffer {
    let tile_w = frames[0].width;
    let tile_h = frames[0].height;
    let cols = (frames.len() as u32).clamp(1, 4);
    let rows = (frames.len() as u32).div_ceil(cols);
    let sheet_w = tile_w * cols;
    let sheet_h = tile_h * rows;
    let mut rgba = vec![0_u8; (sheet_w as usize) * (sheet_h as usize) * 4];

    for (idx, fb) in frames.iter().enumerate() {
        let col = (idx as u32) % cols;
        let row = (idx as u32) / cols;
        let dst_x0 = col * tile_w;
        let dst_y0 = row * tile_h;
        for y in 0..fb.height.min(tile_h) {
            let src_row = (y as usize) * (fb.width as usize) * 4;
            let dst_row = (((dst_y0 + y) as usize) * (sheet_w as usize) + (dst_x0 as usize)) * 4;
            let copy_len = (fb.width.min(tile_w) as usize) * 4;
            rgba[dst_row..dst_row + copy_len]
                .copy_from_slice(&fb.rgba[src_row..src_row + copy_len]);
        }
    }

    FrameBuffer {
        width: sheet_w,
        height: sheet_h,
        rgba,
    }
}
