//PropertiesView: transform + material of the selected object, plus scene-level lighting/sky and the final render button.

use eframe::egui;
use glam::{EulerRot, Quat, Vec3};

use super::{history::EditKey, state::EditorState, selection::Selection};
use crate::{
    color::Color,
    scene_file::{SceneFileError, SceneSaver},
    ui::gizmo::scale::linked_scale,
};

pub struct PropertiesView {
    //Rotation is edited as Euler degrees. Re-deriving Euler angles from the quaternion every frame makes
    //the numbers jump around, so we cache them and only re-derive when the selection changes.
    euler_for: Option<usize>,
    euler_deg: Vec3,
}

impl PropertiesView {
    pub fn new() -> Self {
        Self {
            euler_for: None,
            euler_deg: Vec3::ZERO,
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, state: &mut EditorState) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Properties");
            ui.separator();

            match state.selection() {
                //prints the object properties (transform and material)
                Selection::Object(index) => {
                    self.transform_section(ui, state, index);
                    ui.separator();
                    Self::material_section(ui, state, index);
                }
                //print the light properties instead
                Selection::Light(index) => Self::light_section(ui, state, index),
                Selection::Ambient => Self::ambient_section(ui, state),
                Selection::None => {
                    ui.label("Select an object to view its properties. View the background by default.");
                    Self::sky_section(ui, state)
                },
            }

            ui.separator();
            Self::scene_file_section(ui, state);
        });
    }

    fn transform_section(&mut self, ui: &mut egui::Ui, state: &mut EditorState, index: usize) {
        ui.label("Transform");

        let transform = *state.scene.scene_objects[index].get_transform();
        let mut position = transform.get_translation();
        let mut scale = transform.get_scale();

        /* 
        if self.euler_for != Some(index) {
            let (y, x, z) = transform.get_rotation().to_euler(EulerRot::YXZ);
            self.euler_deg = Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees());
            self.euler_for = Some(index);
        } */

       let cached = Quat::from_euler(
                EulerRot::YXZ,
                self.euler_deg.y.to_radians(),
                self.euler_deg.x.to_radians(),
                self.euler_deg.z.to_radians(),
            );
        let stale = self.euler_for != Some(index) ||    //stale if index changed
            cached.dot(transform.get_rotation()).abs() < 0.999999;  //or if dot no longer == 1

        if stale {
            //goto helper for positions
            let moved = vec3_row(ui, "Position", &mut position, 0.05);
            //goto helper for rotations
            let rotated = vec3_row(ui, "Rotation", &mut self.euler_deg, 0.5);
            //goto helper for scales, determine uniformity here
            let scale_before = scale;
            let scaled = vec3_row(ui, "Scale", &mut scale, 0.01);
            if scaled && state.uniform_scale {
                scale = linked_scale(scale_before, scale);
            }
            ui.toggle_value(&mut state.uniform_scale, "\u{1F517} Uniform");

            if moved || rotated || scaled {
                state.begin_scene_edit(EditKey::Transform(index));
                let object = &mut state.scene.scene_objects[index];
                let t = object.get_transform_mut();
                t.set_translation(position);
                t.set_scale(scale);
                t.set_rotation(Quat::from_euler(
                    EulerRot::YXZ,
                    self.euler_deg.y.to_radians(),
                    self.euler_deg.x.to_radians(),
                    self.euler_deg.z.to_radians(),
                ));
                state.mark_scene_changed();
            }
        }
    }

    fn material_section(ui: &mut egui::Ui, state: &mut EditorState, index: usize) {
        ui.label("Material");
        let mut material = state.scene.scene_objects[index].get_mat();
        let mut changed = false;

        let color = material.get_color();
        let mut rgb = [color.r, color.g, color.b];
        if ui.color_edit_button_rgb(&mut rgb).changed() {
            material.set_color(Color::new(rgb[0], rgb[1], rgb[2]));
            changed = true;
        }

        let mut diffuse = material.get_diffuse();
        if ui
            .add(egui::Slider::new(&mut diffuse, 0.0..=1.0).text("Diffuse"))
            .changed()
        {
            material.set_diffuse(diffuse);
            changed = true;
        }

        let mut specular = material.get_specular();
        if ui
            .add(egui::Slider::new(&mut specular, 0.0..=1.0).text("Specular"))
            .changed()
        {
            material.set_specular(specular);
            changed = true;
        }

        let mut phong = material.get_phong();
        if ui
            .add(egui::Slider::new(&mut phong, 0.0..=100.0).text("Phong"))
            .changed()
        {
            material.set_phong(phong);
            changed = true;
        }

        if changed {
            state.begin_scene_edit(EditKey::Material(index));
            state.scene.scene_objects[index].set_mat(material);
            state.mark_scene_changed();
        }
    }

    /*
    fn scene_section(ui: &mut egui::Ui, state: &mut EditorState) {
        ui.label("Lighting");

        let mut ambient = state.scene.ambient_light.get_intensity();
        if ui
            .add(egui::Slider::new(&mut ambient, 0.0..=1.0).text("Ambient"))
            .changed()
        {
            state.begin_scene_edit(EditKey::AmbientLight);
            state.scene.ambient_light.set_intensity(ambient);
            state.mark_scene_changed();
        }

        if !state.scene.scene_lights.is_empty() {
            state.selected_light = state.selected_light.min(state.scene.scene_lights.len() - 1);
            let mut next_light = state.selected_light;
            egui::ComboBox::from_label("Light")
                .selected_text(format!("Light {}", next_light + 1))
                .show_ui(ui, |ui| {
                    for index in 0..state.scene.scene_lights.len() {
                        ui.selectable_value(&mut next_light, index, format!("Light {}", index + 1));
                    }
                });
            state.selected_light = next_light;

            let mut light = state.scene.scene_lights[state.selected_light];
            let mut changed = false;

            let mut intensity = light.get_intensity();
            if ui
                .add(egui::Slider::new(&mut intensity, 0.0..=3.0).text("Light Intensity"))
                .changed()
            {
                light.set_intensity(intensity);
                changed = true;
            }

            let color = light.get_base_color();
            let mut rgb = [color.r, color.g, color.b];
            if ui.color_edit_button_rgb(&mut rgb).changed() {
                light.set_color(Color::new(rgb[0], rgb[1], rgb[2]));
                changed = true;
            }

            if changed {
                state.begin_scene_edit(EditKey::PointLight(state.selected_light));
                state.scene.scene_lights[state.selected_light] = light;
                state.mark_scene_changed();
            }
        }

        ui.label("Sky color");
        let mut sky = [
            state.scene.sky_color.r,
            state.scene.sky_color.g,
            state.scene.sky_color.b,
        ];
        if ui.color_edit_button_rgb(&mut sky).changed() {
            state.begin_scene_edit(EditKey::SkyColor);
            state.scene.sky_color = Color::new(sky[0], sky[1], sky[2]);
            state.mark_scene_changed();
        }
    }
    */

    fn light_section(ui: &mut egui::Ui, state: &mut EditorState, index: usize) {
        ui.label(format!("Light {}", index + 1));
        let mut light = state.scene.scene_lights[index];
        let mut changed = false;

        let mut position = light.get_position();
        if vec3_row(ui, "Position", &mut position, 0.05) {
            light.set_position(position);
            changed = true;
        }
        let mut intensity = light.get_intensity();
        if ui.add(egui::Slider::new(&mut intensity, 0.0..=3.0).text("Intensity")).changed() {
            light.set_intensity(intensity);
            changed = true;
        }
        let color = light.get_base_color();
        let mut rgb = [color.r, color.g, color.b];
        if ui.color_edit_button_rgb(&mut rgb).changed() {
            light.set_color(Color::new(rgb[0], rgb[1], rgb[2]));
            changed = true;
        }
        if changed {
            state.begin_scene_edit(EditKey::PointLight(index));
            state.scene.scene_lights[index] = light;
            state.mark_scene_changed();
        }
    }

    fn ambient_section(ui: &mut egui::Ui, state: &mut EditorState) {
        ui.label("Ambient Light");
        let mut changed = false;
        let mut intensity = state.scene.ambient_light.get_intensity();
        let mut ambient = state.scene.ambient_light;
        if ui.add(egui::Slider::new(&mut intensity, 0.0..=1.0).text("Intensity")).changed() {
            ambient.set_intensity(intensity);
            changed = true;
        }
        let color = ambient.get_base_color();
        let mut rgb = [color.r, color.g, color.b];
        if ui.color_edit_button_rgb(&mut rgb).changed() {
            ambient.set_color(Color::new(rgb[0], rgb[1], rgb[2]));
            changed = true;
        }
        if changed {
            state.begin_scene_edit(EditKey::AmbientLight);
            state.scene.ambient_light = ambient;
            state.mark_scene_changed();
        }
    }

    fn sky_section(ui: &mut egui::Ui, state: &mut EditorState) {
        ui.label("Nothing selected. Pick an object or light in the Hierarchy or Scene View.");
        ui.separator();
        ui.label("Sky color");
        let mut sky = [state.scene.sky_color.r, state.scene.sky_color.g, state.scene.sky_color.b];
        if ui.color_edit_button_rgb(&mut sky).changed() {
            state.begin_scene_edit(EditKey::SkyColor);
            state.scene.sky_color = Color::new(sky[0], sky[1], sky[2]);
            state.mark_scene_changed();
        }
    }

    fn scene_file_section(ui: &mut egui::Ui, state: &mut EditorState) {
        ui.label("Scene File");
        ui.horizontal(|ui| {
            ui.label("Load path:");
            ui.add(
                egui::TextEdit::singleline(&mut state.scene_load_path)
                    .hint_text("scenes/my_scene or scenes/my_scene/my_scene.scene.json"),
            );
        });
        if ui.button("Load Scene File").clicked() {
            let path = state.scene_load_path.trim().to_string();
            state.scene_file_status = Some(match state.load_scene_file(&path) {
                Ok(()) => format!("Loaded {path}"),
                Err(error) => format!("Load failed: {error}"),
            });
        }

        ui.separator();
        ui.label("Save portable scene package");
        ui.horizontal(|ui| {
            ui.label("File name:");
            ui.text_edit_singleline(&mut state.scene_filename);
        });

        if ui.button("Save Scene File").clicked() {
            let stem = state.scene_filename.trim();
            if stem.is_empty() {
                state.scene_file_status = Some("Enter a scene file name.".to_string());
            } else if std::path::Path::new(stem).file_name() != Some(std::ffi::OsStr::new(stem)) {
                state.scene_file_status =
                    Some("Use a file name without directory separators.".to_string());
            } else {
                let package_name = if let Some(stem) = stem.strip_suffix(".scene.json") {
                    stem.to_string()
                } else {
                    stem.to_string()
                };
                if package_name.is_empty() {
                    state.scene_file_status = Some("Enter a scene file name.".to_string());
                } else {
                    let path = std::path::Path::new("scenes")
                        .join(&package_name)
                        .join(format!("{package_name}.scene.json"));
                    state.scene_file_status = Some(match save_scene_package(
                        state,
                        &package_name,
                        &path,
                        false,
                    ) {
                        Ok(()) => {
                            state.pending_scene_overwrite = None;
                            format!("Saved portable package at {}", path.display())
                        }
                        Err(SceneFileError::AlreadyExists(_)) => {
                            state.pending_scene_overwrite = Some(path.clone());
                            format!(
                                "{} already exists. Confirm overwrite below or choose another name.",
                                path.display()
                            )
                        }
                        Err(error) => format!("Save failed: {error}"),
                    });
                }
            }
        }

        if let Some(path) = state.pending_scene_overwrite.clone() {
            ui.colored_label(
                egui::Color32::YELLOW,
                format!("Existing scene: {}", path.display()),
            );
            ui.horizontal(|ui| {
                if ui.button("Overwrite Existing Scene").clicked() {
                    let package_name = path
                        .parent()
                        .and_then(|parent| parent.file_name())
                        .and_then(|name| name.to_str())
                        .unwrap_or("scene")
                        .to_string();
                    state.scene_file_status = Some(match save_scene_package(
                        state,
                        &package_name,
                        &path,
                        true,
                    ) {
                        Ok(()) => {
                            state.pending_scene_overwrite = None;
                            format!("Overwrote portable package at {}", path.display())
                        }
                        Err(error) => format!("Overwrite failed: {error}"),
                    });
                }
                if ui.button("Cancel Overwrite").clicked() {
                    state.pending_scene_overwrite = None;
                    state.scene_file_status = Some("Overwrite canceled.".to_string());
                }
            });
        }

        if let Some(status) = &state.scene_file_status {
            ui.label(status);
        }
    }
}

fn save_scene_package(
    state: &mut EditorState,
    package_name: &str,
    path: &std::path::Path,
    overwrite: bool,
) -> Result<(), SceneFileError> {
    if overwrite {
        SceneSaver::save(&state.scene, package_name, path)?;
    } else {
        SceneSaver::save_new(&state.scene, package_name, path)?;
    }
    state.register_saved_scene(path.to_path_buf())?;
    state.scene_load_path = path.display().to_string();
    Ok(())
}

//Label + three drag boxes for a Vec3. Returns true if any component changed.
fn vec3_row(ui: &mut egui::Ui, label: &str, value: &mut Vec3, speed: f64) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        changed |= ui
            .add(egui::DragValue::new(&mut value.x).speed(speed).prefix("x "))
            .changed();
        changed |= ui
            .add(egui::DragValue::new(&mut value.y).speed(speed).prefix("y "))
            .changed();
        changed |= ui
            .add(egui::DragValue::new(&mut value.z).speed(speed).prefix("z "))
            .changed();
    });
    changed
}
