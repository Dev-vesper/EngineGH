use benchmark::scenario::{build_scene, camera_pose};
use engine_camera::FlyCamera;

#[test]
fn scene_is_deterministic_and_sized() {
    let a = build_scene(1000);
    let b = build_scene(1000);
    assert_eq!(a.instances.len(), 1000);
    assert_eq!(a.instances[417].model, b.instances[417].model);
    assert_eq!(a.instances[417].color, b.instances[417].color);
}

#[test]
fn camera_pose_looks_at_origin() {
    for frame in [0, 123, 999] {
        let (pos, yaw, pitch) = camera_pose(frame, 100.0);
        let cam = FlyCamera::new(pos, yaw, pitch);
        let to_origin = (-pos).normalize();
        assert!((cam.forward() - to_origin).length() < 1e-4, "frame {frame}");
    }
}
