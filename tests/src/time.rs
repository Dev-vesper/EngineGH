use engine_time::{FixedTimestep, SimControl};

#[test]
fn exact_multiples_run_exact_steps() {
    let mut t = FixedTimestep::new(50.0, 5); // 0.02 s step
    assert_eq!(t.advance(0.04 + 1e-9).steps, 2);
}

#[test]
fn alpha_is_fraction_of_a_step() {
    let mut t = FixedTimestep::new(100.0, 5); // 10 ms
    let p = t.advance(0.015);
    assert_eq!(p.steps, 1);
    assert!((p.alpha - 0.5).abs() < 1e-4);
}

#[test]
fn small_frames_accumulate() {
    let mut t = FixedTimestep::new(100.0, 5);
    let total: u32 = (0..10).map(|_| t.advance(0.004).steps).sum(); // 40 ms
    assert_eq!(total, 4);
}

#[test]
fn step_count_independent_of_frame_chunking() {
    let run = |dt: f64| {
        let mut t = FixedTimestep::new(60.0, 100);
        (0..(10.0 / dt) as usize).map(|_| t.advance(dt).steps as u64).sum::<u64>()
    };
    let (a, b) = (run(1.0 / 144.0), run(1.0 / 30.0));
    assert!((a as i64 - b as i64).abs() <= 1, "{a} vs {b}");
    assert!((a as i64 - 600).abs() <= 1);
}

#[test]
fn spiral_of_death_is_clamped_and_reported() {
    let mut t = FixedTimestep::new(60.0, 5);
    let p = t.advance(1.0); // one second stall
    assert_eq!(p.steps, 5);
    assert!(p.dropped_seconds > 0.85, "dropped {}", p.dropped_seconds);
    assert!((0.0..=1.0).contains(&p.alpha));
    let next = t.advance(1.0 / 60.0);
    assert!(next.steps <= 1, "backlog must not carry over");
}

#[test]
fn negative_dt_is_ignored() {
    let mut t = FixedTimestep::new(60.0, 5);
    assert_eq!(t.advance(-1.0).steps, 0);
}

#[test]
fn sim_control_pause_and_single_step() {
    let mut sim = SimControl::default();
    assert!(sim.should_step());
    sim.paused = true;
    assert!(!sim.should_step());
    sim.request_step();
    assert!(sim.should_step(), "one step granted");
    assert!(!sim.should_step(), "and only one");
    sim.paused = false;
    sim.request_step(); // ignored while running
    sim.paused = true;
    assert!(!sim.should_step());
}
