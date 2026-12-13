//HierarchyView: two columns, objects on the left and lights on the right. Each row is just "Type N".
//Clicking a row selects it AND focuses the Scene View camera on it; ObjectView and PropertiesView follow the selection.
//Rows highlight (and scroll into view) when the selection changes elsewhere, e.g. a click in the Scene View.

use std::collections::HashMap;

use eframe::egui::{self, RichText};

use crate::{plane::Plane, poly_mesh::PolyMesh, shape::Shape, sphere::Sphere};
use super::{selection::Selection, state::EditorState};

pub struct HierarchyView {
    last_selection: Selection, //to notice selection changes made by other views
}

impl HierarchyView {
    pub fn new() -> Self {
        Self { 
            last_selection: Selection::None //instantiate with nothing
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, state: &mut EditorState) {
        ui.heading("Hierarchy");
        ui.separator();

        let current = state.selection();
        let scroll_to_selection = current != self.last_selection;
        self.last_selection = current;
        let mut clicked: Option<Selection> = None;

        ui.columns(2, |columns| {
            //objects
            columns[0].label(RichText::new("Objects").strong());
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(&mut columns[0], |ui| {
                    let mut counts: HashMap<&'static str, usize> = HashMap::new();
                    for (index, object) in state.scene.scene_objects.iter().enumerate() {
                        let kind = object_kind(object.as_ref());
                        let number = counts.entry(kind).or_insert(0);
                        *number += 1;
                        row(
                            ui,
                            &format!("{kind} {number}"),
                            Selection::Object(index),
                            current,
                            scroll_to_selection,
                            &mut clicked,
                        );
                    }
                });

            //lights (the ambient light isn't a point light, but it lives in this column)
            columns[1].label(RichText::new("Lights").strong());
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(&mut columns[1], |ui| {
                    for index in 0..state.scene.scene_lights.len() {
                        row(
                            ui,
                            &format!("Light {}", index + 1),
                            Selection::Light(index),
                            current,
                            scroll_to_selection,
                            &mut clicked,
                        );
                    }
                    row(
                        ui,
                        "Ambient Light",
                        Selection::Ambient,
                        current,
                        scroll_to_selection,
                        &mut clicked,
                    );
                });
        });

        if let Some(selection) = clicked {
            state.select_and_focus(selection);
        }
    }
}

//helper
fn row(
    ui: &mut egui::Ui,
    label: &str,
    target: Selection,
    current: Selection,
    scroll_to_selection: bool,
    clicked: &mut Option<Selection>,
    ) {
    let is_selected = current == target;
    let response = ui.selectable_label(is_selected, label);
    if is_selected && scroll_to_selection {
        response.scroll_to_me(None);
    }
    if response.clicked() {
        *clicked = Some(target);
    }
}

//Display type of a shape. Uses as_any like object_view.rs does; could move to a Shape::kind() method later.
fn object_kind(object: &dyn Shape) -> &'static str {
    let any = object.as_any();
    if any.is::<Sphere>() {
        "Sphere"
    } else if any.is::<Plane>() {
        "Plane"
    } else if any.is::<PolyMesh>() {
        "Mesh"
    } else {
        "Object"
    }
}