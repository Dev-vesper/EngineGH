use engine_raycast::{ray_plane, Ray};
use glam::Vec3;

#[test]
fn new_normalises_and_rejects_degenerate() {
    let r = Ray::new(Vec3::ZERO, Vec3::new(0.0, 0.0, -5.0)).unwrap();
    assert!((r.dir.length() - 1.0).abs() < 1e-6);
    assert!(Ray::new(Vec3::ZERO, Vec3::ZERO).is_none());
    assert!(Ray::new(Vec3::splat(f32::NAN), Vec3::X).is_none());
}

#[test]
fn plane_hit_parallel_and_behind() {
    let r = Ray::new(Vec3::new(0.0, 5.0, 0.0), Vec3::new(0.0, -1.0, 0.0)).unwrap();
    assert!((ray_plane(&r, Vec3::ZERO, Vec3::Y).unwrap() - 5.0).abs() < 1e-5);
    let parallel = Ray::new(Vec3::new(0.0, 5.0, 0.0), Vec3::X).unwrap();
    assert!(ray_plane(&parallel, Vec3::ZERO, Vec3::Y).is_none());
    let away = Ray::new(Vec3::new(0.0, 5.0, 0.0), Vec3::Y).unwrap();
    assert!(ray_plane(&away, Vec3::ZERO, Vec3::Y).is_none());
}
