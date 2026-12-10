//! Phase 17 tests: deterministic 3D rendering, extruded text, glTF import, and camera presets.

use sesmotion_3d::{
    orbit_camera, render_scene3d, turntable_camera, Light3D, Mesh3D, PbrMaterial, Vec3,
};

#[test]
fn p17_deterministic_3d_showcase_and_cameras() {
    let mat = PbrMaterial {
        base_color: [200, 120, 60, 255],
        metallic: 0.3,
        roughness: 0.4,
    };
    let cube = Mesh3D::cube(Vec3::new(0.0, 0.0, 0.0), 1.0, mat);
    let text = Mesh3D::extruded_text("SM", 0.3, mat);
    let gltf = Mesh3D::from_gltf_json(r#"{"asset":{"version":"2.0"}}"#, mat);
    assert!(!cube.triangles.is_empty());
    assert!(!text.triangles.is_empty());
    assert!(!gltf.triangles.is_empty());

    let cam1 = turntable_camera(Vec3::new(0.0, 0.0, 0.0), 3.5, 1.0, 0.4);
    let cam2 = orbit_camera(Vec3::new(0.0, 0.0, 0.0), 3.5, 0.4, 0.3);
    let lights = [Light3D::default()];

    let frame_a = render_scene3d(64, 64, &cam1, &lights, std::slice::from_ref(&cube));
    let frame_b = render_scene3d(64, 64, &cam1, &lights, &[cube]);
    assert_eq!(frame_a, frame_b, "3D render must be deterministic");
    assert!(frame_a.as_chunks::<4>().0.iter().any(|px| px[3] > 0));

    let frame_c = render_scene3d(64, 64, &cam2, &lights, &[text]);
    assert!(frame_c.as_chunks::<4>().0.iter().any(|px| px[3] > 0));
}
