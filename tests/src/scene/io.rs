use std::path::PathBuf;

use engine_render::Environment;
use engine_scene::{
    inspect, load_from_bytes, load_from_file, save_to_bytes, save_to_file, Entity, Persist, PreviousTransform,
    RenderCube, SceneError, SceneRegistry, Transform, World, SCENE_LAYOUT_VERSION, TAG_CDIC, TAG_ECST, TAG_ENVR,
    TAG_META,
};
use engine_tetve::{ChunkOptions, Compression, Container, Tag, TetveError, Writer};
use glam::{Quat, Vec3, Vec4};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Spin(f32);

impl Persist for Spin {
    const NAME: &'static str = "Spin";
    type Record = f32;
    fn to_record(&self) -> f32 {
        self.0
    }
    fn from_record(r: &f32) -> Self {
        Self(*r)
    }
}

/// Same name, different record size: simulates a component whose layout changed.
struct SpinWide(f32);

impl Persist for SpinWide {
    const NAME: &'static str = "Spin";
    type Record = [f32; 2];
    fn to_record(&self) -> [f32; 2] {
        [self.0, 0.0]
    }
    fn from_record(r: &[f32; 2]) -> Self {
        Self(r[0])
    }
}

/// Same name and size, but declared as layout version 2.
struct SpinV2(f32);

impl Persist for SpinV2 {
    const NAME: &'static str = "Spin";
    const LAYOUT_VERSION: u32 = 2;
    type Record = f32;
    fn to_record(&self) -> f32 {
        self.0
    }
    fn from_record(r: &f32) -> Self {
        Self(*r)
    }
}

struct Empty;

impl Persist for Empty {
    const NAME: &'static str = "Empty";
    type Record = ();
    fn to_record(&self) {}
    fn from_record(_: &()) -> Self {
        Self
    }
}

fn registry() -> SceneRegistry {
    let mut r = SceneRegistry::with_engine_components();
    r.register::<Spin>();
    r
}

fn transform(x: f32) -> Transform {
    Transform {
        position: Vec3::new(x, 1.0, -2.0),
        rotation: Quat::from_rotation_y(0.5 + x),
        scale: Vec3::new(1.0, 2.0, 3.0),
    }
}

fn color(v: f32) -> RenderCube {
    RenderCube { color: Vec4::new(v, v * 0.5, v * 0.25, 1.0) }
}

fn cube(world: &mut World, x: f32) -> Entity {
    world.spawn((transform(x), color(x)))
}

fn sample_world() -> World {
    let mut w = World::new();
    for x in [1.0, 2.0, 3.0] {
        cube(&mut w, x);
    }
    w
}

/// Component values sorted by x, so comparisons do not depend on entity order.
fn snapshot(world: &World) -> Vec<(Transform, RenderCube)> {
    let mut v: Vec<_> = world.query::<(&Transform, &RenderCube)>().iter().map(|(t, c)| (*t, *c)).collect();
    v.sort_by(|a, b| a.0.position.x.total_cmp(&b.0.position.x));
    v
}

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("tetve_scene_test_{}_{tag}", std::process::id()))
}

/// Rebuilds a file chunk by chunk. `edit` may change a payload or drop the chunk (`None`);
/// `extra` adds chunks. Checksums and the TOC are regenerated, so tests can forge *content*.
fn rebuild(
    bytes: &[u8],
    edit: impl Fn(Tag, Vec<u8>) -> Option<Vec<u8>>,
    extra: &[(Tag, Vec<u8>, bool)],
) -> Vec<u8> {
    let c = Container::parse(bytes).unwrap();
    let mut w = Writer::new();
    for info in c.chunks() {
        let raw = c.read_chunk(info).unwrap().into_owned();
        if let Some(payload) = edit(info.tag, raw) {
            let options = ChunkOptions {
                required: info.required,
                compression: if info.compression == Compression::Lz4 { Compression::Lz4 } else { Compression::None },
            };
            w.add_chunk(info.tag, &payload, options).unwrap();
        }
    }
    for (tag, payload, required) in extra {
        w.add_chunk(*tag, payload, ChunkOptions { required: *required, ..Default::default() }).unwrap();
    }
    w.finish()
}

fn patch<'f>(tag_to_patch: Tag, f: impl Fn(&mut Vec<u8>) + 'f) -> impl Fn(Tag, Vec<u8>) -> Option<Vec<u8>> + 'f {
    move |tag, mut payload| {
        if tag == tag_to_patch {
            f(&mut payload);
        }
        Some(payload)
    }
}

#[test]
fn round_trip_preserves_components_and_environment() {
    let world = sample_world();
    let env = Environment { light_dir: Vec3::new(0.1, 0.8, 0.3), sky: Vec3::new(0.3, 0.2, 0.1), fog_density: 0.05 };
    let bytes = save_to_bytes(&world, &env, &registry()).unwrap();
    let loaded = load_from_bytes(&bytes, &registry()).unwrap();

    assert_eq!(snapshot(&loaded.world), snapshot(&world));
    assert_eq!(loaded.environment, Some(env));
    assert_eq!(loaded.report.entities, 3);
    assert!(loaded.report.unknown_components.is_empty());
}

#[test]
fn entities_with_different_component_sets_round_trip() {
    let mut world = World::new();
    world.spawn((transform(1.0),)); // Transform only
    world.spawn((transform(2.0), color(2.0))); // two components
    let e = world.spawn((transform(3.0), color(3.0)));
    world.insert_one(e, Spin(0.75)).unwrap(); // three components
    world.spawn((color(4.0),)); // no Transform at all

    let bytes = save_to_bytes(&world, &Environment::default(), &registry()).unwrap();
    let s = inspect(&bytes).unwrap();
    assert_eq!(s.tables.len(), 4, "one table per distinct component set");
    assert_eq!(s.entity_count(), 4);

    let loaded = load_from_bytes(&bytes, &registry()).unwrap();
    assert_eq!(loaded.report.entities, 4);
    assert_eq!(loaded.world.query::<&Transform>().iter().count(), 3);
    assert_eq!(loaded.world.query::<&RenderCube>().iter().count(), 3);
    assert_eq!(loaded.world.query::<&Spin>().iter().map(|s| s.0).collect::<Vec<_>>(), vec![0.75]);
    assert_eq!(snapshot(&loaded.world), snapshot(&world));
}

#[test]
fn saving_is_deterministic() {
    let w = sample_world();
    let a = save_to_bytes(&w, &Environment::default(), &registry()).unwrap();
    let b = save_to_bytes(&w, &Environment::default(), &registry()).unwrap();
    assert_eq!(a, b);
}

#[test]
fn derived_previous_transform_is_rebuilt_not_stored() {
    let mut world = sample_world();
    world.spawn((color(9.0),)); // no Transform -> must not get a PreviousTransform
    let bytes = save_to_bytes(&world, &Environment::default(), &registry()).unwrap();
    assert!(!inspect(&bytes).unwrap().components.iter().any(|c| c.name == "PreviousTransform"));

    let loaded = load_from_bytes(&bytes, &registry()).unwrap();
    let mut with_prev = 0;
    for (t, p) in loaded.world.query::<(&Transform, &PreviousTransform)>().iter() {
        assert_eq!(p.0, *t, "starts at its loaded pose");
        with_prev += 1;
    }
    assert_eq!(with_prev, 3);
    assert_eq!(loaded.world.query::<&PreviousTransform>().iter().count(), 3);
}

#[test]
fn only_registered_components_are_saved() {
    let mut world = World::new();
    let e = cube(&mut world, 5.0);
    world.insert_one(e, Spin(1.0)).unwrap();
    let bytes = save_to_bytes(&world, &Environment::default(), &SceneRegistry::with_engine_components()).unwrap();
    assert!(!inspect(&bytes).unwrap().components.iter().any(|c| c.name == "Spin"));
}

#[test]
fn unknown_components_are_skipped_and_reported() {
    let mut world = World::new();
    let e = cube(&mut world, 1.0);
    world.insert_one(e, Spin(0.5)).unwrap(); // Transform + RenderCube + Spin
    world.spawn((Spin(2.0),)); // only an unknown-to-the-loader component

    let bytes = save_to_bytes(&world, &Environment::default(), &registry()).unwrap();
    let loaded = load_from_bytes(&bytes, &SceneRegistry::with_engine_components()).unwrap();

    assert_eq!(loaded.report.unknown_components, vec!["Spin".to_owned()]);
    assert_eq!(loaded.report.entities, 1, "the Spin-only entity has nothing loadable");
    assert_eq!(loaded.world.query::<(&Transform, &RenderCube)>().iter().count(), 1);
}

#[test]
fn changed_component_layouts_are_refused_not_misread() {
    let mut world = World::new();
    let e = cube(&mut world, 1.0);
    world.insert_one(e, Spin(0.5)).unwrap();
    let bytes = save_to_bytes(&world, &Environment::default(), &registry()).unwrap();

    let mut wide = SceneRegistry::with_engine_components();
    wide.register::<SpinWide>();
    match load_from_bytes(&bytes, &wide) {
        Err(SceneError::LayoutMismatch { name, file_stride: 4, expected_stride: 8, .. }) => assert_eq!(name, "Spin"),
        other => panic!("expected stride mismatch, got {:?}", other.err()),
    }

    let mut v2 = SceneRegistry::with_engine_components();
    v2.register::<SpinV2>();
    assert!(matches!(
        load_from_bytes(&bytes, &v2),
        Err(SceneError::LayoutMismatch { file_layout: 1, expected_layout: 2, .. })
    ));
}

#[test]
#[should_panic(expected = "registered twice")]
fn duplicate_component_names_are_rejected() {
    let mut r = SceneRegistry::with_engine_components();
    r.register::<SpinWide>();
    r.register::<Spin>();
}

#[test]
#[should_panic(expected = "zero-sized")]
fn zero_sized_records_are_rejected() {
    SceneRegistry::new().register::<Empty>();
}

#[test]
fn missing_required_chunks_are_reported() {
    let bytes = save_to_bytes(&sample_world(), &Environment::default(), &registry()).unwrap();
    let no_cdic = rebuild(&bytes, |tag, p| (tag != TAG_CDIC).then_some(p), &[]);
    assert!(matches!(load_from_bytes(&no_cdic, &registry()), Err(SceneError::MissingChunk(t)) if t == TAG_CDIC));
    let no_ecst = rebuild(&bytes, |tag, p| (tag != TAG_ECST).then_some(p), &[]);
    assert!(matches!(load_from_bytes(&no_ecst, &registry()), Err(SceneError::MissingChunk(t)) if t == TAG_ECST));
}

#[test]
fn optional_chunks_may_be_absent_or_unknown_and_required_unknown_ones_refuse_the_file() {
    let bytes = save_to_bytes(&sample_world(), &Environment::default(), &registry()).unwrap();
    let future = Tag::new(b"NEWC");

    let without_optionals = rebuild(&bytes, |tag, p| (tag != TAG_ENVR && tag != TAG_META).then_some(p), &[]);
    let loaded = load_from_bytes(&without_optionals, &registry()).unwrap();
    assert!(loaded.environment.is_none());
    assert_eq!(loaded.report.entities, 3);

    let with_unknown_optional = rebuild(&bytes, |_, p| Some(p), &[(future, vec![1, 2, 3], false)]);
    assert_eq!(load_from_bytes(&with_unknown_optional, &registry()).unwrap().report.entities, 3);

    let with_unknown_required = rebuild(&bytes, |_, p| Some(p), &[(future, vec![1, 2, 3], true)]);
    assert!(matches!(
        load_from_bytes(&with_unknown_required, &registry()),
        Err(SceneError::Container(TetveError::UnknownRequiredChunk(t))) if t == future
    ));
}

#[test]
fn newer_scene_layouts_are_refused() {
    let bytes = save_to_bytes(&sample_world(), &Environment::default(), &registry()).unwrap();
    let forged = rebuild(&bytes, patch(TAG_CDIC, |p| p[..4].copy_from_slice(&99u32.to_le_bytes())), &[]);
    assert!(matches!(
        load_from_bytes(&forged, &registry()),
        Err(SceneError::UnsupportedLayout { found: 99, supported }) if supported == SCENE_LAYOUT_VERSION
    ));
}

#[test]
fn forged_table_structure_is_rejected_with_an_error() {
    let bytes = save_to_bytes(&sample_world(), &Environment::default(), &registry()).unwrap();
    // ECST layout: [layout u32][tables u32] then table0: [entities u32][cols u16][rsvd u16]
    // then column0: [dict u16][kind u8][rsvd u8][stride u32][offset u64].
    let cases: [(&str, usize, Vec<u8>); 5] = [
        ("column offset far outside the chunk", 24, u64::MAX.to_le_bytes().to_vec()),
        ("too many entities", 8, u32::MAX.to_le_bytes().to_vec()),
        ("entity count beyond the data", 8, 1_000_000u32.to_le_bytes().to_vec()),
        ("unknown column kind", 18, vec![7]),
        ("dictionary index out of range", 16, 500u16.to_le_bytes().to_vec()),
    ];
    for (what, at, value) in &cases {
        let forged = rebuild(&bytes, patch(TAG_ECST, |p| p[*at..*at + value.len()].copy_from_slice(value)), &[]);
        assert!(
            matches!(load_from_bytes(&forged, &registry()), Err(SceneError::Malformed(_))),
            "{what}: expected Malformed"
        );
    }
    let stride = rebuild(&bytes, patch(TAG_ECST, |p| p[20..24].copy_from_slice(&41u32.to_le_bytes())), &[]);
    assert!(matches!(load_from_bytes(&stride, &registry()), Err(SceneError::Malformed(_))), "stride vs dictionary");
}

#[test]
fn damaged_and_truncated_files_fail_cleanly() {
    let bytes = save_to_bytes(&sample_world(), &Environment::default(), &registry()).unwrap();
    for len in 0..bytes.len() {
        assert!(load_from_bytes(&bytes[..len], &registry()).is_err(), "prefix {len}");
    }
    let mut x: u64 = 0xD1B5_4A32_D192_ED03;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    for _ in 0..3000 {
        let mut damaged = bytes.clone();
        let i = (next() as usize) % damaged.len();
        damaged[i] ^= 1 << (next() % 8);
        let _ = load_from_bytes(&damaged, &registry()); // must return, never panic
    }
}

#[test]
fn large_scene_round_trips() {
    let mut world = World::new();
    for i in 0..100_000 {
        let e = cube(&mut world, i as f32);
        if i % 3 == 0 {
            world.insert_one(e, Spin(i as f32)).unwrap();
        }
    }
    let bytes = save_to_bytes(&world, &Environment::default(), &registry()).unwrap();
    let loaded = load_from_bytes(&bytes, &registry()).unwrap();
    assert_eq!(loaded.report.entities, 100_000);
    assert_eq!(snapshot(&loaded.world), snapshot(&world));
    assert_eq!(loaded.world.query::<&Spin>().iter().count(), 33_334);
}

#[test]
fn inspect_describes_the_file() {
    let bytes = save_to_bytes(&sample_world(), &Environment::default(), &registry()).unwrap();
    let s = inspect(&bytes).unwrap();
    assert_eq!(s.entity_count(), 3);
    assert!(s.has_environment);
    let names: Vec<&str> = s.components.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, vec!["Transform", "RenderCube"]);
    assert_eq!(s.tables.len(), 1);
    assert_eq!(s.tables[0].components, vec!["Transform".to_owned(), "RenderCube".to_owned()]);
    let tags: Vec<Tag> = s.chunks.iter().map(|c| c.tag).collect();
    assert_eq!(tags, vec![TAG_META, TAG_CDIC, TAG_ECST, TAG_ENVR]);
}

#[test]
fn file_round_trip_creates_directories_and_leaves_no_temp_file() {
    let dir = temp_dir("roundtrip");
    let path = dir.join("nested").join("level.tetve");
    let world = sample_world();

    let saved = save_to_file(&path, &world, &Environment::default(), &registry()).unwrap();
    assert_eq!(saved, 3);
    assert!(!dir.join("nested").join("level.tetve.tmp").exists());

    let loaded = load_from_file(&path, &registry()).unwrap();
    assert_eq!(snapshot(&loaded.world), snapshot(&world));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saving_again_replaces_the_previous_file_and_a_missing_file_is_an_io_error() {
    let dir = temp_dir("overwrite");
    let path = dir.join("a.tetve");
    save_to_file(&path, &sample_world(), &Environment::default(), &registry()).unwrap();
    save_to_file(&path, &World::new(), &Environment::default(), &registry()).unwrap();
    assert_eq!(load_from_file(&path, &registry()).unwrap().report.entities, 0);
    assert!(matches!(load_from_file(&dir.join("nope.tetve"), &registry()), Err(SceneError::Io(_))));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Manual measurement: `cargo test -p tests --release perf -- --ignored --nocapture`.
#[test]
#[ignore]
fn perf_200k_entities() {
    let mut world = World::new();
    for i in 0..200_000 {
        cube(&mut world, i as f32);
    }
    let t = std::time::Instant::now();
    let bytes = save_to_bytes(&world, &Environment::default(), &registry()).unwrap();
    let save = t.elapsed();
    let t = std::time::Instant::now();
    let loaded = load_from_bytes(&bytes, &registry()).unwrap();
    let load = t.elapsed();
    println!(
        "200k entities: file {} bytes ({:.1} B/entity), save {save:?}, load {load:?}",
        bytes.len(),
        bytes.len() as f64 / 200_000.0
    );
    assert_eq!(loaded.report.entities, 200_000);
}
