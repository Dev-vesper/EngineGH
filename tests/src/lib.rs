//! Workspace test crate: every unit test of the engine lives here and exercises public APIs only.
//! Layout mirrors the crates: `tests/src/<crate>/...`. Run with `cargo test -p tests`.
#![cfg(test)]

/// Installed so tests can count allocations exactly (`engine_memory::thread_alloc_count`).
#[global_allocator]
static ALLOCATOR: engine_memory::TrackingAllocator = engine_memory::TrackingAllocator;

mod benchmark;
mod camera;
mod memory;
mod raycast;
mod render;
mod scene;
mod tetve;
mod time;
