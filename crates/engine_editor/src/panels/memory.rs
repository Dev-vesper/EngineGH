use dear_imgui_rs::Ui;
use engine_memory::{ArenaStats, FrameArena, MemoryStats};

fn mib(bytes: usize) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

fn kib(bytes: usize) -> f64 {
    bytes as f64 / 1024.0
}

pub(super) fn draw(ui: &Ui, m: &MemoryStats, frame_arena: ArenaStats, arena: &FrameArena) {
    ui.text(arena.fmt(format_args!("Rust heap:  {:.2} MiB", mib(m.heap_bytes))));
    ui.text(arena.fmt(format_args!("Heap peak:  {:.2} MiB", mib(m.heap_peak_bytes))));
    ui.text(arena.fmt(format_args!("Allocs/s:   {}", m.allocs_per_sec)));
    match m.rss_bytes {
        Some(rss) => {
            ui.text(arena.fmt(format_args!("Process RSS: {:.2} MiB", mib(rss))));
            ui.text_disabled(arena.fmt(format_args!(
                "non-Rust (C++/driver/libs): {:.2} MiB",
                mib(rss.saturating_sub(m.heap_bytes))
            )));
        }
        None => ui.text_disabled("RSS unavailable on this OS"),
    }
    ui.separator();
    ui.text(arena.fmt(format_args!(
        "Frame arena: {:.1} KiB last, {:.1} peak, {:.1} owned",
        kib(frame_arena.last_frame_bytes),
        kib(frame_arena.peak_bytes),
        kib(frame_arena.capacity_bytes)
    )));
}
