use engine_raycast::{Aabb, Ray};
use glam::Vec3;

fn ray(o: [f32; 3], d: [f32; 3]) -> Ray {
    Ray::new(Vec3::from(o), Vec3::from(d)).unwrap()
}

#[test]
fn head_on_hit_reports_entry_and_exit() {
    let (t0, t1) = Aabb::UNIT_CUBE.intersect_ray(&ray([0.0, 0.0, 5.0], [0.0, 0.0, -1.0])).unwrap();
    assert!((t0 - 4.5).abs() < 1e-5 && (t1 - 5.5).abs() < 1e-5);
}

#[test]
fn miss_beside_and_behind() {
    assert!(Aabb::UNIT_CUBE.intersect_ray(&ray([2.0, 0.0, 5.0], [0.0, 0.0, -1.0])).is_none());
    assert!(Aabb::UNIT_CUBE.intersect_ray(&ray([0.0, 0.0, 5.0], [0.0, 0.0, 1.0])).is_none());
}

#[test]
fn origin_inside_enters_at_zero() {
    let (t0, t1) = Aabb::UNIT_CUBE.intersect_ray(&ray([0.0, 0.0, 0.0], [1.0, 0.0, 0.0])).unwrap();
    assert_eq!(t0, 0.0);
    assert!((t1 - 0.5).abs() < 1e-5);
}

#[test]
fn axis_parallel_ray_outside_slab_misses() {
    // Direction has exact zero components: no NaN from 0 * inf.
    assert!(Aabb::UNIT_CUBE.intersect_ray(&ray([0.0, 3.0, 5.0], [0.0, 0.0, -1.0])).is_none());
    assert!(Aabb::UNIT_CUBE.intersect_ray(&ray([0.0, 0.49, 5.0], [0.0, 0.0, -1.0])).is_some());
}

#[test]
fn grazing_diagonal_hit() {
    let r = ray([-2.0, -2.0, 0.0], [1.0, 1.0, 0.0]);
    assert!(Aabb::UNIT_CUBE.intersect_ray(&r).is_some());
}
