//! Tests for P23-T1..T3 color pipeline, antialiasing, text shaping, and falloff.

use sesmotion_render::{
    aa_coverage_smoothstep, apply_chromatic_aberration, apply_film_grain, blend_channel,
    calibration_suite_12, compare_frame_buffers, evaluate_text_animator, gaussian_falloff,
    linear_to_srgb, matte_coverage, morph_points, repeat_points, shape_text_positions,
    srgb_to_linear, trim_polyline, vector_bool_sdf, BenchmarkReelProtocol, BlindPair, BlindWinner,
    EffectsStack, ExtendedBlendMode, GeneralMatteMode, LayerStyleBevel, LayerStyleGlow,
    LayerStyleShadow, LayerStyleStroke, LayerStyles, LinearFrameBuffer, MotionBlurDefaults,
    RangeSelector, StackEffect, StackEffectKind, VectorBoolOp,
};

#[test]
fn p23_t1_linear_light_compositing_and_dithering() {
    let mid_lin = srgb_to_linear(0.5);
    assert!(mid_lin < 0.25 && mid_lin > 0.20);
    assert!((linear_to_srgb(mid_lin) - 0.5).abs() < 1e-4);

    let mut dst = LinearFrameBuffer::from_srgb_u8(4, 4, &[20, 20, 20, 255].repeat(16));
    let src = LinearFrameBuffer::from_srgb_u8(4, 4, &[240, 120, 60, 128].repeat(16));
    dst.composite_over(&src);
    let out = dst.to_srgb_u8_dithered();
    assert_eq!(out.len(), 4 * 4 * 4);
    assert!(out[0] > 100 && out[3] == 255);
}

#[test]
fn p23_t2_antialiasing_and_text_shaping() {
    assert!((aa_coverage_smoothstep(-2.0, 1.0) - 1.0).abs() < 1e-5);
    assert!((aa_coverage_smoothstep(2.0, 1.0) - 0.0).abs() < 1e-5);
    let edge = aa_coverage_smoothstep(0.0, 1.0);
    assert!((edge - 0.5).abs() < 1e-5);

    let shaped = shape_text_positions("AV", 40.0, 0.0);
    assert_eq!(shaped.len(), 2);
    // Kerning pulls 'V' closer to 'A' than base_advance (40 * 0.58 = 23.2)
    assert!(shaped[1].1 < 23.2);
}

#[test]
fn p23_t3_gaussian_falloff_and_motion_blur_defaults() {
    assert!((gaussian_falloff(0.0, 4.0) - 1.0).abs() < 1e-6);
    assert!(gaussian_falloff(4.0, 4.0) < 0.65);
    let mb = MotionBlurDefaults::default();
    assert!((mb.shutter_angle_deg - 180.0).abs() < 1e-5);
    assert!((mb.shutter_phase_deg - (-90.0)).abs() < 1e-5);
    assert_eq!(mb.samples, 8);
    assert!(mb.adaptive);
}

#[test]
fn p23_t4_calibration_suite_12_scenes_and_thresholds() {
    let suite = calibration_suite_12();
    assert_eq!(suite.len(), 12);

    let ref_buf = vec![128_u8; 64];
    let ok_buf = vec![129_u8; 64];
    let res_ok = compare_frame_buffers(
        &ok_buf,
        &ref_buf,
        suite[0].max_rmse_threshold,
        suite[0].max_channel_delta,
    );
    assert!(res_ok.passed);
    assert_eq!(res_ok.max_delta, 1);

    let bad_buf = vec![200_u8; 64];
    let res_bad = compare_frame_buffers(
        &bad_buf,
        &ref_buf,
        suite[0].max_rmse_threshold,
        suite[0].max_channel_delta,
    );
    assert!(!res_bad.passed);
}

#[test]
fn p23_t5_benchmark_reel_protocol_blind_summary() {
    let proto = BenchmarkReelProtocol {
        reel_name: "v3_parity_reel".to_owned(),
        fps: 30,
        duration_s: 15.0,
        pairs: vec![
            BlindPair {
                pair_id: "p1".to_owned(),
                label_a: "sesmotion".to_owned(),
                label_b: "reference".to_owned(),
                winner: BlindWinner::A,
            },
            BlindPair {
                pair_id: "p2".to_owned(),
                label_a: "reference".to_owned(),
                label_b: "sesmotion".to_owned(),
                winner: BlindWinner::Tie,
            },
            BlindPair {
                pair_id: "p3".to_owned(),
                label_a: "reference".to_owned(),
                label_b: "sesmotion".to_owned(),
                winner: BlindWinner::B,
            },
        ],
    };
    let summary = proto.summarize();
    assert_eq!(summary.total, 3);
    assert_eq!(summary.sesmotion_wins, 2);
    assert_eq!(summary.reference_wins, 0);
    assert_eq!(summary.ties, 1);
}

#[test]
fn p25_t1_effects_stack_order_changes_output() {
    let invert = StackEffect {
        kind: StackEffectKind::Invert,
        enabled: true,
        params: Vec::new(),
    };
    let brighten = StackEffect {
        kind: StackEffectKind::BrightnessContrast,
        enabled: true,
        params: vec![("brightness".to_owned(), 0.2)],
    };

    let mut buf_a = vec![100_u8, 100, 100, 255];
    EffectsStack {
        effects: vec![invert.clone(), brighten.clone()],
        is_adjustment: true,
    }
    .apply_to_rgba(&mut buf_a);

    let mut buf_b = vec![100_u8, 100, 100, 255];
    EffectsStack {
        effects: vec![brighten, invert],
        is_adjustment: false,
    }
    .apply_to_rgba(&mut buf_b);

    assert_ne!(buf_a, buf_b);
}

#[test]
fn p25_t2_layer_styles_construct_cleanly() {
    let styles = LayerStyles {
        stroke: Some(LayerStyleStroke {
            width_px: 4.0,
            color: [255, 255, 255, 255],
        }),
        outer_shadow: Some(LayerStyleShadow {
            inner: false,
            offset_x: 4.0,
            offset_y: 6.0,
            blur_px: 12.0,
            color: [0, 0, 0, 160],
        }),
        inner_shadow: Some(LayerStyleShadow {
            inner: true,
            offset_x: 2.0,
            offset_y: 2.0,
            blur_px: 6.0,
            color: [0, 0, 0, 120],
        }),
        glow: Some(LayerStyleGlow {
            radius_px: 10.0,
            intensity: 1.2,
            color: [255, 200, 80, 200],
        }),
        bevel: Some(LayerStyleBevel {
            depth_px: 3.0,
            angle_deg: 135.0,
            highlight_alpha: 0.7,
            shadow_alpha: 0.5,
        }),
    };
    assert!(styles.stroke.is_some());
    assert!(styles.outer_shadow.is_some());
    assert!(styles.inner_shadow.is_some());
    assert!(styles.glow.is_some());
    assert!(styles.bevel.is_some());
}

#[test]
fn p25_t3_blend_modes_and_general_mattes() {
    assert!((blend_channel(0.5, 0.5, ExtendedBlendMode::Multiply) - 0.25).abs() < 1e-6);
    assert!((blend_channel(0.5, 0.5, ExtendedBlendMode::Screen) - 0.75).abs() < 1e-6);
    assert!((matte_coverage([255, 255, 255, 255], GeneralMatteMode::Luma) - 1.0).abs() < 1e-4);
    assert!(
        (matte_coverage([255, 255, 255, 255], GeneralMatteMode::LumaInverted) - 0.0).abs() < 1e-4
    );
}

#[test]
fn p25_t4_vector_engine_bool_trim_repeat_morph() {
    assert!((vector_bool_sdf(-2.0, 1.0, VectorBoolOp::Union) - (-2.0)).abs() < 1e-6);
    assert!((vector_bool_sdf(-2.0, 1.0, VectorBoolOp::Intersect) - 1.0).abs() < 1e-6);
    assert!((vector_bool_sdf(-2.0, -1.0, VectorBoolOp::Subtract) - 1.0).abs() < 1e-6);

    let pts = vec![[0.0, 0.0], [50.0, 0.0], [100.0, 0.0]];
    assert_eq!(trim_polyline(&pts, 0.0, 0.5).len(), 2);
    assert_eq!(repeat_points(&pts, 3, [0.0, 10.0]).len(), 3);
    let morphed = morph_points(&[[0.0, 0.0]], &[[100.0, 50.0]], 0.5);
    assert_eq!(morphed, vec![[50.0, 25.0]]);
}

#[test]
fn p25_t5_text_animator_range_selector() {
    let states = evaluate_text_animator(
        5,
        RangeSelector {
            start: 0.0,
            end: 0.5,
            offset: 0.0,
        },
        20.0,
    );
    assert_eq!(states.len(), 5);
    assert!((states[0].opacity - 1.0).abs() < 1e-6);
    assert!((states[4].opacity - 0.0).abs() < 1e-6);
    assert!((states[4].y_offset - 20.0).abs() < 1e-6);
}

#[test]
fn p25_t6_grain_and_chromatic_aberration() {
    let mut buf = vec![128_u8; 4 * 4 * 4];
    apply_film_grain(&mut buf, 0.5, 42);
    assert!(buf.iter().any(|&v| v != 128));

    let mut src = vec![0_u8; 16];
    src[4] = 255; // pixel (1,0) R=255
    src[6] = 255; // pixel (1,0) B=255
    let ab = apply_chromatic_aberration(4, 1, &src, 1);
    assert_eq!(ab[8], 255); // R shifted right to (2,0)
    assert_eq!(ab[2], 255); // B shifted left to (0,0)
}

#[test]
fn p26_t1_t2_t3_custom_effect_cpu_gpu_fallback_and_registry() {
    let prog = sesmotion_render::CustomEffectProgram {
        name: "warm_boost".to_owned(),
        ops: vec![sesmotion_render::CustomEffectOp::ScaleRgb {
            param: "gain".to_owned(),
        }],
        defaults: vec![("gain".to_owned(), 1.5)],
    };
    let mut reg = sesmotion_render::CustomEffectRegistry::new();
    reg.register(prog.clone());
    assert_eq!(reg.list_spec_lines(), vec!["effect:warm_boost (ops=1)"]);

    let input = [100_u8, 100, 100, 255];
    let params = std::collections::HashMap::new();
    let cpu = sesmotion_render::execute_custom_effect_cpu(&prog, 1, 1, &input, &params);
    let gpu = sesmotion_render::execute_custom_effect_with_fallback(
        &prog,
        1,
        1,
        &input,
        &params,
        sesmotion_render::EffectBackend::GpuWithCpuFallback,
    );
    assert_eq!(cpu, gpu);
    assert_eq!(cpu[0], 150);
}

#[test]
fn p26_t4_particles_are_deterministic_for_same_seed() {
    let emitter = sesmotion_render::ParticleEmitter {
        kind: sesmotion_render::ParticleEmitterKind::Shape { radius: 20.0 },
        origin: [540.0, 960.0],
        gravity: [0.0, 100.0],
        count: 16,
        lifetime_s: 2.0,
    };
    let a = sesmotion_render::simulate_particles(&emitter, 0.5, 42);
    let b = sesmotion_render::simulate_particles(&emitter, 0.5, 42);
    let c = sesmotion_render::simulate_particles(&emitter, 0.5, 99);
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_eq!(a.len(), 16);
}

#[test]
fn p26_t5_3d_layer_projection() {
    let p_near = sesmotion_render::project_3d_point_to_2d([100.0, 0.0, 0.0], 500.0, [540.0, 960.0]);
    let p_far =
        sesmotion_render::project_3d_point_to_2d([100.0, 0.0, 500.0], 500.0, [540.0, 960.0]);
    assert!((p_near[0] - 640.0).abs() < 1e-4);
    assert!((p_far[0] - 590.0).abs() < 1e-4);
}
