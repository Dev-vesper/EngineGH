//! Scene file dialog: Dear ImGui file browser (no system dialog, no GTK / portal dependency).

use std::path::{Path, PathBuf};

use dear_file_browser::{DialogMode, ExtensionPolicy, FileDialogExt, FileDialogState, FileFilter};
use dear_imgui_rs::{Condition, Ui};
use engine_scene::FILE_EXTENSION;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    Open,
    SaveAs,
}

pub(crate) struct SceneDialog {
    pub purpose: Purpose,
    state: FileDialogState,
}

/// Directory to start in: the folder of the current scene if it exists, else the working dir.
fn start_directory(current: &Path) -> PathBuf {
    current
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .and_then(|d| d.canonicalize().ok())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

impl SceneDialog {
    pub fn open(purpose: Purpose, current: &Path) -> Self {
        let mut state = FileDialogState::new(match purpose {
            Purpose::Open => DialogMode::OpenFile,
            Purpose::SaveAs => DialogMode::SaveFile,
        });
        state.core.set_cwd(start_directory(current));
        state.core.set_filters(vec![FileFilter::from((format!(".{FILE_EXTENSION} scene").as_str(), &[FILE_EXTENSION][..]))]);
        state.core.save_policy.confirm_overwrite = true;
        state.core.save_policy.extension_policy = ExtensionPolicy::AddIfMissing;
        state.open();
        Self { purpose, state }
    }

    /// Draws the dialog. `Some(result)` once it finished: `Some(path)` if a file was chosen,
    /// `None` if it was cancelled.
    pub fn draw(&mut self, ui: &Ui) -> Option<Option<PathBuf>> {
        let title = match self.purpose {
            Purpose::Open => "Open scene",
            Purpose::SaveAs => "Save scene as",
        };
        let mut result = None;
        ui.window(title).size([640.0, 420.0], Condition::FirstUseEver).build(|| {
            if let Some(outcome) = ui.file_browser().show(&mut self.state) {
                // `Err` covers both cancel and a rejected selection: nothing is loaded or written.
                result = Some(outcome.ok().and_then(|selection| selection.paths.into_iter().next()));
            }
        });
        result
    }
}
