use engine_render::build_grid;

#[test]
fn grid_vertex_count_matches_capacity_formula() {
    let g = build_grid(100, 10);
    // 200 non-axis indices * 4 vertices + 3 axes * 2 vertices.
    assert_eq!(g.len(), 200 * 4 + 6);
    assert_eq!(g.len() % 2, 0);
}
