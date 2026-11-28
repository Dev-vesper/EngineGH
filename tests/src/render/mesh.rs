use engine_render::unit_cube;
use glam::Vec3;

#[test]
fn cube_triangles_wind_ccw_outward_and_match_normals() {
    let m = unit_cube();
    assert_eq!(m.vertices.len(), 24);
    assert_eq!(m.indices.len(), 36);
    for tri in m.indices.chunks_exact(3) {
        let v = |i: u16| Vec3::from(m.vertices[i as usize].position);
        let (a, b, c) = (v(tri[0]), v(tri[1]), v(tri[2]));
        let face_n = (b - a).cross(c - a).normalize();
        let stored_n = Vec3::from(m.vertices[tri[0] as usize].normal);
        assert!((face_n - stored_n).length() < 1e-5, "winding disagrees with normal");
        assert!(face_n.dot(a) > 0.0, "normal points inward");
    }
}
