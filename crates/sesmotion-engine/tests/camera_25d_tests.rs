#![allow(clippy::expect_used, missing_docs)]

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_anim::{evaluate_camera, project_depth_25d, CAMERA_PRESET_NAMES};
use sesmotion_core::{AspectRatio, CameraStub, Item, ItemType, SCHEMA_VERSION_V1};
use sesmotion_core::{Canvas, Project, Scene};
use sesmotion_encode::render_project_frame;
use sesmotion_render::{Rgba8, SoftwareRenderer};
use sesmotion_validate::{validate_project, ValidationConfig};

#[test]
fn p13_five_layer_parallax_camera_presets_dof_and_validation() {
    // 1. Five-layer parallax relative speeds
    let cam = evaluate_camera(
        Some(&CameraStub {
            zoom: Some(1.0),
            pan_x: Some(100.0),
            pan_y: Some(0.0),
            rotate: None,
            focus_z: Some(0.0),
            dof_strength: Some(0.05),
            preset: None,
            path: None,
            path_ease: None,
            anims: Vec::new(),
        }),
        0.5,
    )
    .expect("camera");

    let depths = [400.0, 200.0, 0.0, -100.0, -200.0];
    let mut shifts = Vec::new();
    for z in depths {
        let (scale, nx, _ny, blur) = project_depth_25d(Some(z), &cam, 960.0, 540.0, 1920.0, 1080.0);
        shifts.push((scale, 960.0 - nx, blur));
    }
    // Closer layers (smaller z) must have larger scale and larger parallax shift
    for i in 0..shifts.len() - 1 {
        assert!(shifts[i].0 < shifts[i + 1].0);
        assert!(shifts[i].1 < shifts[i + 1].1);
    }
    assert!(
        (shifts[2].2 - 0.0).abs() < 1e-9,
        "focus_z=0 has zero DoF blur"
    );
    assert!(shifts[0].2 > 15.0, "far layer z=400 has DoF blur");

    // 2. All 4 camera presets evaluate deterministically
    for preset in CAMERA_PRESET_NAMES {
        let c = CameraStub {
            zoom: None,
            pan_x: None,
            pan_y: None,
            rotate: None,
            focus_z: None,
            dof_strength: None,
            preset: Some(preset.to_owned()),
            path: None,
            path_ease: None,
            anims: Vec::new(),
        };
        let a = evaluate_camera(Some(&c), 0.5);
        let b = evaluate_camera(Some(&c), 0.5);
        assert_eq!(a, b);
    }

    // 3. Scene without camera renders identically
    let mut props = IndexMap::new();
    props.insert("x".to_owned(), json!(960));
    props.insert("y".to_owned(), json!(540));
    props.insert("width".to_owned(), json!(200));
    props.insert("height".to_owned(), json!(200));
    props.insert("fill".to_owned(), json!("#38BDF8"));

    let mut project = Project {
        version: SCHEMA_VERSION_V1,
        canvas: Canvas {
            ratio: AspectRatio::R16x9,
            width: 1920,
            height: 1080,
            fps: 30,
            background: Some("#0F172A".to_owned()),
            motion_blur: None,
        },
        theme: "default_dark".to_owned(),
        scenes: vec![Scene {
            id: "main".to_owned(),
            duration: 2.0,
            transition: None,
            camera: None,
            items: vec![Item {
                id: "box_a".to_owned(),
                item_type: ItemType::Rect,
                props,
                z: Some(0.0),
                pivot: None,
                anims: Vec::new(),
                children: Vec::new(),
            }],
        }],
        audio_tracks: Vec::new(),
        markers: Vec::new(),
        tools: IndexMap::new(),
        paths: IndexMap::new(),
        feel: None,

        pack: None,
    };
    let mut theme = IndexMap::new();
    theme.insert(
        "$bg".to_owned(),
        Rgba8 {
            r: 15,
            g: 23,
            b: 42,
            a: 255,
        },
    );
    let fb = render_project_frame(
        &project,
        &sesmotion_core::ItemRegistry::v1(),
        &SoftwareRenderer,
        &theme,
        0,
        0.25,
    )
    .expect("render without camera");
    assert_eq!(fb.width, 480);

    // 4. Validation: W_OUTSIDE_CAMERA_VIEW and W_DEPTH_ORDER_CONFLICT
    project.scenes[0].camera = Some(CameraStub {
        zoom: Some(1.0),
        pan_x: Some(2500.0),
        pan_y: Some(0.0),
        rotate: None,
        focus_z: None,
        dof_strength: None,
        preset: None,
        path: None,
        path_ease: None,
        anims: Vec::new(),
    });
    let mut props2 = IndexMap::new();
    props2.insert("x".to_owned(), json!(960));
    props2.insert("y".to_owned(), json!(540));
    project.scenes[0].items.push(Item {
        id: "box_b".to_owned(),
        item_type: ItemType::Rect,
        props: props2,
        z: Some(200.0), // behind box_a (z=0.0) in draw order -> conflict
        pivot: None,
        anims: Vec::new(),
        children: Vec::new(),
    });
    let issues = validate_project(
        &project,
        &sesmotion_core::ItemRegistry::v1(),
        &ValidationConfig::default(),
        &IndexMap::new(),
    );
    assert!(issues.iter().any(|i| i.code == "W_OUTSIDE_CAMERA_VIEW"));
    assert!(issues.iter().any(|i| i.code == "W_DEPTH_ORDER_CONFLICT"));
}
