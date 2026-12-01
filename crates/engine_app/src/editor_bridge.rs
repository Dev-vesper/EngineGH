//! Applies the requests the editor produced during a frame (see `engine_editor::EditorOutput`).

use std::path::PathBuf;

use engine_editor::{EditorOutput, SceneOp, SelectRequest};
use engine_scene::{spawn_cube, PreviousTransform, RenderCube, Transform};
use glam::Vec3;

use crate::app::EngineApp;
use crate::Game;

impl<G: Game> EngineApp<G> {
    fn notify(&mut self, message: String) {
        log::info!("{message}");
        if let Some(editor) = self.editor.as_mut() {
            editor.notify(message);
        }
    }

    /// Saves to `path`; on success `path` becomes the current scene.
    fn save_scene_to(&mut self, path: PathBuf) {
        let message = match self.engine.save_scene(&path) {
            Ok(n) => {
                let message = format!("Saved {n} entities to {}", path.display());
                self.scene_path = path;
                message
            }
            Err(e) => format!("Save failed: {e}"),
        };
        self.notify(message);
    }

    /// Loads `path`; on success `path` becomes the current scene. A failed load changes nothing.
    fn load_scene_from(&mut self, path: PathBuf) {
        let message = match self.engine.load_scene(&path) {
            Ok(report) => {
                if !report.unknown_components.is_empty() {
                    log::warn!("scene had unknown components (skipped): {:?}", report.unknown_components);
                }
                let message = format!("Loaded {} entities from {}", report.entities, path.display());
                self.scene_path = path;
                message
            }
            Err(e) => format!("Load failed: {e}"),
        };
        self.notify(message);
    }

    pub(crate) fn apply_editor_output(&mut self, out: EditorOutput) {
        if let Some(r) = self.renderer.as_mut() {
            if let Some(vsync) = out.vsync {
                r.set_vsync(vsync);
            }
            if let Some(samples) = out.msaa {
                r.set_msaa(samples);
            }
        }
        if out.reset_camera {
            self.engine.camera = self.initial_camera;
        }
        if out.reset_environment {
            self.engine.env = self.initial_env;
        }
        self.engine.quit |= out.quit;

        // File operations. A load replaces the world, so this frame's entity indices are stale
        // afterwards and the remaining requests are dropped.
        if out.save_scene {
            self.save_scene_to(self.scene_path.clone());
        }
        if let Some(path) = out.save_scene_as {
            self.save_scene_to(path);
        }
        let reload = out.load_scene.then(|| self.scene_path.clone());
        if let Some(path) = out.open_scene.or(reload) {
            self.load_scene_from(path);
            return;
        }

        // Scene indices refer to this frame's `entities` (see `EngineApp::render`).
        let world = &mut self.engine.world;
        let entity_at = |i: usize| self.entities.get(i).copied();
        match out.select {
            SelectRequest::Keep => {}
            SelectRequest::Clear => self.engine.selected = None,
            SelectRequest::Index(i) => self.engine.selected = entity_at(i),
        }
        // A scene edit may override the selection: new objects become selected.
        match out.scene {
            SceneOp::None => {}
            SceneOp::Add { model, color } => {
                self.engine.selected = Some(spawn_cube(world, Transform::from_matrix(model), RenderCube { color }));
            }
            SceneOp::Duplicate(i) => {
                let source = entity_at(i)
                    .and_then(|e| world.query_one_mut::<(&Transform, &RenderCube)>(e).ok())
                    .map(|(t, c)| (*t, *c));
                if let Some((mut transform, cube)) = source {
                    transform.position += Vec3::X; // visible offset from the original
                    self.engine.selected = Some(spawn_cube(world, transform, cube));
                }
            }
            SceneOp::Remove(i) => {
                if let Some(e) = entity_at(i) {
                    let _ = world.despawn(e);
                    self.engine.selected = None;
                }
            }
            SceneOp::Set { index, model, color } => {
                if let Some(e) = entity_at(index) {
                    if let Ok((t, prev, c)) =
                        world.query_one_mut::<(&mut Transform, &mut PreviousTransform, &mut RenderCube)>(e)
                    {
                        *t = Transform::from_matrix(model);
                        prev.0 = *t; // an edit is a teleport, not motion to interpolate
                        c.color = color;
                    }
                }
            }
        }
    }
}
