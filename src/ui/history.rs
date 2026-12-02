use crate::scene::{Scene, SceneSnapshot};

const DEFAULT_HISTORY_LIMIT: usize = 64;

#[derive(Clone)]
pub struct EditorSnapshot {
    scene: SceneSnapshot,
    selected_object: Option<usize>,
    selected_light: usize,
}

impl EditorSnapshot {
    pub fn capture(
        scene: &Scene,
        selected_object: Option<usize>,
        selected_light: usize,
    ) -> Self {
        Self {
            scene: scene.snapshot(),
            selected_object,
            selected_light,
        }
    }

    pub fn restore(
        self,
        scene: &mut Scene,
        selected_object: &mut Option<usize>,
        selected_light: &mut usize,
    ) {
        scene.restore(self.scene);
        *selected_object = self.selected_object;
        *selected_light = self.selected_light;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKey {
    Transform(usize),
    Material(usize),
    AmbientLight,
    PointLight(usize),
    SkyColor,
    ObjectLifecycle,
}

pub struct EditorHistory {
    undo: Vec<EditorSnapshot>,
    redo: Vec<EditorSnapshot>,
    active_edit: Option<EditKey>,
    limit: usize,
}

impl Default for EditorHistory {
    fn default() -> Self {
        Self::new(DEFAULT_HISTORY_LIMIT)
    }
}

impl EditorHistory {
    pub fn new(limit: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            active_edit: None,
            limit: limit.max(1),
        }
    }

    pub fn checkpoint(&mut self, key: EditKey, before: EditorSnapshot) {
        if self.active_edit == Some(key) {
            return;
        }
        self.push_undo(before);
        self.redo.clear();
        self.active_edit = Some(key);
    }

    pub fn checkpoint_discrete(&mut self, before: EditorSnapshot) {
        self.finish_edit();
        self.push_undo(before);
        self.redo.clear();
    }

    pub fn finish_edit(&mut self) {
        self.active_edit = None;
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.active_edit = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self, current: EditorSnapshot) -> Option<EditorSnapshot> {
        self.finish_edit();
        let previous = self.undo.pop()?;
        self.redo.push(current);
        Some(previous)
    }

    pub fn redo(&mut self, current: EditorSnapshot) -> Option<EditorSnapshot> {
        self.finish_edit();
        let next = self.redo.pop()?;
        self.push_undo(current);
        Some(next)
    }

    fn push_undo(&mut self, snapshot: EditorSnapshot) {
        if self.undo.len() == self.limit {
            self.undo.remove(0);
        }
        self.undo.push(snapshot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{scene::Scene, shape::Shape};

    fn snapshot(scene: &Scene) -> EditorSnapshot {
        EditorSnapshot::capture(scene, None, 0)
    }

    #[test]
    fn repeated_continuous_edits_create_one_undo_entry() {
        let scene = Scene::new_main1();
        let mut history = EditorHistory::new(8);
        history.checkpoint(EditKey::SkyColor, snapshot(&scene));
        history.checkpoint(EditKey::SkyColor, snapshot(&scene));
        assert!(history.undo(snapshot(&scene)).is_some());
        assert!(!history.can_undo());
    }

    #[test]
    fn new_edit_discards_redo_history() {
        let scene = Scene::new_main1();
        let mut history = EditorHistory::new(8);
        history.checkpoint_discrete(snapshot(&scene));
        history.undo(snapshot(&scene)).unwrap();
        assert!(history.can_redo());
        history.checkpoint_discrete(snapshot(&scene));
        assert!(!history.can_redo());
    }

    #[test]
    fn snapshot_restores_removed_object() {
        let mut scene = Scene::new_main1();
        let original_len = scene.scene_objects.len();
        let saved = snapshot(&scene);
        scene.scene_objects.pop();
        let mut selected = None;
        let mut selected_light = 0;
        saved.restore(&mut scene, &mut selected, &mut selected_light);
        assert_eq!(scene.scene_objects.len(), original_len);
        assert!(scene.scene_objects.iter().all(|object| {
            let _: &dyn Shape = object.as_ref();
            true
        }));
    }
}
