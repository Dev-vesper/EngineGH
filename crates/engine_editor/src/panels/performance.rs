use dear_imgui_rs::Ui;

use engine_memory::FrameArena;

use crate::stats::FrameStats;

pub(super) fn draw(ui: &Ui, stats: &FrameStats, arena: &FrameArena) {
    ui.text(arena.fmt(format_args!("{:.0} FPS  ({:.2} ms)", stats.fps(), stats.frame_ms())));
    ui.plot_lines("##frametime", stats.history_ms());
}
