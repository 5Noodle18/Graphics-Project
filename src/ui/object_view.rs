//ObjectView: the inspector-style close-up of the selected object.
//Currently a placeholder. Next steps:
//  - build a tiny single-object Scene (no textures, plain lighting) and render it with its own camera framed on the object
//  - object maker: add primitives / point lights, import .obj
//  - texture assignment

use eframe::egui;
use super::state::EditorState;

pub struct ObjectView;

impl ObjectView {
    pub fn new() -> Self {
        ObjectView
    }

    pub fn show(&mut self, ui: &mut egui::Ui, state: &mut EditorState) {
        ui.heading("Object View");
        ui.separator();

        match state.selected_object_index() {
            Some(index) => {
                ui.label(format!("Focused: Object {}", index + 1));
                ui.label("Close-up render goes here.");
            }
            None => {
                ui.label("Click an object in the Scene View to focus it here.");
            }
        }
    }
}