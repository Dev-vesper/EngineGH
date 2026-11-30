//! Workspace test crate: every unit test of the engine lives here and exercises public APIs only.
//! Layout mirrors the crates: `tests/src/<crate>/...`. Run with `cargo test -p tests`.
#![cfg(test)]

mod benchmark;
mod camera;
mod raycast;
mod render;
mod scene;
mod tetve;
mod time;
