//! How components are stored in `.tetve` files.
//!
//! Each persisted component has a *record*: a plain `repr(C)` struct of fixed size and explicit
//! field types, independent of the in-memory layout (which the compiler may change, e.g. SIMD
//! padding in `glam` types). Records are written as raw little-endian columns, so loading is a
//! bulk copy plus a cheap conversion, with no parsing.

use bytemuck::{Pod, Zeroable};
use engine_render::Environment;
use glam::{Quat, Vec3, Vec4};
use hecs::Component;

use crate::components::{PreviousTransform, RenderCube, Transform};

/// Implement for a component to make it saveable, then register it with
/// [`SceneRegistry::register`](crate::SceneRegistry::register).
pub trait Persist: Component + Sized {
    /// Stable file name. It is part of the file format: renaming it orphans existing data.
    const NAME: &'static str;
    /// Bump when `Record` changes. Loading a file written with another layout is refused until
    /// a migration exists, rather than misreading it.
    const LAYOUT_VERSION: u32 = 1;
    /// On-disk form: `repr(C)`, no padding, fields of explicit width. Must not be zero-sized.
    type Record: Pod;

    fn to_record(&self) -> Self::Record;
    fn from_record(record: &Self::Record) -> Self;
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct TransformRecord {
    pub position: [f32; 3],
    /// x, y, z, w
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
}
const _: () = assert!(std::mem::size_of::<TransformRecord>() == 40);

impl Persist for Transform {
    const NAME: &'static str = "Transform";
    type Record = TransformRecord;

    fn to_record(&self) -> TransformRecord {
        TransformRecord {
            position: self.position.to_array(),
            rotation: self.rotation.to_array(),
            scale: self.scale.to_array(),
        }
    }

    fn from_record(r: &TransformRecord) -> Self {
        Self {
            position: Vec3::from_array(r.position),
            rotation: Quat::from_array(r.rotation),
            scale: Vec3::from_array(r.scale),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct RenderCubeRecord {
    pub color: [f32; 4],
}
const _: () = assert!(std::mem::size_of::<RenderCubeRecord>() == 16);

impl Persist for RenderCube {
    const NAME: &'static str = "RenderCube";
    type Record = RenderCubeRecord;

    fn to_record(&self) -> RenderCubeRecord {
        RenderCubeRecord { color: self.color.to_array() }
    }

    fn from_record(r: &RenderCubeRecord) -> Self {
        Self { color: Vec4::from_array(r.color) }
    }
}

/// Derived state: a loaded entity starts with no motion to interpolate.
impl From<&Transform> for PreviousTransform {
    fn from(t: &Transform) -> Self {
        Self(*t)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct EnvironmentRecord {
    pub light_dir: [f32; 3],
    pub sky: [f32; 3],
    pub fog_density: f32,
}
const _: () = assert!(std::mem::size_of::<EnvironmentRecord>() == 28);

impl From<&Environment> for EnvironmentRecord {
    fn from(e: &Environment) -> Self {
        Self { light_dir: e.light_dir.to_array(), sky: e.sky.to_array(), fog_density: e.fog_density }
    }
}

impl From<EnvironmentRecord> for Environment {
    fn from(r: EnvironmentRecord) -> Self {
        Self { light_dir: Vec3::from_array(r.light_dir), sky: Vec3::from_array(r.sky), fog_density: r.fog_density }
    }
}
