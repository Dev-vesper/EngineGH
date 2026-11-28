use glam::Mat4;

use crate::{Aabb, Ray};

/// Distance along `ray` to the surface of a unit cube placed by `model` (any affine transform:
/// rotation, non-uniform scale, translation). `0.0` if the ray starts inside. `None` on a miss
/// or if `model` is singular.
///
/// The ray is moved into the cube's local space instead of building a rotated box; the ray
/// parameter `t` is unchanged by that affine map, so it is directly a world-space distance.
pub fn intersect_unit_cube(ray: &Ray, model: &Mat4) -> Option<f32> {
    let inverse = model.inverse();
    if !inverse.is_finite() {
        return None;
    }
    let origin = inverse.transform_point3(ray.origin);
    let dir = inverse.transform_vector3(ray.dir);
    Aabb::UNIT_CUBE.intersect(origin, dir).map(|(t_enter, _)| t_enter)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubeHit {
    /// Position of the hit cube in the iterator that was passed in.
    pub index: usize,
    pub t: f32,
}

/// Nearest hit among unit cubes given by their model matrices. Linear scan: meant for
/// interactive picking (one cast per click), not for per-frame bulk queries.
pub fn raycast_unit_cubes<'a>(ray: &Ray, models: impl IntoIterator<Item = &'a Mat4>) -> Option<CubeHit> {
    models
        .into_iter()
        .enumerate()
        .filter_map(|(index, m)| intersect_unit_cube(ray, m).map(|t| CubeHit { index, t }))
        .min_by(|a, b| a.t.total_cmp(&b.t))
}
