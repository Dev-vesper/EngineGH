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
