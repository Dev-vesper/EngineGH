use std::mem::size_of;

use hecs::{ColumnBatchBuilder, ColumnBatchType, Component, Entity, World};

use crate::components::{PreviousTransform, RenderCube, Transform};
use crate::persist::Persist;

/// A column did not match the component it was loaded into (wrong length or duplicate column).
pub(crate) struct FillError;

pub(crate) struct Derived {
    pub add_type: fn(&mut ColumnBatchType),
    pub fill: fn(&mut ColumnBatchBuilder, &[u8]) -> Result<(), FillError>,
}

pub(crate) struct Entry {
    pub name: &'static str,
    pub layout_version: u32,
    /// Size of one record in bytes.
    pub stride: usize,
    pub has: fn(&World, Entity) -> bool,
    /// Appends one record per entity to the buffer.
    pub gather: fn(&World, &[Entity], &mut Vec<u8>),
    pub add_type: fn(&mut ColumnBatchType),
    pub fill: fn(&mut ColumnBatchBuilder, &[u8]) -> Result<(), FillError>,
    pub derived: Option<Derived>,
}

fn has_component<C: Component>(world: &World, entity: Entity) -> bool {
    world.satisfies::<&C>(entity)
}

fn gather_column<C: Persist>(world: &World, entities: &[Entity], out: &mut Vec<u8>) {
    out.reserve(entities.len() * size_of::<C::Record>());
    for &entity in entities {
        // The caller only passes entities that have `C` (`has_component` selected them).
        let component = world.get::<&C>(entity).expect("entity was selected for having this component");
        out.extend_from_slice(bytemuck::bytes_of(&component.to_record()));
    }
}

fn add_type<T: Component>(ty: &mut ColumnBatchType) {
    ty.add::<T>();
}

fn fill_column<C: Persist>(builder: &mut ColumnBatchBuilder, bytes: &[u8]) -> Result<(), FillError> {
    let mut writer = builder.writer::<C>().ok_or(FillError)?;
    for chunk in bytes.chunks_exact(size_of::<C::Record>()) {
        let record: C::Record = bytemuck::pod_read_unaligned(chunk);
        writer.push(C::from_record(&record)).map_err(|_| FillError)?;
    }
    Ok(())
}

fn fill_derived<C, D>(builder: &mut ColumnBatchBuilder, bytes: &[u8]) -> Result<(), FillError>
where
    C: Persist,
    D: Component + for<'a> From<&'a C>,
{
    let mut writer = builder.writer::<D>().ok_or(FillError)?;
    for chunk in bytes.chunks_exact(size_of::<C::Record>()) {
        let record: C::Record = bytemuck::pod_read_unaligned(chunk);
        writer.push(D::from(&C::from_record(&record))).map_err(|_| FillError)?;
    }
    Ok(())
}

/// The components a scene file can contain. Only registered components are saved: the ECS has no
/// reflection, so nothing is written that was not named here.
pub struct SceneRegistry {
    pub(crate) entries: Vec<Entry>,
}

impl SceneRegistry {
    pub fn new() -> Self {
        Self { entries: Vec::new() }
    }

    /// Registry with the engine's own components (`Transform`, `RenderCube`).
    pub fn with_engine_components() -> Self {
        let mut registry = Self::new();
        registry.register_with_derived::<Transform, PreviousTransform>().register::<RenderCube>();
        registry
    }

    /// Makes `C` saveable. Panics on a duplicate name or a zero-sized record (programming errors
    /// that would corrupt files).
    pub fn register<C: Persist>(&mut self) -> &mut Self {
        self.push::<C>(None)
    }

    /// Like [`register`](Self::register), and also builds component `D` from `C` while loading
    /// (derived state that is not stored in the file, e.g. `PreviousTransform`).
    pub fn register_with_derived<C, D>(&mut self) -> &mut Self
    where
        C: Persist,
        D: Component + for<'a> From<&'a C>,
    {
        self.push::<C>(Some(Derived { add_type: add_type::<D>, fill: fill_derived::<C, D> }))
    }

    fn push<C: Persist>(&mut self, derived: Option<Derived>) -> &mut Self {
        assert!(self.find(C::NAME).is_none(), "component name `{}` is registered twice", C::NAME);
        assert!(size_of::<C::Record>() > 0, "record of `{}` must not be zero-sized", C::NAME);
        assert!(self.entries.len() < usize::from(u16::MAX), "too many registered components");
        self.entries.push(Entry {
            name: C::NAME,
            layout_version: C::LAYOUT_VERSION,
            stride: size_of::<C::Record>(),
            has: has_component::<C>,
            gather: gather_column::<C>,
            add_type: add_type::<C>,
            fill: fill_column::<C>,
            derived,
        });
        self
    }

    pub(crate) fn find(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name)
    }
}

impl Default for SceneRegistry {
    fn default() -> Self {
        Self::with_engine_components()
    }
}
