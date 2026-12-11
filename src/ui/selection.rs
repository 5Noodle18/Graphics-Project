//Unified selection: what the Hierarchy, Scene View, Object View and Properties all agree is "selected".

//It is stored in the fields EditorState already had (selected_object / selected_light) plus `light_selected`,
//so history.rs (undo snapshots) keeps working untouched.
//INVARIANT: selected_object is Some only while light_selected == No. Always change selection through select().

use super::state::EditorState;

const LIGHT_FOCUS_DISTANCE: f32 = 6.0;  //distance to set from cam

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
// The idea is that the UI either selects nothing, 
// an object (from scene.scene_objects), 
// a light (from scene.scene_lights) 
// or an ambient light
    None,
    Object(usize),
    Light(usize),
    Ambient,
}

impl Selection {
    pub fn from_object(index: Option<usize>) -> Self {
        index.map_or(Selection::None, Selection::Object)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LightSelected {
    #[default]
    No,
    Point,   //the light at EditorState::selected_light
    Ambient,
}

impl EditorState {
    //What is selected right now (indices are validated against the scene).
    pub fn selection(&self) -> Selection {
        if let Some(index) = self.selected_object_index() {
            return Selection::Object(index);
        }
        match self.light_selected {
            LightSelected::Point if self.selected_light < self.scene.scene_lights.len() => {
                Selection::Light(self.selected_light)
            }
            LightSelected::Ambient => Selection::Ambient,
            _ => Selection::None,
        }
    }

    //Change the selection WITHOUT moving the camera (used for clicks in the Scene View).
    pub fn select(&mut self, selection: Selection) {
        if self.selection() == selection {
            return;
        }
        match selection {
            Selection::None => {
                self.selected_object = None;
                self.light_selected = LightSelected::No;
            }
            Selection::Object(index) => {
                self.selected_object = Some(index);
                self.light_selected = LightSelected::No;
            }
            Selection::Light(index) => {
                self.selected_object = None;
                self.selected_light = index;
                self.light_selected = LightSelected::Point;
            }
            Selection::Ambient => {
                self.selected_object = None;
                self.light_selected = LightSelected::Ambient;
            }
        }
        self.object_dirty = true; //ObjectView re-targets
    }

    //Change the selection AND frame it in the Scene View (used for Hierarchy clicks).
    pub fn select_and_focus(&mut self, selection: Selection) {
        self.select(selection);
        self.focus_selection();
    }

    //Same as pressing F: move the editor camera to the selection. The ambient light has no position, so it's a no-op.
    pub fn focus_selection(&mut self) {
        let target = match self.selection() {
            Selection::Object(index) => {
                let object = &self.scene.scene_objects[index];
                let transform = object.get_transform();
                Some(
                    object
                        .world_bounds()
                        .map(|bounds| (bounds.center(), (bounds.radius() * 4.0).max(2.0)))
                        .unwrap_or_else(|| {
                            (
                                transform.get_translation(),
                                (transform.get_scale().max_element() * 4.0).max(2.0),
                            )
                        }),
                )
            }
            Selection::Light(index) => Some((
                self.scene.scene_lights[index].get_position(),
                LIGHT_FOCUS_DISTANCE,
            )),
            Selection::Ambient | Selection::None => None,
        };
        if let Some((point, distance)) = target {
            self.editor_camera.focus(point, distance);
            self.mark_camera_changed();
        }
    }

    //After undo/redo restores selected_object / selected_light, make the extra flag agree with them.
    pub(super) fn normalize_selection(&mut self) {
        if self.selected_object_index().is_some() {
            self.light_selected = LightSelected::No;
        } else if self.light_selected == LightSelected::Point
            && self.selected_light >= self.scene.scene_lights.len()
        {
            self.light_selected = LightSelected::No;
        }
    }
}