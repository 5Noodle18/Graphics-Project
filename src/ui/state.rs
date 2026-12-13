// Shared state every view reads and writes. Views communicate through this.

use std::path::{Path, PathBuf};

use super::camera_controller::CameraController;
use super::selection::LightSelected;
use super::history::{EditKey, EditorHistory, EditorSnapshot};
use crate::{
    scene::Scene,
    scene_catalog::{SceneCatalog, SceneEntry},
    scene_file::{SceneFileError, SceneLoader},
    shape::Shape,
};

pub struct EditorState {
    pub scene: Scene,
    pub scene_catalog: Vec<SceneEntry>,
    pub selected_scene: usize,
    pub selected_camera: usize,
    pub editor_camera: CameraController,
    pub selected_object: Option<usize>,
    pub selected_light: usize,
    pub needs_preview_render: bool,
    pub object_dirty: bool,
    pub filename: String,
    pub scene_filename: String,
    pub scene_load_path: String,
    pub scene_file_status: Option<String>,
    pub pending_scene_overwrite: Option<PathBuf>,
    pub object_status: Option<String>,
    pub render_revision: u64,
    pub wireframe_mode: bool,
    history: EditorHistory,
    pub light_selected: LightSelected,
    pub uniform_scale: bool,
}

impl EditorState {
    pub fn new(scene: Scene, scene_catalog: Vec<SceneEntry>, selected_scene: usize) -> Self {
        let selected_camera = scene.cameras.len().saturating_sub(2);
        let editor_camera = CameraController::from_camera(&scene.cameras[selected_camera]);
        Self {
            scene,
            scene_catalog,
            selected_scene,
            selected_camera,
            editor_camera,
            selected_object: None,
            selected_light: 0,
            needs_preview_render: false,
            object_dirty: false,
            filename: "final_image".to_string(),
            scene_filename: "my_scene".to_string(),
            scene_load_path: "scenes/default/earth.scene.json".to_string(),
            scene_file_status: None,
            pending_scene_overwrite: None,
            object_status: None,
            render_revision: 0,
            wireframe_mode: false,
            history: EditorHistory::default(),
            light_selected: LightSelected::No,
            uniform_scale: false,
        }
    }

    fn editor_snapshot(&self) -> EditorSnapshot {
        EditorSnapshot::capture(&self.scene, self.selected_object, self.selected_light)
    }

    pub fn begin_scene_edit(&mut self, key: EditKey) {
        let snapshot = self.editor_snapshot();
        self.history.checkpoint(key, snapshot);
    }

    pub fn finish_scene_edit(&mut self) {
        self.history.finish_edit();
    }

    pub fn mark_scene_changed(&mut self) {
        self.needs_preview_render = true;
        self.object_dirty = true;
        self.render_revision = self.render_revision.wrapping_add(1);
    }

    pub fn mark_camera_changed(&mut self) {
        self.needs_preview_render = true;
        self.render_revision = self.render_revision.wrapping_add(1);
    }

    pub fn set_wireframe_mode(&mut self, enabled: bool) {
        if self.wireframe_mode == enabled {
            return;
        }
        self.wireframe_mode = enabled;
        self.needs_preview_render = true;
        self.object_dirty = true;
    }

    pub fn toggle_wireframe_mode(&mut self) {
        self.set_wireframe_mode(!self.wireframe_mode);
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn undo(&mut self) -> bool {
        let current = self.editor_snapshot();
        let Some(snapshot) = self.history.undo(current) else {
            return false;
        };
        snapshot.restore(
            &mut self.scene,
            &mut self.selected_object,
            &mut self.selected_light,
        );
        self.normalize_selection();
        self.mark_scene_changed();
        true
    }

    pub fn redo(&mut self) -> bool {
        let current = self.editor_snapshot();
        let Some(snapshot) = self.history.redo(current) else {
            return false;
        };
        snapshot.restore(
            &mut self.scene,
            &mut self.selected_object,
            &mut self.selected_light,
        );
        self.normalize_selection();
        self.mark_scene_changed();
        true
    }

    pub fn add_object(&mut self, object: Box<dyn Shape>) {
        let snapshot = self.editor_snapshot();
        self.history.checkpoint_discrete(snapshot);
        self.scene.scene_objects.push(object);
        self.selected_object = Some(self.scene.scene_objects.len() - 1);

        self.light_selected = LightSelected::No;
        self.mark_scene_changed();
    }

    pub fn remove_selected_object(&mut self) -> bool {
        let Some(index) = self.selected_object_index() else {
            return false;
        };
        let snapshot = self.editor_snapshot();
        self.history.checkpoint_discrete(snapshot);
        self.scene.scene_objects.remove(index);
        self.selected_object = if self.scene.scene_objects.is_empty() {
            None
        } else {
            Some(index.min(self.scene.scene_objects.len() - 1))
        };
        self.mark_scene_changed();
        true
    }

    pub fn current_scene_name(&self) -> &str {
        self.scene_catalog
            .get(self.selected_scene)
            .map(|entry| entry.name.as_str())
            .unwrap_or("Custom Scene")
    }

    pub fn load_scene(&mut self, index: usize) {
        let Some(entry) = self.scene_catalog.get(index).cloned() else {
            self.scene_file_status = Some(format!("Scene index {index} is unavailable."));
            return;
        };
        match entry.load() {
            Ok(scene) => {
                self.selected_scene = index;
                self.replace_scene(scene);
                self.scene_file_status = Some(format!("Loaded {}", entry.path.display()));
            }
            Err(error) => {
                self.scene_file_status = Some(format!("Load failed: {error}"));
            }
        }
    }

    pub fn load_scene_file(&mut self, path: impl AsRef<Path>) -> Result<(), SceneFileError> {
        let path = resolve_scene_file(path.as_ref())?;
        let file = SceneLoader::read_file(&path)?;
        file.validate()?;
        let scene = SceneLoader::load(&path)?;
        let canonical_path = path.canonicalize().unwrap_or(path);
        let entry = SceneEntry {
            name: file.name,
            path: canonical_path.clone(),
        };
        let index = self
            .scene_catalog
            .iter()
            .position(|existing| existing.path == canonical_path)
            .unwrap_or_else(|| {
                self.scene_catalog.push(entry.clone());
                self.scene_catalog.len() - 1
            });
        self.scene_catalog[index] = entry;
        self.selected_scene = index;
        self.replace_scene(scene);
        Ok(())
    }

    pub fn refresh_scene_catalog(&mut self) {
        let current_path = self
            .scene_catalog
            .get(self.selected_scene)
            .map(|entry| entry.path.clone());
        match SceneCatalog::discover_default() {
            Ok(mut entries) => {
                if let Some(current_path) = &current_path {
                    if !entries.iter().any(|entry| &entry.path == current_path) {
                        if let Some(current) = self.scene_catalog.get(self.selected_scene).cloned()
                        {
                            entries.push(current);
                        }
                    }
                }
                self.selected_scene = current_path
                    .as_ref()
                    .and_then(|path| entries.iter().position(|entry| &entry.path == path))
                    .unwrap_or(0);
                let count = entries.len();
                self.scene_catalog = entries;
                self.scene_file_status = Some(format!("Discovered {count} scene files."));
            }
            Err(error) => {
                self.scene_file_status = Some(format!("Scene discovery failed: {error}"));
            }
        }
    }

    pub fn register_saved_scene(&mut self, path: PathBuf) -> Result<(), SceneFileError> {
        let file = SceneLoader::read_file(&path)?;
        file.validate()?;
        let canonical_path = path.canonicalize().unwrap_or(path);
        if let Some(index) = self
            .scene_catalog
            .iter()
            .position(|entry| entry.path == canonical_path)
        {
            self.scene_catalog[index].name = file.name;
        } else {
            self.scene_catalog.push(SceneEntry {
                name: file.name,
                path: canonical_path,
            });
        }
        Ok(())
    }

    pub fn select_camera(&mut self, index: usize) {
        self.selected_camera = index;
        self.editor_camera = CameraController::from_camera(&self.scene.cameras[index]);
        self.mark_camera_changed();
    }

    pub fn selected_object_index(&self) -> Option<usize> {
        self.selected_object
            .filter(|&index| index < self.scene.scene_objects.len())
    }

    fn replace_scene(&mut self, scene: Scene) {
        self.scene = scene;
        self.selected_camera = self.scene.cameras.len().saturating_sub(2);
        self.editor_camera =
            CameraController::from_camera(&self.scene.cameras[self.selected_camera]);
        self.selected_object = None;
        self.selected_light = 0;
        self.light_selected = LightSelected::No;
        self.history.clear();
        self.mark_scene_changed();
    }
}

fn resolve_scene_file(path: &Path) -> Result<PathBuf, SceneFileError> {
    if path.as_os_str().is_empty() {
        return Err(SceneFileError::Invalid(
            "enter a scene JSON path or a scene package folder".to_string(),
        ));
    }

    let path = resolve_input_path(path);
    if !path.exists() {
        return Err(SceneFileError::Invalid(format!(
            "scene path '{}' does not exist",
            path.display()
        )));
    }
    if path.is_file() {
        return Ok(path.canonicalize().unwrap_or(path));
    }
    if !path.is_dir() {
        return Err(SceneFileError::Invalid(format!(
            "scene path '{}' is not a file or folder",
            path.display()
        )));
    }

    let mut scene_files = std::fs::read_dir(&path)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|candidate| {
            candidate
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".scene.json"))
        })
        .collect::<Vec<_>>();
    scene_files.sort();
    match scene_files.len() {
        1 => Ok(scene_files.remove(0)),
        0 => Err(SceneFileError::Invalid(format!(
            "folder '{}' contains no .scene.json file",
            path.display()
        ))),
        count => Err(SceneFileError::Invalid(format!(
            "folder '{}' contains {count} scene files; select one JSON file",
            path.display()
        ))),
    }
}

fn resolve_input_path(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }

    let project_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let candidates = [
        path.to_path_buf(),
        project_root.join(path),
        project_root.join("scenes").join(path),
    ];
    candidates
        .into_iter()
        .find(|candidate| candidate.exists())
        .unwrap_or_else(|| project_root.join(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sphere::Sphere;
    use tempfile::tempdir;

    #[test]
    fn empty_load_path_has_an_actionable_error() {
        let error = resolve_scene_file(Path::new(""))
            .err()
            .expect("an empty path should fail");
        assert!(error.to_string().contains("enter a scene JSON path"));
    }

    #[test]
    fn missing_load_path_reports_the_resolved_path() {
        let error = resolve_scene_file(Path::new("scenes/does-not-exist"))
            .err()
            .expect("a missing path should fail");
        assert!(error.to_string().contains("scenes/does-not-exist"));
        assert!(error.to_string().contains("does not exist"));
    }

    #[test]
    fn package_folder_resolves_its_only_scene_file() {
        let directory = tempdir().unwrap();
        let scene_path = directory.path().join("example.scene.json");
        std::fs::write(&scene_path, "{}").unwrap();
        assert_eq!(resolve_scene_file(directory.path()).unwrap(), scene_path);
    }

    #[test]
    fn object_lifecycle_round_trips_through_undo_and_redo() {
        let scene = Scene::new_main1();
        let original_count = scene.scene_objects.len();
        let mut state = EditorState::new(scene, Vec::new(), 0);

        state.add_object(Box::new(Sphere::new_default()));
        assert_eq!(state.scene.scene_objects.len(), original_count + 1);
        assert_eq!(state.selected_object, Some(original_count));
        assert!(state.undo());
        assert_eq!(state.scene.scene_objects.len(), original_count);
        assert!(state.redo());
        assert_eq!(state.scene.scene_objects.len(), original_count + 1);

        assert!(state.remove_selected_object());
        assert_eq!(state.scene.scene_objects.len(), original_count);
        assert!(state.undo());
        assert_eq!(state.scene.scene_objects.len(), original_count + 1);
    }
}
