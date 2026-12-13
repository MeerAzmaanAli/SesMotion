#![allow(missing_docs, clippy::expect_used)]

use std::time::Instant;

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_core::{
    Animation, AspectRatio, Canvas, Color, Item, ItemRegistry, ItemType, Project, Scene,
    TimingOffset, Transition, TransitionKind,
};
use sesmotion_validate::{
    validate_project, PlatformProfile, RuleId, RuleSeverity, ValidationConfig, ValidationIssue,
    ValidationSeverity,
};

fn dark_tokens() -> IndexMap<String, Color> {
    let mut m = IndexMap::new();
    m.insert(
        "bg".to_owned(),
        Color::Rgba {
            r: 15,
            g: 17,
            b: 23,
            a: 255,
        },
    );
    m.insert(
        "surface".to_owned(),
        Color::Rgba {
            r: 30,
            g: 34,
            b: 45,
            a: 255,
        },
    );
    m.insert(
        "fg".to_owned(),
        Color::Rgba {
            r: 245,
            g: 247,
            b: 250,
            a: 255,
        },
    );
    m.insert(
        "accent".to_owned(),
        Color::Rgba {
            r: 99,
            g: 102,
            b: 241,
            a: 255,
        },
    );
    m
}

fn base_project(ratio: AspectRatio, items: Vec<Item>, duration: f64) -> Project {
    Project {
        version: 1,
        canvas: Canvas {
            ratio,
            width: match ratio {
                AspectRatio::R9x16 => 1080,
                AspectRatio::R16x9 => 1920,
                AspectRatio::R1x1 => 1080,
                AspectRatio::R4x5 => 1080,
            },
            height: match ratio {
                AspectRatio::R9x16 => 1920,
                AspectRatio::R16x9 => 1080,
                AspectRatio::R1x1 => 1080,
                AspectRatio::R4x5 => 1350,
            },
            fps: 30,
            background: Some("$bg".to_owned()),
            motion_blur: None,
        },
        theme: "default_dark".to_owned(),
        tools: Default::default(),
        paths: Default::default(),
        feel: None,

        pack: None,
        scenes: vec![Scene {
            id: "scene_1".to_owned(),
            duration,
            transition: None,
            camera: None,
            items,
        }],
        audio_tracks: Vec::new(),
        markers: Vec::new(),
    }
}

fn make_text(id: &str, text: &str, x: &str, y: &str, size: f64, fill: &str) -> Item {
    let mut props = IndexMap::new();
    props.insert("text".to_owned(), json!(text));
    props.insert("x".to_owned(), json!(x));
    props.insert("y".to_owned(), json!(y));
    props.insert("size".to_owned(), json!(size));
    props.insert("fill".to_owned(), json!(fill));
    Item {
        id: id.to_owned(),
        item_type: ItemType::Text,
        props,
        z: None,
        pivot: None,
        anims: Vec::new(),
        children: Vec::new(),
    }
}

fn assert_all_have_hints(issues: &[ValidationIssue]) {
    for issue in issues {
        assert!(!issue.code.is_empty(), "issue missing code: {issue:?}");
        assert!(!issue.path.is_empty(), "issue missing path: {issue:?}");
        assert!(
            !issue.message.is_empty(),
            "issue missing message: {issue:?}"
        );
        assert!(!issue.hint.is_empty(), "issue missing hint: {issue:?}");
    }
}

#[test]
fn passing_clean_scene_has_zero_issues() {
    let reg = ItemRegistry::v1();
    let tokens = dark_tokens();
    let mut title = make_text("title", "Clean Title", "50%", "40%", 48.0, "$fg");
    title.anims.push(Animation {
        preset: Some("fade_in".to_owned()),
        track: None,
        at: Some(TimingOffset::Seconds(0.0)),
        dur: Some(0.5),
        ease: None,
        stagger: None,
        follow_path: None,
        motion: None,
    });
    let proj = base_project(AspectRatio::R9x16, vec![title], 2.0);
    let cfg = ValidationConfig::for_platform(PlatformProfile::Reels);
    let issues = validate_project(&proj, &reg, &cfg, &tokens);
    assert!(issues.is_empty(), "expected 0 issues, got: {issues:?}");
}

#[test]
fn failing_and_passing_fixtures_for_every_rule() {
    let reg = ItemRegistry::v1();
    let tokens = dark_tokens();
    let cfg = ValidationConfig::for_platform(PlatformProfile::Reels);

    // 1. Off-canvas
    let off = make_text("off", "Off", "150%", "50%", 40.0, "$fg");
    let issues = validate_project(
        &base_project(AspectRatio::R9x16, vec![off], 2.0),
        &reg,
        &cfg,
        &tokens,
    );
    assert!(issues.iter().any(|i| i.code == "E_OFF_CANVAS"));
    assert_all_have_hints(&issues);

    // 2. Safe zone (top 8% in Reels enters 12% top safe zone)
    let safe_bad = make_text("top_label", "Top", "50%", "8%", 32.0, "$fg");
    let issues = validate_project(
        &base_project(AspectRatio::R9x16, vec![safe_bad], 2.0),
        &reg,
        &cfg,
        &tokens,
    );
    assert!(issues.iter().any(|i| i.code == "W_SAFE_ZONE"));
    assert_all_have_hints(&issues);

    // 3. Overlap
    let t1 = make_text("t1", "First", "50%", "50%", 40.0, "$fg");
    let t2 = make_text("t2", "Second", "50%", "50%", 40.0, "$fg");
    let issues = validate_project(
        &base_project(AspectRatio::R9x16, vec![t1, t2], 2.0),
        &reg,
        &cfg,
        &tokens,
    );
    assert!(issues.iter().any(|i| i.code == "W_TEXT_OVERLAP"));
    assert_all_have_hints(&issues);

    // 4. Low contrast (#181a22 on #0f1117 bg)
    let low_c = make_text("low_c", "Dim", "50%", "50%", 36.0, "#181a22");
    let issues = validate_project(
        &base_project(AspectRatio::R9x16, vec![low_c], 2.0),
        &reg,
        &cfg,
        &tokens,
    );
    assert!(issues.iter().any(|i| i.code == "W_LOW_CONTRAST"));
    assert_all_have_hints(&issues);

    // 5. Minimum size (10px text on Reels)
    let tiny = make_text("tiny", "Tiny", "50%", "50%", 10.0, "$fg");
    let issues = validate_project(
        &base_project(AspectRatio::R9x16, vec![tiny], 2.0),
        &reg,
        &cfg,
        &tokens,
    );
    assert!(issues.iter().any(|i| i.code == "W_MIN_SIZE"));
    assert_all_have_hints(&issues);

    // 6. Overflow (long text inside 120px box with auto_fit=false)
    let mut overflow = make_text(
        "ov",
        "This sentence is much wider than 120 pixels",
        "50%",
        "50%",
        36.0,
        "$fg",
    );
    overflow.props.insert("width".to_owned(), json!(120));
    overflow.props.insert("height".to_owned(), json!(40));
    let issues = validate_project(
        &base_project(AspectRatio::R9x16, vec![overflow], 2.0),
        &reg,
        &cfg,
        &tokens,
    );
    assert!(issues.iter().any(|i| i.code == "W_TEXT_OVERFLOW"));
    assert_all_have_hints(&issues);

    // 7. Time outside scene
    let mut bad_time = make_text("bt", "Late", "50%", "50%", 40.0, "$fg");
    bad_time.anims.push(Animation {
        preset: Some("fade_in".to_owned()),
        track: None,
        at: Some(TimingOffset::Seconds(1.8)),
        dur: Some(0.8),
        ease: None,
        stagger: None,
        follow_path: None,
        motion: None,
    });
    let issues = validate_project(
        &base_project(AspectRatio::R9x16, vec![bad_time], 2.0),
        &reg,
        &cfg,
        &tokens,
    );
    assert!(issues.iter().any(|i| i.code == "E_TIME_OUT_OF_SCENE"));
    assert_all_have_hints(&issues);

    // 8. Timeline gap & transition too long
    let mut gap_item = make_text("gi", "Gap", "50%", "50%", 40.0, "$fg");
    gap_item.anims.push(Animation {
        preset: Some("fade_in".to_owned()),
        track: None,
        at: Some(TimingOffset::Seconds(0.0)),
        dur: Some(0.5),
        ease: None,
        stagger: None,
        follow_path: None,
        motion: None,
    });
    let mut gap_proj = base_project(AspectRatio::R9x16, vec![gap_item], 5.0);
    gap_proj.scenes[0].transition = Some(Transition {
        kind: TransitionKind::Fade,
        dur: Some(6.0),
    });
    gap_proj.scenes.push(Scene {
        id: "scene_2".to_owned(),
        duration: 2.0,
        transition: None,
        camera: None,
        items: Vec::new(),
    });
    let issues = validate_project(&gap_proj, &reg, &cfg, &tokens);
    assert!(issues.iter().any(|i| i.code == "W_TIMELINE_GAP"));
    assert!(issues.iter().any(|i| i.code == "W_TRANSITION_TOO_LONG"));
    assert_all_have_hints(&issues);

    // 9. Missing asset
    let mut img_props = IndexMap::new();
    img_props.insert("src".to_owned(), json!("nonexistent_asset_xyz_123.png"));
    img_props.insert("x".to_owned(), json!("50%"));
    img_props.insert("y".to_owned(), json!("50%"));
    let missing_img = Item {
        id: "logo".to_owned(),
        item_type: ItemType::Image,
        props: img_props,
        z: None,
        pivot: None,
        anims: Vec::new(),
        children: Vec::new(),
    };
    let issues = validate_project(
        &base_project(AspectRatio::R9x16, vec![missing_img], 2.0),
        &reg,
        &cfg,
        &tokens,
    );
    assert!(issues.iter().any(|i| i.code == "E_MISSING_ASSET"));
    assert_all_have_hints(&issues);
}

#[test]
fn per_platform_and_severity_overrides_work() {
    let reg = ItemRegistry::v1();
    let tokens = dark_tokens();
    // y=8% is inside Reels 12% top safe zone, but outside YouTube 5% top safe zone.
    let item = make_text("header", "Header", "50%", "8%", 32.0, "$fg");
    let reels_proj = base_project(AspectRatio::R9x16, vec![item.clone()], 2.0);
    let yt_proj = base_project(AspectRatio::R16x9, vec![item], 2.0);

    let reels_issues = validate_project(
        &reels_proj,
        &reg,
        &ValidationConfig::for_platform(PlatformProfile::Reels),
        &tokens,
    );
    assert!(reels_issues.iter().any(|i| i.code == "W_SAFE_ZONE"));

    let yt_issues = validate_project(
        &yt_proj,
        &reg,
        &ValidationConfig::for_platform(PlatformProfile::YouTube),
        &tokens,
    );
    assert!(yt_issues.iter().all(|i| i.code != "W_SAFE_ZONE"));

    // Override SafeZone to Error, then Off.
    let mut err_cfg = ValidationConfig::for_platform(PlatformProfile::Reels);
    err_cfg
        .rule_overrides
        .insert(RuleId::SafeZone, RuleSeverity::Error);
    let err_issues = validate_project(&reels_proj, &reg, &err_cfg, &tokens);
    assert!(err_issues
        .iter()
        .any(|i| i.code == "W_SAFE_ZONE" && i.severity == ValidationSeverity::Error));

    let mut off_cfg = ValidationConfig::for_platform(PlatformProfile::Reels);
    off_cfg
        .rule_overrides
        .insert(RuleId::SafeZone, RuleSeverity::Off);
    off_cfg
        .rule_overrides
        .insert(RuleId::MotionRhythm, RuleSeverity::Off);
    let off_issues = validate_project(&reels_proj, &reg, &off_cfg, &tokens);
    assert!(off_issues.is_empty());
}

#[test]
fn validates_20_item_scene_under_20ms() {
    let reg = ItemRegistry::v1();
    let tokens = dark_tokens();
    let mut items = Vec::new();
    for i in 0..20 {
        let y_pct = format!("{}%", 20 + (i * 3) % 55);
        items.push(make_text(
            &format!("item_{i}"),
            &format!("Line {i}"),
            "50%",
            &y_pct,
            28.0,
            "$fg",
        ));
    }
    let proj = base_project(AspectRatio::R9x16, items, 3.0);
    let cfg = ValidationConfig::for_platform(PlatformProfile::Reels);

    let start = Instant::now();
    let _issues = validate_project(&proj, &reg, &cfg, &tokens);
    let elapsed = start.elapsed();
    assert!(
        elapsed.as_millis() < 20,
        "20-item validate took {:?} (target < 20 ms)",
        elapsed
    );
}

#[test]
fn agent_repairs_broken_scene_using_validate_output() {
    let reg = ItemRegistry::v1();
    let tokens = dark_tokens();
    let cfg = ValidationConfig::for_platform(PlatformProfile::Reels);

    // Deliberately broken scene: off-canvas, low contrast, tiny text, out-of-scene anim.
    let mut broken = make_text("headline", "Broken", "140%", "50%", 12.0, "#161820");
    broken.anims.push(Animation {
        preset: Some("fade_in".to_owned()),
        track: None,
        at: Some(TimingOffset::Seconds(2.5)),
        dur: Some(0.5),
        ease: None,
        stagger: None,
        follow_path: None,
        motion: None,
    });
    let mut proj = base_project(AspectRatio::R9x16, vec![broken], 2.0);
    let initial = validate_project(&proj, &reg, &cfg, &tokens);
    assert!(!initial.is_empty());
    assert_all_have_hints(&initial);

    // Repair each reported issue using the hints:
    let item = &mut proj.scenes[0].items[0];
    item.props.insert("x".to_owned(), json!("50%"));
    item.props.insert("y".to_owned(), json!("50%"));
    item.props.insert("size".to_owned(), json!(44.0));
    item.props.insert("fill".to_owned(), json!("$fg"));
    item.anims[0].at = Some(TimingOffset::Seconds(0.0));

    let after = validate_project(&proj, &reg, &cfg, &tokens);
    assert!(
        after.is_empty(),
        "expected 0 issues after repair, got: {after:?}"
    );
}

#[test]
fn p20_t6_path_lint_flags_sharp_corners_short_off_canvas_and_missing_refs() {
    use sesmotion_core::{FollowPathSpec, PathAsset, PathLoop, PathOrient};

    let reg = ItemRegistry::v1();
    let cfg = ValidationConfig::for_platform(PlatformProfile::Reels);
    let tokens = dark_tokens();

    let mut props = IndexMap::new();
    props.insert("text".to_owned(), json!("Hi"));
    props.insert("x".to_owned(), json!("50%"));
    props.insert("y".to_owned(), json!("50%"));
    props.insert("size".to_owned(), json!(44.0));
    props.insert("fill".to_owned(), json!("$fg"));
    let mut mover = Item {
        id: "mover".to_owned(),
        item_type: ItemType::Text,
        props,
        z: None,
        pivot: None,
        anims: Vec::new(),
        children: Vec::new(),
    };
    mover.anims.push(Animation {
        preset: None,
        track: None,
        at: Some(TimingOffset::Seconds(0.0)),
        dur: Some(1.0),
        ease: None,
        stagger: None,
        follow_path: Some(FollowPathSpec {
            path: "missing_path".to_owned(),
            orient: PathOrient::Tangent,
            orient_offset_deg: 0.0,
            offset: 0.0,
            loop_mode: PathLoop::Once,
            cycles: 1.0,
        }),
        motion: None,
    });

    let mut proj = base_project(AspectRatio::R9x16, vec![mover], 2.0);
    // Sharp 90-deg corner
    proj.paths.insert(
        "sharp".to_owned(),
        PathAsset::Polyline {
            points: vec![[100.0, 100.0], [300.0, 100.0], [300.0, 300.0]],
            closed: false,
        },
    );
    // Too short (< 10 px)
    proj.paths.insert(
        "tiny".to_owned(),
        PathAsset::Polyline {
            points: vec![[100.0, 100.0], [103.0, 100.0]],
            closed: false,
        },
    );
    // Completely off-canvas
    proj.paths.insert(
        "off".to_owned(),
        PathAsset::Polyline {
            points: vec![[-500.0, -500.0], [-200.0, -200.0]],
            closed: false,
        },
    );

    let issues = validate_project(&proj, &reg, &cfg, &tokens);
    let codes: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
    assert!(codes.contains(&"W_PATH_SHARP_CORNER"), "codes: {codes:?}");
    assert!(codes.contains(&"W_PATH_TOO_SHORT"), "codes: {codes:?}");
    assert!(codes.contains(&"W_PATH_OFF_CANVAS"), "codes: {codes:?}");
    assert!(codes.contains(&"E_PATH_NOT_FOUND"), "codes: {codes:?}");
    assert_all_have_hints(&issues);
}

#[test]
fn p21_t7_t8_rhythm_and_motion_lint_rules() {
    let reg = ItemRegistry::v1();
    let cfg = ValidationConfig::for_platform(PlatformProfile::Reels);
    let tokens = dark_tokens();

    let mut props = IndexMap::new();
    props.insert("text".to_owned(), json!("Beat"));
    props.insert("x".to_owned(), json!("50%"));
    props.insert("y".to_owned(), json!("50%"));
    props.insert("size".to_owned(), json!(44.0));
    props.insert("fill".to_owned(), json!("$fg"));
    let static_item = Item {
        id: "static_txt".to_owned(),
        item_type: ItemType::Text,
        props,
        z: None,
        pivot: None,
        anims: Vec::new(),
        children: Vec::new(),
    };

    let mut proj = base_project(AspectRatio::R9x16, vec![static_item.clone()], 1.5);
    proj.scenes[0].transition = Some(Transition {
        kind: TransitionKind::PaperSwipe,
        dur: Some(0.3),
    });
    proj.scenes.push(Scene {
        id: "s2".to_owned(),
        duration: 1.5,
        transition: Some(Transition {
            kind: TransitionKind::PaperSwipe,
            dur: Some(0.3),
        }),
        camera: None,
        items: vec![static_item.clone()],
    });
    proj.scenes.push(Scene {
        id: "s3".to_owned(),
        duration: 1.5,
        transition: None,
        camera: None,
        items: vec![static_item],
    });

    let issues = validate_project(&proj, &reg, &cfg, &tokens);
    let codes: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
    assert!(
        codes.contains(&"W_MOTION_REPEAT_TRANSITION"),
        "codes: {codes:?}"
    );
    assert!(
        codes.contains(&"W_MOTION_UNIFORM_SHOTS"),
        "codes: {codes:?}"
    );
    assert!(codes.contains(&"W_MOTION_NO_ENTRANCE"), "codes: {codes:?}");
    assert!(codes.contains(&"W_MOTION_STATIC_GAP"), "codes: {codes:?}");
    assert_all_have_hints(&issues);
}

#[test]
fn p22_t6_pack_consistency_lint() {
    let mut project = base_project(
        AspectRatio::R9x16,
        vec![
            Item {
                id: "bg_blue".to_owned(),
                item_type: ItemType::Rect,
                props: indexmap::indexmap! {
                    "x".to_owned() => json!("50%"),
                    "y".to_owned() => json!("50%"),
                    "width".to_owned() => json!("100%"),
                    "height".to_owned() => json!("100%"),
                    "fill".to_owned() => json!("#104090"),
                },
                z: None,
                pivot: None,
                children: Vec::new(),
                anims: Vec::new(),
            },
            Item {
                id: "t_long".to_owned(),
                item_type: ItemType::Text,
                props: indexmap::indexmap! {
                    "x".to_owned() => json!("50%"),
                    "y".to_owned() => json!("50%"),
                    "text".to_owned() => json!("one two three four five six seven eight nine ten"),
                    "size".to_owned() => json!(40),
                    "fill".to_owned() => json!("#ffffff"),
                },
                z: None,
                pivot: None,
                children: Vec::new(),
                anims: Vec::new(),
            },
        ],
        5.0,
    );
    project.scenes[0].transition = Some(Transition {
        kind: TransitionKind::FlashCut,
        dur: Some(0.3),
    });
    project.pack = Some("pack:paper_collage".to_owned());

    let registry = ItemRegistry::v1();
    let issues = validate_project(
        &project,
        &registry,
        &ValidationConfig::default(),
        &IndexMap::new(),
    );
    let codes: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
    assert!(codes.contains(&"W_PACK_SHOT_DURATION"), "codes: {codes:?}");
    assert!(codes.contains(&"W_PACK_TRANSITION"), "codes: {codes:?}");
    assert!(codes.contains(&"W_PACK_WORDS"), "codes: {codes:?}");
    assert!(codes.contains(&"W_PACK_BANNED_HUE"), "codes: {codes:?}");
    assert_all_have_hints(&issues);
}
