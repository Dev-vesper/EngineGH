//! Scene layer: engine components and the systems that connect the ECS world to the renderer.
//!
//! Frame flow: `snapshot_transforms` at the start of every fixed step (so interpolation has the
//! previous state), simulation systems mutate `Transform`, then once per rendered frame
//! `extract_instances` turns the world into plain render data. The renderer never sees the ECS.
//!
//! Scenes are saved as binary `.tetve` files (see `docs/TETVE.md`) through a [`SceneRegistry`]:
//! only components registered there are written, because the ECS has no reflection.

mod components;
mod io;
mod persist;
mod registry;
mod systems;

pub use components::{PreviousTransform, RenderCube, Transform};
pub use hecs::{Entity, World};
pub use io::{
    inspect, load_from_bytes, load_from_file, save_to_bytes, save_to_file, ComponentInfo, LoadReport, LoadedScene,
    SceneError, SceneSummary, TableSummary, FILE_EXTENSION, SCENE_LAYOUT_VERSION, TAG_CDIC, TAG_ECST, TAG_ENVR,
    TAG_META,
};
pub use persist::{Persist, RenderCubeRecord, TransformRecord};
pub use registry::SceneRegistry;
pub use systems::{extract_instances, snapshot_transforms, spawn_cube};
