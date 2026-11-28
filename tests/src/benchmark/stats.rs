use benchmark::stats::{distribution, fps_1pct_low};

#[test]
fn nearest_rank_percentiles() {
    let v: Vec<f64> = (1..=100).map(f64::from).collect();
    let d = distribution(&v);
    assert_eq!(d.p50, 50.0);
    assert_eq!(d.p95, 95.0);
    assert_eq!(d.p99, 99.0);
    assert_eq!((d.min, d.max), (1.0, 100.0));
    assert!((d.mean - 50.5).abs() < 1e-12);
}

#[test]
fn single_sample() {
    let d = distribution(&[7.0]);
    assert_eq!((d.min, d.p50, d.p99, d.max, d.std_dev), (7.0, 7.0, 7.0, 7.0, 0.0));
}

#[test]
fn one_percent_low_uses_slowest_frames() {
    let mut v = vec![10.0; 99];
    v.push(100.0);
    assert!((fps_1pct_low(&v) - 10.0).abs() < 1e-9); // slowest 1% = the single 100 ms frame
}
