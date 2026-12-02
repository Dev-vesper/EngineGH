use benchmark::report::{
    budget_violations, Distribution, Measurements, MemoryReport, Report, ScenarioReport, ScenarioSpec, SCHEMA_VERSION,
};

fn distribution() -> Distribution {
    Distribution { mean: 1.0, std_dev: 0.0, min: 1.0, p50: 1.0, p95: 1.0, p99: 1.0, max: 1.0 }
}

fn result(instances: u32, gui: bool, allocs_per_frame: f64) -> ScenarioReport {
    ScenarioReport {
        scenario: ScenarioSpec { instances, msaa_samples: 4, vsync: false, gui },
        measurements: Some(Measurements {
            effective_msaa_samples: 4,
            warmup_frames: 1,
            frames: 1,
            skipped_frames: 0,
            duration_s: 1.0,
            fps_avg: 1.0,
            fps_1pct_low: 1.0,
            frame_interval_ms: distribution(),
            render_call_ms: distribution(),
            memory: MemoryReport {
                heap_end_bytes: 0,
                heap_peak_bytes: 0,
                alloc_count: 0,
                rss_end_bytes: None,
                rss_peak_bytes: None,
                heap_start_bytes: 0,
                heap_growth_bytes: 0,
                allocs_per_frame,
                rss_growth_bytes: None,
            },
        }),
        error: None,
    }
}

fn report(results: Vec<ScenarioReport>) -> Report {
    Report {
        schema_version: SCHEMA_VERSION,
        benchmark_version: "test".into(),
        timestamp_unix: 0,
        environment: None,
        results,
    }
}

#[test]
fn only_scenarios_over_the_budget_are_reported() {
    let r = report(vec![result(1000, false, 100.0), result(1000, true, 250.0), result(5000, true, 150.0)]);
    let v = budget_violations(&r, 150.0);
    assert_eq!(v.len(), 1, "150.0 is within a 150.0 budget; 250.0 is not: {v:?}");
    assert!(v[0].contains("gui=true") && v[0].contains("250.0"));
    assert!(budget_violations(&r, 300.0).is_empty());
    assert_eq!(budget_violations(&r, 0.0).len(), 3);
}

#[test]
fn failed_scenarios_are_not_budget_violations() {
    let mut failed = result(1000, false, 0.0);
    failed.measurements = None;
    failed.error = Some("boom".into());
    assert!(budget_violations(&report(vec![failed]), 0.0).is_empty());
}
