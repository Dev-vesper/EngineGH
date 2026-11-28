//! End-to-end render benchmark. The binary (`main.rs`) is a thin CLI over this library so the
//! pure parts (CLI parsing, scenario generation, statistics) can be tested from `tests/`.

pub mod cli;
pub mod orchestrator;
pub mod report;
pub mod runner;
pub mod scenario;
pub mod stats;
