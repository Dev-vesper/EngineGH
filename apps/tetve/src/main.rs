//! `tetve` command line inspector for `.tetve` files.
//!
//! ```text
//! tetve info   <file>   chunk table, component dictionary, entity tables (verifies checksums)
//! tetve verify <file>   exit code 0 if the file is intact, 1 otherwise
//! ```

use std::process::ExitCode;

use engine_scene::{inspect, TAG_ECST};
use engine_tetve::{Compression, Container};

const USAGE: &str = "usage: tetve <info|verify> <file.tetve>";

fn describe(c: Compression) -> String {
    match c {
        Compression::None => "none".to_owned(),
        Compression::Lz4 => "lz4".to_owned(),
        Compression::Unknown(code) => format!("unknown({code})"),
    }
}

fn run(command: &str, path: &str) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let container = Container::parse(&bytes).map_err(|e| e.to_string())?;
    container.verify_all().map_err(|e| e.to_string())?;

    // Scene files get a deeper structural validation than the container alone.
    let scene = if container.find(TAG_ECST).is_some() { Some(inspect(&bytes).map_err(|e| e.to_string())?) } else { None };
    if command == "verify" {
        return Ok(());
    }

    let (major, minor) = container.version();
    println!("{path}");
    println!("  container v{major}.{minor}, {} bytes, {} chunks", bytes.len(), container.chunks().len());
    println!("  {:<5} {:<9} {:>10} {:>10} {:>7} {:>10}", "tag", "storage", "stored", "raw", "ratio", "crc32");
    for c in container.chunks() {
        let ratio = if c.raw_len > 0 { c.stored_len as f64 / c.raw_len as f64 } else { 1.0 };
        println!(
            "  {:<5} {:<9} {:>10} {:>10} {:>6.0}% {:>10x}{}",
            c.tag.to_string(),
            describe(c.compression),
            c.stored_len,
            c.raw_len,
            ratio * 100.0,
            c.crc32,
            if c.required { "  required" } else { "" }
        );
    }

    if let Some(s) = scene {
        println!("  scene: {} entities in {} tables, environment: {}", s.entity_count(), s.tables.len(), s.has_environment);
        println!("  components:");
        for comp in &s.components {
            println!("    {:<20} {:>4} B/record  layout v{}", comp.name, comp.stride, comp.layout_version);
        }
        println!("  tables:");
        for (i, t) in s.tables.iter().enumerate() {
            println!("    #{i}: {:>9} entities  [{}]", t.entities, t.components.join(", "));
        }
    }
    println!("  OK: all checksums verified");
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [command, path] = args.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if command != "info" && command != "verify" {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    match run(command, path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
