use std::path::Path;

use engine_scene::{load_from_file, save_to_file, LoadReport, SceneError};

use crate::Engine;

impl Engine {
    /// Writes the world and environment to `path`; returns the number of saved entities.
    /// Only components registered in [`Engine::registry`] are saved.
    pub fn save_scene(&self, path: &Path) -> Result<usize, SceneError> {
        save_to_file(path, &self.world, &self.env, &self.registry)
    }

    /// Replaces the world (and the environment, if the file has one) with the file's content.
    /// Atomic: on error nothing changes. Old `Entity` handles become invalid; the selection is
    /// cleared.
    pub fn load_scene(&mut self, path: &Path) -> Result<LoadReport, SceneError> {
        let loaded = load_from_file(path, &self.registry)?;
        self.world = loaded.world;
        if let Some(env) = loaded.environment {
            self.env = env;
        }
        self.selected = None;
        Ok(loaded.report)
    }
}
