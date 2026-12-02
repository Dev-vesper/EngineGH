use benchmark::cli::{parse, Cli};

fn p(s: &str) -> Result<Cli, String> {
    parse(s.split_whitespace().map(String::from))
}

#[test]
fn cross_product() {
    let cli = p("--instances 10,20 --msaa 1,4 --vsync on,off").unwrap();
    assert_eq!(cli.matrix.scenarios().len(), 8);
}

#[test]
fn rejects_bad_input() {
    assert!(p("--msaa 3").is_err());
    assert!(p("--instances 0").is_err());
    assert!(p("--vsync maybe").is_err());
    assert!(p("--bogus 1").is_err());
    assert!(p("--child --instances 1,2").is_err());
}

#[test]
fn allocation_budget_flag_is_parsed_and_validated() {
    assert_eq!(p("--max-allocs-per-frame 150.5").unwrap().matrix.max_allocs_per_frame, Some(150.5));
    assert_eq!(p("").unwrap().matrix.max_allocs_per_frame, None);
    assert!(p("--max-allocs-per-frame -1").is_err());
    assert!(p("--max-allocs-per-frame lots").is_err());
    assert!(p("--max-allocs-per-frame NaN").is_err());
}
