//! Free-fly camera. Depends only on `glam`; knows nothing about windowing or GPU.

use glam::camera::rh::{proj::directx, view};
use engine_raycast::Ray;
use glam::{Mat4, Vec2, Vec3};

const WORLD_UP: Vec3 = Vec3::Y;
/// Pitch is clamped just below +-90 degrees to keep the basis well-defined.
pub const MAX_PITCH: f32 = 89.0_f32 * std::f32::consts::PI / 180.0;

#[derive(Clone, Copy, Debug)]
pub struct Projection {
    pub fov_y: f32,
    pub near: f32,
}

impl Default for Projection {
    fn default() -> Self {
        Self { fov_y: 60.0_f32.to_radians(), near: 0.1 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FlyCamera {
    pub position: Vec3,
    /// Rotation around world Y, radians. 0 looks along -Z, positive turns left.
    pub yaw: f32,
    /// Rotation around camera right axis, radians. Positive looks up.
    pub pitch: f32,
    pub projection: Projection,
    /// Metres per second.
    pub move_speed: f32,
    /// Radians per pixel of mouse motion.
    pub look_sensitivity: f32,
}

impl FlyCamera {
    pub fn new(position: Vec3, yaw: f32, pitch: f32) -> Self {
        Self {
            position,
            yaw,
            pitch: pitch.clamp(-MAX_PITCH, MAX_PITCH),
            projection: Projection::default(),
            move_speed: 6.0,
            look_sensitivity: 0.0022,
        }
    }

    #[inline]
    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(-sy * cp, sp, -cy * cp)
    }

    #[inline]
    pub fn right(&self) -> Vec3 {
        self.forward().cross(WORLD_UP).normalize()
    }

    /// Applies mouse look. `delta` is in pixels, screen space (+x right, +y down).
    pub fn look(&mut self, delta: Vec2) {
        self.yaw -= delta.x * self.look_sensitivity;
        self.pitch = (self.pitch - delta.y * self.look_sensitivity).clamp(-MAX_PITCH, MAX_PITCH);
    }

    /// `axes`: x = strafe (+right), y = vertical (+up, world space), z = forward (+forward).
    /// `boost` multiplies speed.
    pub fn translate(&mut self, axes: Vec3, boost: f32, dt: f32) {
        let wish = self.right() * axes.x + WORLD_UP * axes.y + self.forward() * axes.z;
        if wish.length_squared() > 0.0 {
            self.position += wish.normalize() * self.move_speed * boost * dt;
        }
    }

    #[inline]
    pub fn view(&self) -> Mat4 {
        view::look_to_mat4(self.position, self.forward(), WORLD_UP)
    }

    /// Right-handed view space, NDC Y-up (wgpu), infinite far plane, reverse-Z:
    /// depth 1.0 at `near`, 0.0 at infinity.
    /// Pair with a float depth buffer, clear value 0.0 and `CompareFunction::GreaterEqual`
    /// for near-uniform depth precision across the whole range.
    #[inline]
    pub fn projection_matrix(&self, aspect: f32) -> Mat4 {
        let p = &self.projection;
        directx::perspective_infinite_reverse(p.fov_y, aspect, p.near)
    }

    #[inline]
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        self.projection_matrix(aspect) * self.view()
    }

    /// World-space ray through a pixel (`cursor` in pixels, +y down, inside `viewport`).
    /// Reverse-Z: NDC depth 1.0 is the near plane, 0.5 lies at twice the near distance.
    pub fn screen_ray(&self, cursor: Vec2, viewport: Vec2) -> Option<Ray> {
        let inv = self.view_proj(viewport.x / viewport.y).inverse();
        Ray::from_screen(cursor, viewport, inv, (1.0, 0.5))
    }
}
