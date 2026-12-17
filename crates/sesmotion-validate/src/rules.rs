//! Validation rules and fix hints for SesMotion (`P6-T2`, `P6-T3`, `P6-T4`).

use std::path::Path;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sesmotion_anim::{evaluate_project, seconds_to_frames, CompiledPath};
use sesmotion_core::{Color, Item, ItemRegistry, ItemType, Project, PropValue, Scene, SceneTree};
use sesmotion_layout::{
    layout_text, resolve_tree_layout, BuiltinFont, LayoutBox, RectPx, TextAlign, TextStyle,
};

use crate::config::{RuleId, ValidationConfig, ValidationSeverity};

/// Structured validation issue with machine-readable code, path, message, and fix hint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    /// Issue severity.
    pub severity: ValidationSeverity,
    /// Machine-readable code (`E_*` or `W_*`).
    pub code: String,
    /// Path to offending scene, item, or property.
    pub path: String,
    /// Human-readable description.
    pub message: String,
    /// Actionable fix hint (`P6-T4`).
    pub hint: String,
}

/// Validates a [`Project`] against all enabled rules in `config`.
#[must_use]
pub fn validate_project(
    project: &Project,
    registry: &ItemRegistry,
    config: &ValidationConfig,
    theme_tokens: &IndexMap<String, Color>,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    if project.scenes.is_empty() {
        issues.push(ValidationIssue {
            severity: ValidationSeverity::Error,
            code: "E_NO_SCENES".to_owned(),
            path: "scenes".to_owned(),
            message: "project has no scenes".to_owned(),
            hint: "Add a scene using the `scene_add` command.".to_owned(),
        });
        return issues;
    }

    let canvas_rect = RectPx {
        x: 0.0,
        y: 0.0,
        width: f64::from(project.canvas.width),
        height: f64::from(project.canvas.height),
    };
    let canvas_bg = project
        .canvas
        .background
        .as_deref()
        .and_then(|bg| resolve_color_str(bg, theme_tokens))
        .unwrap_or((15, 17, 23));

    if !matches!(
        project.theme.as_str(),
        "default_dark" | "default_light" | "sample_brand"
    ) {
        issues.push(ValidationIssue {
            severity: ValidationSeverity::Error,
            code: "E_UNKNOWN_THEME".to_owned(),
            path: "theme".to_owned(),
            message: format!("unknown theme '{}'", project.theme),
            hint: "Use one of: default_dark, default_light, sample_brand.".to_owned(),
        });
    }
    if project.canvas.fps == 0 {
        issues.push(ValidationIssue {
            severity: ValidationSeverity::Error,
            code: "E_INVALID_FPS".to_owned(),
            path: "canvas.fps".to_owned(),
            message: "canvas.fps must be > 0".to_owned(),
            hint: "Set canvas.fps to a positive integer such as 30 or 60.".to_owned(),
        });
    }
    for track in &project.audio_tracks {
        for clip in &track.clips {
            if !clip.src.trim().is_empty() && !std::path::Path::new(&clip.src).exists() {
                issues.push(ValidationIssue {
                    severity: ValidationSeverity::Error,
                    code: "E_MISSING_ASSET".to_owned(),
                    path: format!("audio_tracks.{}", track.id),
                    message: format!("missing audio clip '{}'", clip.src),
                    hint: "Provide a valid audio file path.".to_owned(),
                });
            }
        }
    }

    check_timing_and_gaps(project, registry, config, &mut issues);
    check_camera_and_depth(project, canvas_rect, config, &mut issues);
    check_paths(project, canvas_rect, config, &mut issues);
    check_motion_and_rhythm(project, config, &mut issues);
    check_pack_consistency(project, theme_tokens, config, &mut issues);

    for (scene_idx, scene) in project.scenes.iter().enumerate() {
        check_transition_gap(project, scene_idx, scene, config, &mut issues);
        check_missing_assets(scene, config, &mut issues);
        check_scene_layout_and_visuals(
            scene,
            registry,
            canvas_rect,
            canvas_bg,
            config,
            theme_tokens,
            &mut issues,
        );
    }

    issues
}

fn item_has_anim_recursive(item: &Item) -> bool {
    !item.anims.is_empty() || item.children.iter().any(item_has_anim_recursive)
}

#[allow(clippy::too_many_arguments)]
fn push_rule(
    issues: &mut Vec<ValidationIssue>,
    config: &ValidationConfig,
    rule: RuleId,
    default_sev: ValidationSeverity,
    code: &str,
    path: String,
    message: String,
    hint: String,
) {
    if let Some(severity) = config.severity_for(rule, default_sev) {
        issues.push(ValidationIssue {
            severity,
            code: code.to_owned(),
            path,
            message,
            hint,
        });
    }
}

fn check_camera_and_depth(
    project: &Project,
    canvas_rect: RectPx,
    config: &ValidationConfig,
    issues: &mut Vec<ValidationIssue>,
) {
    for scene in &project.scenes {
        let Some(cam) = &scene.camera else {
            continue;
        };
        if let Some(preset) = cam.preset.as_deref() {
            if !preset.is_empty()
                && !matches!(
                    preset,
                    "none" | "drift" | "shake" | "whip_pan" | "slow_push"
                )
            {
                issues.push(ValidationIssue {
                    severity: ValidationSeverity::Error,
                    code: "E_INVALID_PRESET".to_owned(),
                    path: format!("scenes.{}.camera.preset", scene.id),
                    message: format!("unknown camera preset '{preset}'"),
                    hint: "Use drift, shake, whip_pan, slow_push, or none.".to_owned(),
                });
            }
        }
        let cam_zoom = cam.zoom.unwrap_or(1.0).max(0.05);
        let cam_px = cam.pan_x.unwrap_or(0.0);
        let cam_py = cam.pan_y.unwrap_or(0.0);
        let mut prev_z: Option<f64> = None;

        for item in &scene.items {
            let z = item.z.unwrap_or(0.0);
            if let Some(pz) = prev_z {
                if z > pz + 1e-6 {
                    push_rule(
                        issues,
                        config,
                        RuleId::Overlap,
                        ValidationSeverity::Warn,
                        "W_DEPTH_ORDER_CONFLICT",
                        format!("items.{}", item.id),
                        format!(
                            "item '{}' has z={z:.1} behind previous item z={pz:.1} in draw order",
                            item.id
                        ),
                        "Order items back-to-front (descending `z`) so occlusion matches depth."
                            .to_owned(),
                    );
                }
            }
            prev_z = Some(z);

            let depth_scale = (1.0 / (1.0 + z * 0.002)).clamp(0.1, 4.0);
            let raw_x = item
                .props
                .get("x")
                .and_then(|v| v.as_f64())
                .unwrap_or(canvas_rect.width * 0.5);
            let raw_y = item
                .props
                .get("y")
                .and_then(|v| v.as_f64())
                .unwrap_or(canvas_rect.height * 0.5);
            let proj_x = (raw_x - canvas_rect.width * 0.5) * cam_zoom * depth_scale
                + canvas_rect.width * 0.5
                - cam_px * depth_scale;
            let proj_y = (raw_y - canvas_rect.height * 0.5) * cam_zoom * depth_scale
                + canvas_rect.height * 0.5
                - cam_py * depth_scale;
            if proj_x < 0.0
                || proj_x > canvas_rect.width
                || proj_y < 0.0
                || proj_y > canvas_rect.height
            {
                push_rule(
                    issues,
                    config,
                    RuleId::OffCanvas,
                    ValidationSeverity::Warn,
                    "W_OUTSIDE_CAMERA_VIEW",
                    format!("items.{}", item.id),
                    format!(
                        "item '{}' projects outside the camera view ({proj_x:.0}, {proj_y:.0})",
                        item.id
                    ),
                    "Adjust `pan_x`/`pan_y`/`zoom` on the camera or move the item closer to center."
                        .to_owned(),
                );
            }
        }
    }
}

fn check_timing_and_gaps(
    project: &Project,
    registry: &ItemRegistry,
    config: &ValidationConfig,
    issues: &mut Vec<ValidationIssue>,
) {
    for scene in &project.scenes {
        if scene.duration <= 0.0 {
            push_rule(
                issues,
                config,
                RuleId::TimelineGap,
                ValidationSeverity::Error,
                "E_INVALID_SCENE_DURATION",
                format!("scenes.{}.duration", scene.id),
                format!(
                    "scene '{}' has non-positive duration {}s",
                    scene.id, scene.duration
                ),
                format!(
                    "Set duration on scene '{}' to a positive value (e.g. 2.0).",
                    scene.id
                ),
            );
            continue;
        }

        let frames = seconds_to_frames(scene.duration, project.canvas.fps).unwrap_or(1);
        let has_dynamic = scene.camera.as_ref().is_some_and(|c| !c.anims.is_empty())
            || scene_has_dynamic_items(&scene.items);
        let check_frames: Vec<u64> = if has_dynamic {
            vec![0, frames.saturating_sub(1)]
        } else {
            vec![0]
        };
        for f in check_frames {
            if let Err(err) = evaluate_project(project, registry, f, 0.0) {
                let msg = err.to_string();
                let (code, hint) = if msg.starts_with("unknown property") {
                    (
                        "E_UNKNOWN_PROP",
                        "Check supported properties for this item type via `spec --tier 2`."
                            .to_owned(),
                    )
                } else if msg.contains("invalid easing") {
                    (
                        "E_INVALID_EASING",
                        "Use a valid easing name (e.g. linear, out_cubic, out_back, spring, hold)."
                            .to_owned(),
                    )
                } else if msg.contains("invalid color") {
                    (
                        "E_INVALID_COLOR",
                        "Use #RRGGBB, #RRGGBBAA, or a valid $token.".to_owned(),
                    )
                } else if msg.contains("unknown preset") {
                    (
                        "E_INVALID_PRESET",
                        "Use a built-in preset name from `spec --tier 1`.".to_owned(),
                    )
                } else if msg.contains("invalid fps") {
                    (
                        "E_INVALID_FPS",
                        "Set canvas.fps to a positive integer.".to_owned(),
                    )
                } else if msg.contains("expected positive") || msg.contains("ik_l") {
                    (
                        "E_INVALID_VALUE",
                        "Use a positive finite number for ik_l1/ik_l2 and valid prop values."
                            .to_owned(),
                    )
                } else if msg.contains("E_EXPR_CYCLE") {
                    (
                        "E_EXPR_CYCLE",
                        "Remove cyclic property links or expressions between items.".to_owned(),
                    )
                } else if msg.contains("unsupported expression") {
                    (
                        "E_EXPR_INVALID",
                        "Use supported expression functions: wiggle, linear, ease, clamp, noise."
                            .to_owned(),
                    )
                } else {
                    (
                        "E_TIME_OUT_OF_SCENE",
                        format!(
                            "Adjust animation `at`/`dur` to stay within 0..={:.2}s or increase scene `{}` duration.",
                            scene.duration, scene.id
                        ),
                    )
                };
                push_rule(
                    issues,
                    config,
                    RuleId::TimeOutOfScene,
                    ValidationSeverity::Error,
                    code,
                    format!("scenes.{}", scene.id),
                    msg,
                    hint,
                );
                break;
            }
        }

        let mut anim_starts = Vec::new();
        let mut anim_ends = Vec::new();
        let mut has_static_item = false;
        collect_scene_timing(
            &scene.items,
            &mut anim_starts,
            &mut anim_ends,
            &mut has_static_item,
        );

        if !has_static_item && !anim_starts.is_empty() {
            let min_start = anim_starts.iter().copied().fold(f64::INFINITY, f64::min);
            let max_end = anim_ends.iter().copied().fold(0.0_f64, f64::max);
            if min_start > config.max_timeline_gap_s {
                push_rule(
                    issues,
                    config,
                    RuleId::TimelineGap,
                    ValidationSeverity::Warn,
                    "W_TIMELINE_GAP",
                    format!("scenes.{}", scene.id),
                    format!(
                        "scene '{}' has a {:.2}s empty gap before its first animation",
                        scene.id, min_start
                    ),
                    format!(
                        "Start an item or animation earlier (e.g. `at: 0.0`) in scene '{}'.",
                        scene.id
                    ),
                );
            } else if scene.duration - max_end > config.max_timeline_gap_s {
                push_rule(
                    issues,
                    config,
                    RuleId::TimelineGap,
                    ValidationSeverity::Warn,
                    "W_TIMELINE_GAP",
                    format!("scenes.{}", scene.id),
                    format!(
                        "scene '{}' has {:.2}s of trailing time after its last animation",
                        scene.id,
                        scene.duration - max_end
                    ),
                    format!(
                        "Shorten scene '{}' duration to {:.2}s or add a closing animation.",
                        scene.id, max_end
                    ),
                );
            }
        }
    }
}

fn scene_has_dynamic_items(items: &[Item]) -> bool {
    items.iter().any(|item| {
        !item.anims.is_empty()
            || item
                .props
                .keys()
                .any(|k| k.starts_with("expr_") || k == "link")
            || scene_has_dynamic_items(&item.children)
    })
}

fn collect_scene_timing(
    items: &[Item],
    starts: &mut Vec<f64>,
    ends: &mut Vec<f64>,
    has_static: &mut bool,
) {
    for item in items {
        if item.item_type != ItemType::Group && item.anims.is_empty() {
            *has_static = true;
        }
        for anim in &item.anims {
            let start = match &anim.at {
                Some(sesmotion_core::TimingOffset::Seconds(s)) => *s,
                _ => 0.0,
            };
            let dur = anim.dur.unwrap_or(0.4);
            starts.push(start.max(0.0));
            ends.push((start + dur).max(0.0));
        }
        collect_scene_timing(&item.children, starts, ends, has_static);
    }
}

fn check_transition_gap(
    project: &Project,
    scene_idx: usize,
    scene: &Scene,
    config: &ValidationConfig,
    issues: &mut Vec<ValidationIssue>,
) {
    let Some(tr) = &scene.transition else {
        return;
    };
    let tr_dur = tr.dur.unwrap_or(0.5);
    if let Some(next_scene) = project.scenes.get(scene_idx + 1) {
        if tr_dur > scene.duration || tr_dur > next_scene.duration {
            push_rule(
                issues,
                config,
                RuleId::TimelineGap,
                ValidationSeverity::Warn,
                "W_TRANSITION_TOO_LONG",
                format!("scenes.{}.transition.dur", scene.id),
                format!(
                    "transition duration ({:.2}s) exceeds adjacent scene duration ({:.2}s / {:.2}s)",
                    tr_dur, scene.duration, next_scene.duration
                ),
                format!(
                    "Reduce transition `dur` below {:.2}s.",
                    scene.duration.min(next_scene.duration)
                ),
            );
        }
    }
}

fn check_missing_assets(
    scene: &Scene,
    config: &ValidationConfig,
    issues: &mut Vec<ValidationIssue>,
) {
    check_item_assets(&scene.items, config, issues);
}

fn check_item_assets(items: &[Item], config: &ValidationConfig, issues: &mut Vec<ValidationIssue>) {
    for item in items {
        if matches!(item.item_type, ItemType::Image | ItemType::Svg) {
            if let Some(src) = item.props.get("src").and_then(Value::as_str) {
                let trimmed = src.trim();
                let is_inline = trimmed.starts_with("<svg") || trimmed.starts_with("data:");
                if !trimmed.is_empty() && !is_inline && !Path::new(trimmed).exists() {
                    push_rule(
                        issues,
                        config,
                        RuleId::MissingAsset,
                        ValidationSeverity::Error,
                        "E_MISSING_ASSET",
                        format!("items.{}.props.src", item.id),
                        format!(
                            "asset file '{}' for item '{}' does not exist",
                            trimmed, item.id
                        ),
                        format!(
                            "Provide a valid file path for items.{}.props.src or embed inline SVG.",
                            item.id
                        ),
                    );
                } else if item.item_type == ItemType::Svg && !trimmed.is_empty() {
                    let svg_xml = if is_inline {
                        trimmed.to_owned()
                    } else {
                        std::fs::read_to_string(trimmed).unwrap_or_default()
                    };
                    if svg_xml.contains("<pattern") {
                        issues.push(ValidationIssue {
                            severity: ValidationSeverity::Warn,
                            code: "W_FALLBACK_RASTER".to_owned(),
                            path: format!("items.{}.props.src", item.id),
                            message: "SVG <pattern> is not natively supported and falls back"
                                .to_owned(),
                            hint: "Flatten SVG patterns or bake to PNG.".to_owned(),
                        });
                    }
                    if svg_xml.contains("<filter") && !svg_xml.contains("<feGaussianBlur") {
                        issues.push(ValidationIssue {
                            severity: ValidationSeverity::Warn,
                            code: "W_FALLBACK_RASTER".to_owned(),
                            path: format!("items.{}.props.src", item.id),
                            message: "SVG <filter> primitives outside feGaussianBlur fall back".to_owned(),
                            hint: "Use item-level shadow/glow/blur props or bake filter effects to PNG.".to_owned(),
                        });
                    }
                    if svg_xml.contains("<mask") {
                        issues.push(ValidationIssue {
                            severity: ValidationSeverity::Warn,
                            code: "W_FALLBACK_RASTER".to_owned(),
                            path: format!("items.{}.props.src", item.id),
                            message: "SVG <mask> is not natively supported and falls back"
                                .to_owned(),
                            hint: "Use item mask_path or <clipPath> instead of <mask>.".to_owned(),
                        });
                    }
                }
            }
        }
        check_item_assets(&item.children, config, issues);
    }
}

fn check_scene_layout_and_visuals(
    scene: &Scene,
    registry: &ItemRegistry,
    canvas_rect: RectPx,
    canvas_bg: (u8, u8, u8),
    config: &ValidationConfig,
    theme_tokens: &IndexMap<String, Color>,
    issues: &mut Vec<ValidationIssue>,
) {
    let Ok(tree) = SceneTree::from_items(&scene.items) else {
        return;
    };
    let canvas_w = canvas_rect.width.round() as u32;
    let canvas_h = canvas_rect.height.round() as u32;
    let Ok(layout) = resolve_tree_layout(&tree, registry, canvas_w, canvas_h) else {
        return;
    };

    let safe_left = canvas_rect.width * config.safe_zone.left_frac;
    let safe_right = canvas_rect.width * (1.0 - config.safe_zone.right_frac);
    let safe_top = canvas_rect.height * config.safe_zone.top_frac;
    let safe_bottom = canvas_rect.height * (1.0 - config.safe_zone.bottom_frac);

    let mut text_boxes: Vec<(String, RectPx)> = Vec::new();
    let mut bg_rects: Vec<(RectPx, (u8, u8, u8))> = Vec::new();

    for idx in tree.z_order_dfs() {
        let Some(node) = tree.node(idx) else {
            continue;
        };
        let Some(lbox) = layout.get(&node.id) else {
            continue;
        };
        let resolved_props = registry.resolve_props(node.item_type, &node.props).ok();

        if node.item_type == ItemType::Rect {
            if let Some(PropValue::Color(fill)) =
                resolved_props.as_ref().and_then(|p| p.get("fill"))
            {
                if let Some(rgb) = resolve_color(fill, theme_tokens) {
                    bg_rects.push((lbox.rect, rgb));
                }
            }
        }

        if node.item_type == ItemType::Group {
            continue;
        }

        check_off_canvas_and_safe_zone(
            node.id.as_str(),
            node.item_type,
            lbox,
            canvas_rect,
            safe_left,
            safe_right,
            safe_top,
            safe_bottom,
            config,
            issues,
        );

        check_min_size(
            node.id.as_str(),
            node.item_type,
            lbox.rect,
            resolved_props.as_ref(),
            config,
            issues,
        );

        if node.item_type == ItemType::Text {
            check_text_overflow_and_contrast(
                node.id.as_str(),
                &node.props,
                resolved_props.as_ref(),
                lbox.rect,
                canvas_rect,
                canvas_bg,
                &bg_rects,
                theme_tokens,
                config,
                issues,
            );
            text_boxes.push((node.id.clone(), lbox.rect));
        }
    }

    check_text_overlaps(&text_boxes, config, issues);
}

#[allow(clippy::too_many_arguments)]
fn check_off_canvas_and_safe_zone(
    id: &str,
    item_type: ItemType,
    lbox: &LayoutBox,
    canvas: RectPx,
    safe_left: f64,
    safe_right: f64,
    safe_top: f64,
    safe_bottom: f64,
    config: &ValidationConfig,
    issues: &mut Vec<ValidationIssue>,
) {
    let r = lbox.rect;
    let completely_outside = r.x + r.width <= 0.0
        || r.x >= canvas.width
        || r.y + r.height <= 0.0
        || r.y >= canvas.height;
    let partially_outside =
        r.x < 0.0 || r.y < 0.0 || r.x + r.width > canvas.width || r.y + r.height > canvas.height;

    if completely_outside {
        push_rule(
            issues,
            config,
            RuleId::OffCanvas,
            ValidationSeverity::Error,
            "E_OFF_CANVAS",
            format!("items.{id}"),
            format!(
                "item '{id}' is completely outside the canvas ({:.0}x{:.0})",
                canvas.width, canvas.height
            ),
            format!("Move item '{id}' inside the canvas, e.g. set `x: \"50%\", y: \"50%\"`."),
        );
        return;
    }

    if partially_outside {
        push_rule(
            issues,
            config,
            RuleId::OffCanvas,
            ValidationSeverity::Warn,
            "W_OFF_CANVAS",
            format!("items.{id}"),
            format!("item '{id}' extends past the canvas bounds"),
            format!(
                "Adjust `x`/`y` or `width`/`height` on '{id}' so it stays within 0..{:.0} x 0..{:.0}.",
                canvas.width, canvas.height
            ),
        );
        return;
    }

    let area = r.width * r.height;
    let canvas_area = (canvas.width * canvas.height).max(1.0);
    let is_bg_backdrop = item_type == ItemType::Rect && area >= canvas_area * 0.85;
    if !is_bg_backdrop
        && (r.x < safe_left
            || r.x + r.width > safe_right
            || r.y < safe_top
            || r.y + r.height > safe_bottom)
    {
        push_rule(
            issues,
            config,
            RuleId::SafeZone,
            ValidationSeverity::Warn,
            "W_SAFE_ZONE",
            format!("items.{id}"),
            format!(
                "item '{id}' enters the {:?} platform safe-zone margin",
                config.platform
            ),
            format!(
                "Keep item '{id}' within x={:.0}..{:.0}, y={:.0}..{:.0}.",
                safe_left, safe_right, safe_top, safe_bottom
            ),
        );
    }
}

fn check_min_size(
    id: &str,
    item_type: ItemType,
    rect: RectPx,
    resolved: Option<&IndexMap<String, PropValue>>,
    config: &ValidationConfig,
    issues: &mut Vec<ValidationIssue>,
) {
    if item_type == ItemType::Text {
        let size = match resolved.and_then(|p| p.get("size")) {
            Some(PropValue::Number(n)) => *n,
            _ => 48.0,
        };
        if size < config.min_text_size_px {
            push_rule(
                issues,
                config,
                RuleId::MinSize,
                ValidationSeverity::Warn,
                "W_MIN_SIZE",
                format!("items.{id}.props.size"),
                format!(
                    "text '{id}' size {size:.1}px is below minimum {:.1}px",
                    config.min_text_size_px
                ),
                format!(
                    "Increase `size` on '{id}' to at least {:.0}.",
                    config.min_text_size_px
                ),
            );
        }
    } else if item_type == ItemType::Chart {
        let label_size = match resolved.and_then(|m| m.get("label_size")) {
            Some(PropValue::Number(n)) => *n,
            _ => 22.0,
        };
        if label_size < config.min_text_size_px {
            push_rule(
                issues,
                config,
                RuleId::MinSize,
                ValidationSeverity::Warn,
                "W_CHART_UNREADABLE_LABEL",
                format!("items.{id}.props.label_size"),
                format!(
                    "chart '{id}' label_size {label_size:.1}px is below minimum {:.1}px",
                    config.min_text_size_px
                ),
                format!(
                    "Increase `label_size` on '{id}' to at least {:.0}.",
                    config.min_text_size_px
                ),
            );
        }
        let bar_gap = match resolved.and_then(|m| m.get("bar_gap")) {
            Some(PropValue::Number(n)) => *n,
            _ => 16.0,
        };
        if bar_gap < 0.0 {
            push_rule(
                issues,
                config,
                RuleId::Overlap,
                ValidationSeverity::Warn,
                "W_CHART_OVERLAPPING_BARS",
                format!("items.{id}.props.bar_gap"),
                format!(
                    "chart '{id}' has negative bar_gap ({bar_gap:.1}px), causing overlapping bars"
                ),
                "Set `bar_gap` to >= 0 (e.g. 12.0).".to_owned(),
            );
        }
    } else if rect.width < config.min_shape_size_px || rect.height < config.min_shape_size_px {
        push_rule(
            issues,
            config,
            RuleId::MinSize,
            ValidationSeverity::Warn,
            "W_MIN_SIZE",
            format!("items.{id}"),
            format!(
                "item '{id}' size ({:.1}x{:.1}px) is below minimum {:.1}px",
                rect.width, rect.height, config.min_shape_size_px
            ),
            format!(
                "Increase `width` and `height` on '{id}' to at least {:.0}px.",
                config.min_shape_size_px
            ),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn check_text_overflow_and_contrast(
    id: &str,
    raw_props: &IndexMap<String, Value>,
    resolved: Option<&IndexMap<String, PropValue>>,
    rect: RectPx,
    canvas: RectPx,
    canvas_bg: (u8, u8, u8),
    bg_rects: &[(RectPx, (u8, u8, u8))],
    theme_tokens: &IndexMap<String, Color>,
    config: &ValidationConfig,
    issues: &mut Vec<ValidationIssue>,
) {
    let Some(props) = resolved else {
        return;
    };
    let text = match props.get("text") {
        Some(PropValue::Text(t)) => t.as_str(),
        _ => "",
    };
    let size = match props.get("size") {
        Some(PropValue::Number(n)) => *n,
        _ => 48.0,
    };
    let auto_fit = match props.get("auto_fit") {
        Some(PropValue::Bool(b)) => *b,
        _ => false,
    };
    let explicit_width = raw_props.contains_key("width");
    let explicit_height = raw_props.contains_key("height");

    if !text.is_empty() && !auto_fit {
        let max_w = if explicit_width {
            rect.width
        } else {
            canvas.width * (1.0 - config.safe_zone.left_frac - config.safe_zone.right_frac)
        };
        let style = TextStyle {
            size,
            weight: 400,
            letter_spacing: 0.0,
            line_height: 1.2,
            align: TextAlign::Center,
            max_width: max_w.max(1.0),
            max_height: rect.height.max(1.0),
            auto_fit: false,
            min_size: config.min_text_size_px,
            max_size: size,
            highlight: None,
        };
        let laid_out = layout_text(text, &style, &BuiltinFont);
        let max_line_w = laid_out
            .lines
            .iter()
            .map(|l| l.width)
            .fold(0.0_f64, f64::max);

        let overflows_w = max_line_w > max_w + 2.0;
        let overflows_h = explicit_height && laid_out.total_height > rect.height + 2.0;
        if overflows_w || overflows_h {
            push_rule(
                issues,
                config,
                RuleId::Overflow,
                ValidationSeverity::Warn,
                "W_TEXT_OVERFLOW",
                format!("items.{id}"),
                format!(
                    "text '{id}' overflows its bounds ({max_line_w:.0}x{:.0}px vs {max_w:.0}x{:.0}px)",
                    laid_out.total_height, rect.height
                ),
                format!(
                    "Shorten `text`, reduce `size`, widen `width`, or set `auto_fit: true` on '{id}'."
                ),
            );
        }
    }

    if let Some(PropValue::Color(fg)) = props.get("fill") {
        let Some(fg_rgb) = resolve_color(fg, theme_tokens) else {
            return;
        };
        let cx = rect.x + rect.width * 0.5;
        let cy = rect.y + rect.height * 0.5;
        let bg = bg_rects
            .iter()
            .rev()
            .find(|(r, _)| cx >= r.x && cx <= r.x + r.width && cy >= r.y && cy <= r.y + r.height)
            .map_or(canvas_bg, |(_, c)| *c);

        let ratio = wcag_contrast_ratio(fg_rgb, bg);
        let threshold = if size >= 24.0 {
            config.min_contrast_large
        } else {
            config.min_contrast_normal
        };
        if ratio < threshold {
            push_rule(
                issues,
                config,
                RuleId::Contrast,
                ValidationSeverity::Warn,
                "W_LOW_CONTRAST",
                format!("items.{id}.props.fill"),
                format!("text '{id}' contrast ratio {ratio:.2}:1 is below {threshold:.1}:1"),
                format!("Change `fill` on '{id}' to a higher-contrast color such as `$fg`."),
            );
        }
    }
}

fn check_text_overlaps(
    text_boxes: &[(String, RectPx)],
    config: &ValidationConfig,
    issues: &mut Vec<ValidationIssue>,
) {
    for i in 0..text_boxes.len() {
        for j in (i + 1)..text_boxes.len() {
            let (id_a, a) = &text_boxes[i];
            let (id_b, b) = &text_boxes[j];
            let ix0 = a.x.max(b.x);
            let iy0 = a.y.max(b.y);
            let ix1 = (a.x + a.width).min(b.x + b.width);
            let iy1 = (a.y + a.height).min(b.y + b.height);
            if ix1 > ix0 && iy1 > iy0 {
                let inter_area = (ix1 - ix0) * (iy1 - iy0);
                let min_area = (a.width * a.height).min(b.width * b.height).max(1.0);
                if inter_area / min_area > 0.15 {
                    push_rule(
                        issues,
                        config,
                        RuleId::Overlap,
                        ValidationSeverity::Warn,
                        "W_TEXT_OVERLAP",
                        format!("items.{id_b}"),
                        format!("text '{id_b}' overlaps text '{id_a}'"),
                        format!("Adjust `y` (or `x`) on '{id_b}' so it does not overlap '{id_a}'."),
                    );
                }
            }
        }
    }
}

fn resolve_color(color: &Color, tokens: &IndexMap<String, Color>) -> Option<(u8, u8, u8)> {
    match color {
        Color::Rgba { r, g, b, .. } => Some((*r, *g, *b)),
        Color::Token(name) => tokens.get(name).and_then(|c| match c {
            Color::Rgba { r, g, b, .. } => Some((*r, *g, *b)),
            Color::Token(_) => None,
        }),
    }
}

fn resolve_color_str(raw: &str, tokens: &IndexMap<String, Color>) -> Option<(u8, u8, u8)> {
    let parsed = Color::parse_str("color", raw).ok()?;
    resolve_color(&parsed, tokens)
}

fn relative_luminance(rgb: (u8, u8, u8)) -> f64 {
    fn channel(v: u8) -> f64 {
        let s = f64::from(v) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(rgb.0) + 0.7152 * channel(rgb.1) + 0.0722 * channel(rgb.2)
}

fn wcag_contrast_ratio(fg: (u8, u8, u8), bg: (u8, u8, u8)) -> f64 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

/// Path lint rules (`P20-T6`):
/// - `E_PATH_INVALID`: path fails compilation
/// - `E_PATH_NOT_FOUND`: item/camera references an undefined path name
/// - `W_PATH_TOO_SHORT`: path arc length `< 10 px`
/// - `W_PATH_OFF_CANVAS`: all path points lie outside the canvas
/// - `W_PATH_SHARP_CORNER`: adjacent segment turn angle `>= 75°` (causes speed/orientation jumps)
fn check_paths(
    project: &Project,
    canvas_rect: RectPx,
    config: &ValidationConfig,
    issues: &mut Vec<ValidationIssue>,
) {
    // 1. Validate defined paths in project.paths
    const SHARP_COS_THRESHOLD: f64 = 0.2588; // cos(75 deg)
    for (name, asset) in &project.paths {
        let compiled = match CompiledPath::compile(asset) {
            Ok(c) => c,
            Err(err) => {
                push_rule(
                    issues,
                    config,
                    RuleId::PathGeometry,
                    ValidationSeverity::Error,
                    "E_PATH_INVALID",
                    format!("paths.{name}"),
                    format!("path '{name}' is invalid: {err}"),
                    "Provide valid path points, segments, or SVG `d` data.".to_owned(),
                );
                continue;
            }
        };

        if compiled.length() < 10.0 {
            push_rule(
                issues,
                config,
                RuleId::PathGeometry,
                ValidationSeverity::Warn,
                "W_PATH_TOO_SHORT",
                format!("paths.{name}"),
                format!(
                    "path '{name}' is very short ({:.1} px < 10 px)",
                    compiled.length()
                ),
                "Increase path span so motion or stroke reveal is readable.".to_owned(),
            );
        }

        let pts = compiled.points();
        let any_on_canvas = pts.iter().any(|&(x, y)| {
            x >= canvas_rect.x
                && x <= canvas_rect.x + canvas_rect.width
                && y >= canvas_rect.y
                && y <= canvas_rect.y + canvas_rect.height
        });
        if !pts.is_empty() && !any_on_canvas {
            push_rule(
                issues,
                config,
                RuleId::PathGeometry,
                ValidationSeverity::Warn,
                "W_PATH_OFF_CANVAS",
                format!("paths.{name}"),
                format!("path '{name}' lies completely outside the canvas"),
                "Move path coordinates within canvas bounds.".to_owned(),
            );
        }

        let mut max_turn_deg = 0.0_f64;
        for win in pts.windows(3) {
            let dx1 = win[1].0 - win[0].0;
            let dy1 = win[1].1 - win[0].1;
            let l1 = (dx1 * dx1 + dy1 * dy1).sqrt();
            let dx2 = win[2].0 - win[1].0;
            let dy2 = win[2].1 - win[1].1;
            let l2 = (dx2 * dx2 + dy2 * dy2).sqrt();
            if l1 > 1e-6 && l2 > 1e-6 {
                let cos_a = ((dx1 * dx2 + dy1 * dy2) / (l1 * l2)).clamp(-1.0, 1.0);
                if cos_a < SHARP_COS_THRESHOLD {
                    let deg = cos_a.acos().to_degrees();
                    if deg > max_turn_deg {
                        max_turn_deg = deg;
                    }
                }
            }
        }
        if max_turn_deg > 0.0 {
            push_rule(
                issues,
                config,
                RuleId::PathGeometry,
                ValidationSeverity::Warn,
                "W_PATH_SHARP_CORNER",
                format!("paths.{name}"),
                format!(
                    "path '{name}' has a sharp corner ({max_turn_deg:.0} deg) that can cause speed/orientation jumps"
                ),
                "Run `path_op` with `smooth_corners` or use Bezier curves.".to_owned(),
            );
        }
    }

    // 2. Validate path references from scenes, cameras, and items
    for scene in &project.scenes {
        if let Some(cam) = &scene.camera {
            if let Some(ref_name) = cam.path.as_deref() {
                if !ref_name.is_empty() && !project.paths.contains_key(ref_name) {
                    push_rule(
                        issues,
                        config,
                        RuleId::PathGeometry,
                        ValidationSeverity::Error,
                        "E_PATH_NOT_FOUND",
                        format!("scenes.{}.camera.path", scene.id),
                        format!("camera references undefined path '{ref_name}'"),
                        "Define the path via `path_set` or fix the path name.".to_owned(),
                    );
                }
            }
        }
        check_item_path_refs(project, &scene.id, &scene.items, config, issues);
    }
}

fn check_item_path_refs(
    project: &Project,
    scene_id: &str,
    items: &[Item],
    config: &ValidationConfig,
    issues: &mut Vec<ValidationIssue>,
) {
    for item in items {
        for (idx, anim) in item.anims.iter().enumerate() {
            if let Some(fp) = &anim.follow_path {
                if !project.paths.contains_key(&fp.path) {
                    push_rule(
                        issues,
                        config,
                        RuleId::PathGeometry,
                        ValidationSeverity::Error,
                        "E_PATH_NOT_FOUND",
                        format!(
                            "scenes.{scene_id}.items.{}.anims[{idx}].follow_path",
                            item.id
                        ),
                        format!(
                            "item '{}' follow_path references undefined path '{}'",
                            item.id, fp.path
                        ),
                        "Define the path via `path_set` or fix the path name.".to_owned(),
                    );
                }
            }
        }
        for prop_key in ["path", "mask_path"] {
            if let Some(Value::String(ref_name)) = item.props.get(prop_key) {
                if !ref_name.is_empty() && !project.paths.contains_key(ref_name) {
                    push_rule(
                        issues,
                        config,
                        RuleId::PathGeometry,
                        ValidationSeverity::Error,
                        "E_PATH_NOT_FOUND",
                        format!("scenes.{scene_id}.items.{}.{prop_key}", item.id),
                        format!(
                            "item '{}' {prop_key} references undefined path '{ref_name}'",
                            item.id
                        ),
                        "Define the path via `path_set` or fix the path name.".to_owned(),
                    );
                }
            }
        }
        if !item.children.is_empty() {
            check_item_path_refs(project, scene_id, &item.children, config, issues);
        }
    }
}

/// Auto-variety, rhythm, and motion lint rules (`P21-T7`, `P21-T8`).
fn check_motion_and_rhythm(
    project: &Project,
    config: &ValidationConfig,
    issues: &mut Vec<ValidationIssue>,
) {
    use std::collections::HashSet;

    // 1. Transition variety & beat alignment (P21-T7)
    let mut prev_trans: Option<sesmotion_core::TransitionKind> = None;
    let mut distinct_trans: HashSet<String> = HashSet::new();
    let beat_times: Vec<f64> = project
        .markers
        .iter()
        .filter(|m| m.kind.as_deref() == Some("beat"))
        .map(|m| m.at)
        .collect();
    let mut cursor_s = 0.0_f64;

    for scene in &project.scenes {
        if let Some(trans) = &scene.transition {
            if trans.kind != sesmotion_core::TransitionKind::Cut {
                distinct_trans.insert(format!("{:?}", trans.kind));
                if prev_trans == Some(trans.kind) {
                    push_rule(
                        issues,
                        config,
                        RuleId::MotionRhythm,
                        ValidationSeverity::Warn,
                        "W_MOTION_REPEAT_TRANSITION",
                        format!("scenes.{}.transition", scene.id),
                        format!("transition '{:?}' repeats twice in a row", trans.kind),
                        "Alternate transition types across consecutive cuts.".to_owned(),
                    );
                }
            }
            prev_trans = Some(trans.kind);
        } else {
            prev_trans = None;
        }

        cursor_s += scene.duration;
        if !beat_times.is_empty() && scene.duration > 0.0 {
            let nearest = beat_times
                .iter()
                .map(|b| (b - cursor_s).abs())
                .fold(f64::INFINITY, f64::min);
            if nearest > 0.12 {
                push_rule(
                    issues,
                    config,
                    RuleId::MotionRhythm,
                    ValidationSeverity::Info,
                    "W_MOTION_OFF_BEAT_CUT",
                    format!("scenes.{}", scene.id),
                    format!(
                        "scene '{}' ends at {cursor_s:.2}s, {nearest:.2}s away from nearest beat",
                        scene.id
                    ),
                    "Align scene duration to a beat marker.".to_owned(),
                );
            }
        }
    }

    if distinct_trans.len() > 3 {
        push_rule(
            issues,
            config,
            RuleId::MotionRhythm,
            ValidationSeverity::Warn,
            "W_MOTION_TOO_MANY_TRANSITIONS",
            "scenes".to_owned(),
            format!(
                "project uses {} transition types (recommended max 3)",
                distinct_trans.len()
            ),
            "Limit transition variety to at most 3 types per video.".to_owned(),
        );
    }

    if project.scenes.len() >= 3 {
        let first_dur = project.scenes[0].duration;
        if project
            .scenes
            .iter()
            .all(|s| (s.duration - first_dur).abs() < 0.05)
        {
            push_rule(
                issues,
                config,
                RuleId::MotionRhythm,
                ValidationSeverity::Info,
                "W_MOTION_UNIFORM_SHOTS",
                "scenes".to_owned(),
                "all scenes have identical duration; vary shot lengths for rhythm".to_owned(),
                "Mix 1.2-2.5s shots with 0.6s punch-ins.".to_owned(),
            );
        }
    }

    // 2. Per-scene motion lint (P21-T8)
    let mut all_easings: HashSet<String> = HashSet::new();
    let mut anim_count = 0usize;

    for scene in &project.scenes {
        let mut scene_has_anim = false;
        let mut max_anim_end = 0.0_f64;
        let mut text_items_same_start = 0usize;
        let mut first_text_at: Option<f64> = None;

        for item in &scene.items {
            if !item.anims.is_empty() {
                scene_has_anim = true;
            }
            for anim in &item.anims {
                anim_count += 1;
                if let Some(e) = &anim.ease {
                    all_easings.insert(e.clone());
                }
                let at_s = match &anim.at {
                    Some(sesmotion_core::TimingOffset::Seconds(s)) => *s,
                    _ => 0.0,
                };
                let dur_s = anim.dur.unwrap_or(0.5);
                if at_s + dur_s > max_anim_end {
                    max_anim_end = at_s + dur_s;
                }
            }
            if item.item_type == ItemType::Text && !item.anims.is_empty() {
                let at_s = match &item.anims[0].at {
                    Some(sesmotion_core::TimingOffset::Seconds(s)) => *s,
                    _ => 0.0,
                };
                if let Some(prev) = first_text_at {
                    if (at_s - prev).abs() < 0.01 && item.anims[0].stagger.is_none() {
                        text_items_same_start += 1;
                    }
                } else {
                    first_text_at = Some(at_s);
                    text_items_same_start = 1;
                }
            }
            if item_has_anim_recursive(item) {
                scene_has_anim = true;
            }
        }

        if !scene.items.is_empty() && !scene_has_anim {
            push_rule(
                issues,
                config,
                RuleId::MotionRhythm,
                ValidationSeverity::Warn,
                "W_MOTION_NO_ENTRANCE",
                format!("scenes.{}", scene.id),
                format!("scene '{}' has items but no animations", scene.id),
                "Add an entrance motion (e.g. `pop`, `slide`, `stamp`).".to_owned(),
            );
        }

        if !scene.items.is_empty()
            && scene.duration > 1.2
            && !scene_has_anim
            && scene.camera.is_none()
        {
            push_rule(
                issues,
                config,
                RuleId::MotionRhythm,
                ValidationSeverity::Warn,
                "W_MOTION_STATIC_GAP",
                format!("scenes.{}", scene.id),
                format!(
                    "scene '{}' is static for {:.1}s (> 1.0s)",
                    scene.id, scene.duration
                ),
                "Add ambient motion (`bob`, `drift`, `boil`) or `camera_push`.".to_owned(),
            );
        }

        if text_items_same_start >= 3 {
            push_rule(
                issues,
                config,
                RuleId::MotionRhythm,
                ValidationSeverity::Info,
                "W_MOTION_TEXT_NO_STAGGER",
                format!("scenes.{}", scene.id),
                format!("scene '{}' animates {text_items_same_start} text items simultaneously without stagger", scene.id),
                "Stagger text entrances by 0.08-0.15s.".to_owned(),
            );
        }

        if scene_has_anim && scene.duration >= 0.8 && (scene.duration - max_anim_end) < 0.15 {
            push_rule(
                issues,
                config,
                RuleId::MotionRhythm,
                ValidationSeverity::Info,
                "W_MOTION_NO_HOLD",
                format!("scenes.{}", scene.id),
                format!(
                    "scene '{}' ends immediately after its last animation with no hold",
                    scene.id
                ),
                "Leave at least 0.2-0.4s hold at the end of key beats.".to_owned(),
            );
        }
    }

    if anim_count >= 4 && all_easings.len() == 1 {
        push_rule(
            issues,
            config,
            RuleId::MotionRhythm,
            ValidationSeverity::Info,
            "W_MOTION_MONOTONE_EASING",
            "scenes".to_owned(),
            "all animations use the exact same easing curve".to_owned(),
            "Mix easing families or set project `feel`.".to_owned(),
        );
    }
}

struct PackLintSpec {
    min_dur_s: f64,
    max_dur_s: f64,
    max_words_per_shot: usize,
    ban_blue_hues: bool,
    allowed_transitions: &'static [sesmotion_core::schema::TransitionKind],
}

fn pack_lint_spec(pack_id: &str) -> Option<PackLintSpec> {
    use sesmotion_core::schema::TransitionKind;
    match pack_id.trim().trim_start_matches("pack:") {
        "paper_collage" => Some(PackLintSpec {
            min_dur_s: 1.2,
            max_dur_s: 2.5,
            max_words_per_shot: 8,
            ban_blue_hues: true,
            allowed_transitions: &[
                TransitionKind::Cut,
                TransitionKind::MatchCut,
                TransitionKind::WhipPan,
                TransitionKind::PaperSwipe,
                TransitionKind::TearReveal,
                TransitionKind::ZoomThrough,
            ],
        }),
        "kinetic_type" => Some(PackLintSpec {
            min_dur_s: 0.8,
            max_dur_s: 2.2,
            max_words_per_shot: 6,
            ban_blue_hues: false,
            allowed_transitions: &[
                TransitionKind::Cut,
                TransitionKind::MatchCut,
                TransitionKind::WhipPan,
                TransitionKind::FlashCut,
                TransitionKind::Push,
                TransitionKind::ShapeWipe,
            ],
        }),
        "flat_explainer" => Some(PackLintSpec {
            min_dur_s: 1.5,
            max_dur_s: 3.5,
            max_words_per_shot: 10,
            ban_blue_hues: false,
            allowed_transitions: &[
                TransitionKind::Cut,
                TransitionKind::Fade,
                TransitionKind::ZoomThrough,
                TransitionKind::Push,
                TransitionKind::ShapeWipe,
            ],
        }),
        _ => None,
    }
}

fn is_blue_hue_rgb(r: u8, g: u8, b: u8) -> bool {
    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    if max_c.saturating_sub(min_c) < 15 {
        return false;
    }
    b > r.saturating_add(20) && b >= g
}

fn check_pack_consistency(
    project: &Project,
    theme_tokens: &IndexMap<String, sesmotion_core::Color>,
    config: &ValidationConfig,
    issues: &mut Vec<ValidationIssue>,
) {
    let Some(pack_id) = project.pack.as_deref() else {
        return;
    };
    let Some(spec) = pack_lint_spec(pack_id) else {
        push_rule(
            issues,
            config,
            RuleId::PackConsistency,
            ValidationSeverity::Warn,
            "W_PACK_UNKNOWN",
            "project.pack".to_owned(),
            format!("unknown style pack '{pack_id}'"),
            "Use a built-in pack (`pack:paper_collage`, `pack:kinetic_type`, `pack:flat_explainer`).".to_owned(),
        );
        return;
    };

    if spec.ban_blue_hues {
        if let Some(bg) = project.canvas.background.as_deref() {
            if let Some((r, g, b)) = resolve_color_str(bg, theme_tokens) {
                if is_blue_hue_rgb(r, g, b) {
                    push_rule(
                        issues,
                        config,
                        RuleId::PackConsistency,
                        ValidationSeverity::Warn,
                        "W_PACK_BANNED_HUE",
                        "canvas.background".to_owned(),
                        format!(
                            "canvas background '{bg}' violates {pack_id} banned_hues (no blue/navy/teal)"
                        ),
                        "Switch canvas.background to warm kraft, coral, mustard, olive, or ink."
                            .to_owned(),
                    );
                }
            }
        }
    }

    for scene in &project.scenes {
        if scene.duration < spec.min_dur_s || scene.duration > spec.max_dur_s {
            push_rule(
                issues,
                config,
                RuleId::PackConsistency,
                ValidationSeverity::Warn,
                "W_PACK_SHOT_DURATION",
                format!("scene:{}", scene.id),
                format!(
                    "scene duration {:.2}s is outside {pack_id} range [{:.1}s, {:.1}s]",
                    scene.duration, spec.min_dur_s, spec.max_dur_s
                ),
                "Adjust scene duration to match the pack's shot rhythm.".to_owned(),
            );
        }

        if let Some(tr) = &scene.transition {
            if !spec.allowed_transitions.contains(&tr.kind) {
                push_rule(
                    issues,
                    config,
                    RuleId::PackConsistency,
                    ValidationSeverity::Warn,
                    "W_PACK_TRANSITION",
                    format!("scene:{}", scene.id),
                    format!(
                        "transition {:?} is not in {pack_id} allowed_transitions",
                        tr.kind
                    ),
                    "Use a transition from the active pack's allowed_transitions.".to_owned(),
                );
            }
        }

        check_pack_items_recursive(&scene.items, pack_id, &spec, theme_tokens, config, issues);
    }
}

fn check_pack_items_recursive(
    items: &[Item],
    pack_id: &str,
    spec: &PackLintSpec,
    theme_tokens: &IndexMap<String, sesmotion_core::Color>,
    config: &ValidationConfig,
    issues: &mut Vec<ValidationIssue>,
) {
    for item in items {
        if item.item_type == ItemType::Text {
            if let Some(text) = item.props.get("text").and_then(|v| v.as_str()) {
                let words = text.split_whitespace().count();
                if words > spec.max_words_per_shot {
                    push_rule(
                        issues,
                        config,
                        RuleId::PackConsistency,
                        ValidationSeverity::Warn,
                        "W_PACK_WORDS",
                        format!("item:{}", item.id),
                        format!(
                            "text has {words} words, exceeding {pack_id} max_words_per_shot ({})",
                            spec.max_words_per_shot
                        ),
                        "Trim on-screen copy to stay punchy.".to_owned(),
                    );
                }
            }
        }
        if spec.ban_blue_hues {
            for key in ["fill", "stroke", "bg"] {
                if let Some(col_raw) = item.props.get(key).and_then(|v| v.as_str()) {
                    if let Some((r, g, b)) = resolve_color_str(col_raw, theme_tokens) {
                        if is_blue_hue_rgb(r, g, b) {
                            push_rule(
                                issues,
                                config,
                                RuleId::PackConsistency,
                                ValidationSeverity::Warn,
                                "W_PACK_BANNED_HUE",
                                format!("item:{}", item.id),
                                format!(
                                    "color '{col_raw}' on '{key}' violates {pack_id} banned_hues (no blue/navy/teal)"
                                ),
                                "Switch to warm kraft, coral, mustard, olive, or ink.".to_owned(),
                            );
                        }
                    }
                }
            }
        }
        check_pack_items_recursive(&item.children, pack_id, spec, theme_tokens, config, issues);
    }
}
