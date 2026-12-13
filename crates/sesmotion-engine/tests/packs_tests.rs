#![allow(missing_docs)]
#![allow(clippy::expect_used)]

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_core::{AspectRatio, Feel, TransitionKind};
use sesmotion_engine::{
    PackEffectsRule, PackLayoutRule, PackRegistry, PackTypographyRule, PaletteRule, RecipeRegistry,
    Session, ShotRhythmRule, StylePack,
};

fn sample_pack(name: &str) -> StylePack {
    StylePack {
        id: format!("pack:{name}"),
        name: name.to_owned(),
        description: "Sample pack".to_owned(),
        feel: Feel::Bouncy,
        allowed_motions: vec!["pop".to_owned(), "stamp".to_owned(), "pull_off".to_owned()],
        allowed_transitions: vec![TransitionKind::PaperSwipe, TransitionKind::MatchCut],
        shot_rhythm: ShotRhythmRule {
            min_dur_s: 1.2,
            max_dur_s: 2.5,
            min_hold_s: 0.4,
            punch_in_dur_s: 0.6,
        },
        default_effects: PackEffectsRule {
            grain: true,
            boil_fps: 10.0,
            sticker_outline_px: 8.0,
            shadow_blur: 6.0,
            motion_blur: true,
        },
        typography: PackTypographyRule {
            max_fonts: 2,
            primary_font: "BricolageGrotesque".to_owned(),
            accent_font: "JetBrainsMono".to_owned(),
            max_words_per_shot: 8,
        },
        layout: PackLayoutRule {
            hero_scale_min: 0.4,
            hero_scale_max: 0.6,
            layers: 3,
        },
        palette_rules: PaletteRule {
            min_contrast: 4.5,
            max_colors: 5,
            banned_hues: vec!["blue".to_owned(), "navy".to_owned(), "teal".to_owned()],
        },
        recipes: vec!["hook".to_owned(), "stat_reveal".to_owned()],
        spec_line: format!("pack:{name}: sample"),
    }
}

#[test]
fn p22_t1_pack_format_loader_and_validation() {
    let mut reg = PackRegistry::new();
    reg.register(sample_pack("test_pack")).expect("valid pack");
    assert!(reg.get("pack:test_pack").is_some());
    assert!(reg.get("test_pack").is_some());
    reg.validate().expect("registry valid");

    // Roundtrip JSON loader
    let json = serde_json::to_string(&[sample_pack("json_pack")]).expect("serialize");
    let loaded = PackRegistry::from_json_str(&json).expect("load from json");
    assert_eq!(loaded.list().len(), 1);

    // Reject unknown motion
    let mut bad = sample_pack("bad_pack");
    bad.allowed_motions.push("nonexistent_motion".to_owned());
    assert!(reg.register(bad).is_err());
}

#[test]
fn p22_t2_seven_recipes_with_slots_instantiate_cleanly() {
    let reg = RecipeRegistry::builtin();
    let names = [
        "hook",
        "stat_reveal",
        "list_build",
        "quote",
        "comparison",
        "timeline",
        "outro",
    ];
    assert_eq!(reg.list().len(), 7);

    let mut session = Session::new(AspectRatio::R9x16, 30, "default_dark");
    for name in names {
        let recipe = reg.get(&format!("recipe:{name}")).expect("recipe exists");
        let mut values = IndexMap::new();
        for slot in &recipe.slots {
            values.insert(slot.name.clone(), json!(format!("Sample {}", slot.name)));
        }
        let cmds = recipe
            .instantiate(&format!("scene_{name}"), &values)
            .expect("instantiate");
        session.apply(None, &cmds).expect("apply recipe cmds");
    }
    assert_eq!(session.project().scenes.len(), 8); // initial + 7 recipes

    // Missing required slot fails
    let hook = reg.get("hook").expect("hook");
    assert!(hook.instantiate("s_fail", &IndexMap::new()).is_err());
}

#[test]
fn p22_t3_t4_builtin_paper_collage_and_kinetic_type_packs() {
    let reg = PackRegistry::builtin();
    reg.validate().expect("builtin packs must validate");

    let collage = reg.get("pack:paper_collage").expect("paper_collage");
    assert_eq!(collage.feel, Feel::Bouncy);
    assert!(collage
        .palette_rules
        .banned_hues
        .contains(&"blue".to_owned()));
    assert!(collage
        .allowed_transitions
        .contains(&TransitionKind::PaperSwipe));

    let kinetic = reg.get("pack:kinetic_type").expect("kinetic_type");
    assert_eq!(kinetic.feel, Feel::Snappy);
    assert!(kinetic.palette_rules.min_contrast >= 7.0);
    assert!(kinetic
        .allowed_transitions
        .contains(&TransitionKind::FlashCut));
}

#[test]
fn p22_t5_builtin_flat_explainer_pack() {
    let reg = PackRegistry::builtin();
    reg.validate().expect("builtin packs must validate");

    let flat = reg.get("pack:flat_explainer").expect("flat_explainer");
    assert_eq!(flat.feel, Feel::Smooth);
    assert!(flat.allowed_motions.contains(&"draw_on".to_owned()));
    assert!(flat
        .allowed_transitions
        .contains(&TransitionKind::ZoomThrough));
    assert!(flat.default_effects.shadow_blur > 0.0);
}

#[test]
fn p22_t7_seeded_variation_and_overrides() {
    let v1 = sesmotion_engine::packs::seeded_variation(42, "s1_headline");
    let v2 = sesmotion_engine::packs::seeded_variation(42, "s1_headline");
    let v3 = sesmotion_engine::packs::seeded_variation(99, "s1_headline");
    assert_eq!(v1, v2);
    assert_ne!(v1.rotation_deg, v3.rotation_deg);
    assert!((-4.0..=4.0).contains(&v1.rotation_deg));
    assert!((0.95..=1.05).contains(&v1.scale));

    let reg = RecipeRegistry::builtin();
    let hook = reg.get("hook").expect("hook");
    let mut values = IndexMap::new();
    values.insert("headline".to_owned(), json!("Hello World"));
    let mut overrides = IndexMap::new();
    let mut hl_ov = IndexMap::new();
    hl_ov.insert("fill".to_owned(), json!("#FF4D2E"));
    overrides.insert("headline".to_owned(), hl_ov);

    let cmds = hook
        .instantiate_with_options("s1", &values, Some(42), Some(&overrides))
        .expect("instantiate with options");
    let has_override = cmds.iter().any(|c| match c {
        sesmotion_engine::Command::Add { props, .. } => {
            props.get("fill") == Some(&json!("#FF4D2E")) && props.contains_key("rotation")
        }
        _ => false,
    });
    assert!(has_override);
}

#[test]
fn p22_t8_curated_mood_palettes_respect_banned_hues() {
    let reg = PackRegistry::builtin();
    let collage = reg.get("pack:paper_collage").expect("paper_collage");
    let collage_palettes = sesmotion_engine::packs::palettes_for_pack(collage);
    assert!(!collage_palettes.is_empty());
    assert!(!collage_palettes.iter().any(|p| p.id == "vibrant_pop"));

    let kinetic = reg.get("pack:kinetic_type").expect("kinetic_type");
    let kinetic_palettes = sesmotion_engine::packs::palettes_for_pack(kinetic);
    assert_eq!(kinetic_palettes.len(), 4);
}

#[test]
fn p22_t9_spec_includes_packs_and_golden_examples() {
    let spec = sesmotion_engine::build_spec();
    assert_eq!(spec.packs.len(), 3);
    assert_eq!(spec.pack_examples.len(), 3);
}
