use engine_raycast::{intersect_unit_cube, raycast_unit_cubes, Ray};
use glam::{Mat4, Quat, Vec3};

fn down_z(x: f32, y: f32) -> Ray {
    Ray::new(Vec3::new(x, y, 10.0), Vec3::NEG_Z).unwrap()
}

#[test]
fn translated_scaled_cube_distance_is_world_space() {
    // Cube centred at z = 0 with edge 4: front face at z = 2 -> distance 8 from z = 10.
    let m = Mat4::from_scale_rotation_translation(Vec3::splat(4.0), Quat::IDENTITY, Vec3::ZERO);
    assert!((intersect_unit_cube(&down_z(0.0, 0.0), &m).unwrap() - 8.0).abs() < 1e-4);
}

#[test]
fn non_uniform_scale_changes_the_footprint() {
    let m = Mat4::from_scale(Vec3::new(10.0, 0.2, 1.0)); // wide, thin slab
    assert!(intersect_unit_cube(&down_z(4.0, 0.0), &m).is_some());
    assert!(intersect_unit_cube(&down_z(0.0, 0.5), &m).is_none());
}

#[test]
fn rotation_is_respected() {
    // Unit cube turned 45 degrees about Y: its half-width along X becomes sqrt(2)/2.
    let m = Mat4::from_quat(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4));
    assert!(intersect_unit_cube(&down_z(0.69, 0.0), &m).is_some());
    assert!(intersect_unit_cube(&down_z(0.72, 0.0), &m).is_none());
    // Axis-aligned cube would already miss at 0.6.
    assert!(intersect_unit_cube(&down_z(0.6, 0.0), &Mat4::IDENTITY).is_none());
}

#[test]
fn nearest_of_several_wins_and_index_is_reported() {
    let near = Mat4::from_translation(Vec3::new(0.0, 0.0, 3.0));
    let far = Mat4::from_translation(Vec3::new(0.0, 0.0, -3.0));
    let aside = Mat4::from_translation(Vec3::new(5.0, 0.0, 0.0));
    let hit = raycast_unit_cubes(&down_z(0.0, 0.0), [&far, &aside, &near]).unwrap();
    assert_eq!(hit.index, 2);
    assert!((hit.t - 6.5).abs() < 1e-4);
    assert!(raycast_unit_cubes(&down_z(20.0, 0.0), [&far, &near]).is_none());
}

#[test]
fn singular_matrix_is_skipped_not_a_panic_or_nan_hit() {
    let flat = Mat4::from_scale(Vec3::new(1.0, 0.0, 1.0));
    assert!(intersect_unit_cube(&down_z(0.0, 0.0), &flat).is_none());
}

#[test]
fn origin_inside_hits_at_zero() {
    let r = Ray::new(Vec3::ZERO, Vec3::X).unwrap();
    assert_eq!(intersect_unit_cube(&r, &Mat4::IDENTITY), Some(0.0));
}
