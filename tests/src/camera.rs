use engine_camera::{FlyCamera, MAX_PITCH};
use glam::{Vec2, Vec3};

fn close(a: Vec3, b: Vec3) -> bool {
    (a - b).length() < 1e-5
}

#[test]
fn default_orientation_looks_down_negative_z() {
    let c = FlyCamera::new(Vec3::ZERO, 0.0, 0.0);
    assert!(close(c.forward(), Vec3::NEG_Z));
    assert!(close(c.right(), Vec3::X));
}

#[test]
fn mouse_right_turns_right_and_up_looks_up() {
    let mut c = FlyCamera::new(Vec3::ZERO, 0.0, 0.0);
    c.look(Vec2::new(100.0, 0.0));
    assert!(c.forward().x > 0.0);
    let mut c = FlyCamera::new(Vec3::ZERO, 0.0, 0.0);
    c.look(Vec2::new(0.0, -100.0));
    assert!(c.forward().y > 0.0);
}

#[test]
fn pitch_is_clamped() {
    let mut c = FlyCamera::new(Vec3::ZERO, 0.0, 0.0);
    c.look(Vec2::new(0.0, -1.0e6));
    assert!(c.pitch <= MAX_PITCH && c.forward().is_finite());
}

#[test]
fn reverse_z_maps_near_to_one_and_far_to_zero() {
    let c = FlyCamera::new(Vec3::ZERO, 0.0, 0.0);
    let vp = c.view_proj(16.0 / 9.0);
    let depth = |z: f32| {
        let p = vp * Vec3::new(0.0, 0.0, -z).extend(1.0);
        p.z / p.w
    };
    assert!((depth(c.projection.near) - 1.0).abs() < 1e-5);
    assert!(depth(1.0e6) < 1e-6);
    assert!(depth(10.0) > depth(100.0)); // monotonic: closer = larger
}

#[test]
fn translation_is_speed_independent_of_direction_mix() {
    let mut c = FlyCamera::new(Vec3::ZERO, 0.0, 0.0);
    c.translate(Vec3::new(1.0, 0.0, 1.0), 1.0, 1.0);
    assert!((c.position.length() - c.move_speed).abs() < 1e-4);
}

#[test]
fn screen_ray_through_centre_is_the_view_direction() {
    let c = FlyCamera::new(Vec3::new(1.0, 2.0, 3.0), 0.7, -0.3);
    let r = c.screen_ray(Vec2::new(640.0, 360.0), Vec2::new(1280.0, 720.0)).unwrap();
    assert!((r.dir - c.forward()).length() < 1e-4);
    // Starts on the near plane, directly in front of the eye.
    assert!(((r.origin - c.position).length() - c.projection.near).abs() < 1e-4);
}

#[test]
fn screen_ray_edge_angle_matches_the_field_of_view() {
    let c = FlyCamera::new(Vec3::ZERO, 0.0, 0.0);
    // Top-centre pixel: half the vertical FOV above the forward axis.
    let r = c.screen_ray(Vec2::new(640.0, 0.0), Vec2::new(1280.0, 720.0)).unwrap();
    let angle = r.dir.angle_between(c.forward());
    assert!((angle - c.projection.fov_y * 0.5).abs() < 1e-3, "angle {angle}");
    assert!(r.dir.y > 0.0, "pixel row 0 is the top of the screen");
    // Right edge, vertical centre: horizontal half-FOV is atan(tan(fov/2) * aspect).
    let r = c.screen_ray(Vec2::new(1280.0, 360.0), Vec2::new(1280.0, 720.0)).unwrap();
    assert!(r.dir.x > 0.0);
    let expected = ((c.projection.fov_y * 0.5).tan() * (1280.0 / 720.0)).atan();
    assert!((r.dir.angle_between(c.forward()) - expected).abs() < 1e-3);
}
