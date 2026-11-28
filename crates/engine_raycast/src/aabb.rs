use glam::Vec3;

use crate::Ray;

/// Axis-aligned bounding box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub const UNIT_CUBE: Self = Self { min: Vec3::splat(-0.5), max: Vec3::splat(0.5) };

    /// Slab test. Returns `(t_enter, t_exit)` clipped to `t >= 0` (so `t_enter == 0` when the
    /// origin is inside), or `None` on a miss. Works with an un-normalised direction: the
    /// returned values are then in units of `dir`.
    pub fn intersect(&self, origin: Vec3, dir: Vec3) -> Option<(f32, f32)> {
        let mut t_enter = 0.0_f32;
        let mut t_exit = f32::INFINITY;
        for axis in 0..3 {
            let (o, d) = (origin[axis], dir[axis]);
            let (lo, hi) = (self.min[axis], self.max[axis]);
            if d.abs() < 1e-12 {
                // Parallel to this slab: a miss unless the origin lies between its planes.
                if o < lo || o > hi {
                    return None;
                }
            } else {
                let inv = 1.0 / d;
                let (t0, t1) = ((lo - o) * inv, (hi - o) * inv);
                t_enter = t_enter.max(t0.min(t1));
                t_exit = t_exit.min(t0.max(t1));
                if t_enter > t_exit {
                    return None;
                }
            }
        }
        Some((t_enter, t_exit))
    }

    #[inline]
    pub fn intersect_ray(&self, ray: &Ray) -> Option<(f32, f32)> {
        self.intersect(ray.origin, ray.dir)
    }
}
