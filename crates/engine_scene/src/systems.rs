use engine_render::Instance;
use hecs::{Entity, World};

use crate::components::{PreviousTransform, RenderCube, Transform};

/// Spawns a renderable cube. `PreviousTransform` starts equal to `transform`, so a new entity
/// does not interpolate in from the origin.
pub fn spawn_cube(world: &mut World, transform: Transform, cube: RenderCube) -> Entity {
    world.spawn((transform, PreviousTransform(transform), cube))
}

/// Run at the start of every fixed step, before simulation systems change `Transform`.
pub fn snapshot_transforms(world: &mut World) {
    for (transform, previous) in world.query_mut::<(&Transform, &mut PreviousTransform)>() {
        previous.0 = *transform;
    }
}

/// Builds render data for the current frame. `alpha` (from `FixedTimestep`) blends the previous
/// and current simulation state. `entities[i]` is the entity behind `instances[i]`; both
/// vectors are cleared and refilled, so their capacity is reused and steady-state frames do
/// not allocate.
pub fn extract_instances(world: &World, alpha: f32, instances: &mut Vec<Instance>, entities: &mut Vec<Entity>) {
    instances.clear();
    entities.clear();
    for (entity, transform, previous, cube) in world.query::<(Entity, &Transform, &PreviousTransform, &RenderCube)>().iter()
    {
        let blended = previous.0.lerp(transform, alpha);
        instances.push(Instance { model: blended.matrix(), color: cube.color });
        entities.push(entity);
    }
}
