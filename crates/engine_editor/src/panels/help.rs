use dear_imgui_rs::Ui;

pub(super) fn draw(ui: &Ui) {
    ui.text("Left click          select object");
    ui.text("Right mouse (hold)  look around");
    ui.text("Esc                 release mouse / quit");
    ui.text("W A S D             move");
    ui.text("Space / Ctrl        up / down");
    ui.text("Shift               fast");
    ui.text("F1                  show / hide editor");
    ui.text("F5 / F9             save / reload current scene");
    ui.text("Engine menu         open / save as (file dialog)");
    ui.separator();
    ui.text_disabled("While the mouse is captured (right button held) the UI ignores it.");
}
