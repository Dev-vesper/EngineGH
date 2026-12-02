use engine_scene::{extract_instances, snapshot_transforms, spawn_cube, RenderCube, Transform, World};
use glam::{Quat, Vec3, Vec4};

const WHITE: RenderCube = RenderCube { color: Vec4::ONE };

#[test]
fn spawned_entity_does_not_interpolate_from_origin() {
    let mut w = World::new();
    spawn_cube(&mut w, Transform::from_position(Vec3::new(10.0, 0.0, 0.0)), WHITE);
    let (mut i, mut e) = (Vec::new(), Vec::new());
    extract_instances(&w, 0.5, &mut i, &mut e);
    assert_eq!(i[0].model.w_axis.x, 10.0);
}

#[test]
fn snapshot_then_move_interpolates_between_states() {
    let mut w = World::new();
    let id = spawn_cube(&mut w, Transform::IDENTITY, WHITE);
    snapshot_transforms(&mut w);
    w.query_one_mut::<&mut Transform>(id).unwrap().position = Vec3::new(10.0, 0.0, 0.0);

    let (mut i, mut e) = (Vec::new(), Vec::new());
    extract_instances(&w, 0.25, &mut i, &mut e);
    assert!((i[0].model.w_axis.x - 2.5).abs() < 1e-5);
    extract_instances(&w, 1.0, &mut i, &mut e);
    assert!((i[0].model.w_axis.x - 10.0).abs() < 1e-5);
    assert_eq!(e[0], id);
}

#[test]
fn extract_reuses_buffers_and_skips_non_renderables() {
    let mut w = World::new();
    spawn_cube(&mut w, Transform::IDENTITY, WHITE);
    w.spawn((Transform::IDENTITY,)); // no RenderCube
    let (mut i, mut e) = (Vec::new(), Vec::new());
    extract_instances(&w, 0.0, &mut i, &mut e);
    let cap = i.capacity();
    extract_instances(&w, 0.0, &mut i, &mut e);
    assert_eq!((i.len(), e.len(), i.capacity()), (1, 1, cap));
}

#[test]
fn rotation_interpolates_along_shortest_path() {
    let a = Transform::IDENTITY;
    let b = Transform { rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2), ..a };
    let mid = a.lerp(&b, 0.5).rotation;
    assert!(mid.angle_between(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4)) < 1e-4);
}

#[test]
fn matrix_round_trip() {
    let t = Transform {
        position: Vec3::new(1.0, 2.0, 3.0),
        rotation: Quat::from_rotation_x(0.7),
        scale: Vec3::new(2.0, 1.0, 0.5),
    };
    let r = Transform::from_matrix(t.matrix());
    assert!((r.position - t.position).length() < 1e-5);
    assert!((r.scale - t.scale).length() < 1e-5);
    assert!(r.rotation.angle_between(t.rotation) < 1e-4);
}

/// Heap allocations made by the calling thread while `f` runs.
fn allocs_during(f: impl FnOnce()) -> usize {
    let before = engine_memory::thread_alloc_count();
    f();
    engine_memory::thread_alloc_count() - before
}

#[test]
fn steady_state_extract_and_snapshot_do_not_allocate() {
    let mut w = World::new();
    for i in 0..2000 {
        spawn_cube(&mut w, Transform::from_position(Vec3::new(i as f32, 0.0, 0.0)), WHITE);
    }
    let (mut instances, mut entities) = (Vec::new(), Vec::new());
    extract_instances(&w, 0.5, &mut instances, &mut entities); // sizes the buffers
    snapshot_transforms(&mut w);

    let allocs = allocs_during(|| {
        for _ in 0..100 {
            snapshot_transforms(&mut w);
            extract_instances(&w, 0.5, &mut instances, &mut entities);
        }
    });
    assert_eq!(allocs, 0, "per-frame ECS work must reuse its buffers");
    assert_eq!(instances.len(), 2000);
}
