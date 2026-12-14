//! Display list, Renderer trait, rasterizer, and layer effects for SesMotion.

pub mod bitmap_font;
pub mod calibration;
pub mod charts;
pub mod color_pipeline;
pub mod custom_effects;
pub mod display_list;
pub mod effects;
pub mod effects_stack;
pub mod fonts;
pub mod map;
pub mod renderer;
pub mod software;
pub mod svg;
pub mod v3_effects;
pub mod video;

pub use calibration::{
    calibration_suite_12, compare_frame_buffers, BenchmarkReelProtocol, BlindPair, BlindSummary,
    BlindWinner, CalibrationResult, CalibrationScene,
};
pub use color_pipeline::{
    aa_coverage_smoothstep, gaussian_falloff, linear_to_srgb, shape_text_positions, srgb_to_linear,
    LinearFrameBuffer, MotionBlurDefaults,
};
pub use custom_effects::{
    execute_custom_effect_cpu, execute_custom_effect_with_fallback, project_3d_point_to_2d,
    simulate_particles, CustomEffectOp, CustomEffectProgram, CustomEffectRegistry, EffectBackend,
    ParticleEmitter, ParticleEmitterKind, ParticleState,
};
pub use display_list::{
    build_display_list, build_display_list_with_paths, decode_image_bytes, load_image_file,
    DisplayList, DrawOp, DrawShape, GradientStop, ImageData, ImageFit, LinearGradient, Paint,
    RadialGradient, Rgba8, Stroke,
};
pub use effects::{
    apply_alpha_mask, apply_clip_rect, apply_matte, blend_transition_frames, check_seamless_loop,
    composite_rgba_over, composite_with_blend, gaussian_blur_rgba, gaussian_kernel_1d,
    tint_alpha_mask, BlendMode, ClipRect, GlowSpec, LayerEffects, MaskMode, MatteMode, ShadowSpec,
};
pub use effects_stack::{
    EffectsStack, LayerStyleBevel, LayerStyleGlow, LayerStyleShadow, LayerStyleStroke, LayerStyles,
    StackEffect, StackEffectKind,
};
pub use fonts::{list_available_fonts, resolve_font, TrueTypeFontMetrics};
pub use renderer::{FrameBuffer, RenderError, Renderer};
pub use software::SoftwareRenderer;
pub use svg::{parse_svg_to_ops, parse_svg_to_ops_with_report, SvgImportReport};
pub use v3_effects::{
    apply_chromatic_aberration, apply_film_grain, blend_channel, evaluate_text_animator,
    matte_coverage, morph_points, repeat_points, trim_polyline, vector_bool_sdf, CharAnimState,
    ExtendedBlendMode, GeneralMatteMode, RangeSelector, VectorBoolOp,
};
pub use video::{compute_video_source_time, decode_video_frame_ffmpeg};

/// Renders a 3D scene into a 2D `FrameBuffer` layer for compositing (`P17-T3`).
#[cfg(feature = "3d")]
#[must_use]
pub fn render_scene3d_layer(
    width: u32,
    height: u32,
    camera: &sesmotion_3d::Camera3D,
    lights: &[sesmotion_3d::Light3D],
    meshes: &[sesmotion_3d::Mesh3D],
) -> FrameBuffer {
    let rgba = sesmotion_3d::render_scene3d(width, height, camera, lights, meshes);
    FrameBuffer {
        width: width.max(1),
        height: height.max(1),
        rgba,
    }
}
