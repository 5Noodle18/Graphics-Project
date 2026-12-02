//SceneView: the low-res render of the whole scene. Click an object to select it.
//TODO(gizmos): draw translate/rotate/scale handles over the selected object (project with a view-projection Mat4).

use eframe::egui::{self, ColorImage, Sense, TextureHandle, TextureOptions};

use crate::film::Film;
use super::state::EditorState;

pub struct SceneView {
    film: Film,
    texture: TextureHandle,
}

impl SceneView {
    pub fn new(ctx: &egui::Context, state: &EditorState) -> Self {
        let film = state.scene.render_preview_with_camera(state.editor_camera.camera()); //renders once and returns the preview film
        let texture = ctx.load_texture("scene-view", film_image(&film), TextureOptions::NEAREST);
        Self { film, texture }
    }

    //Re-render the preview if any view flagged a change. Returns true if it rendered.
    pub fn refresh(&mut self, state: &mut EditorState) -> bool {
        if !state.needs_preview_render {
            return false;
        }
        state.needs_preview_render = false;
        self.film = state.scene.render_preview_with_camera(state.editor_camera.camera());   //call the renderer
        self.texture.set(film_image(&self.film), TextureOptions::NEAREST);          //paint to ui
        true
    }

    pub fn show(&mut self, ui: &mut egui::Ui, state: &mut EditorState) {
        ui.heading("Scene View");
        ui.label(format!("Preview: {} x {}", self.film.get_width(), self.film.get_height()));

        let available = ui.available_size();
        let image_size = egui::vec2(self.film.get_width() as f32, self.film.get_height() as f32);
        let scale = (available.x / image_size.x)
            .min(available.y / image_size.y)
            .max(0.1);
        let display_size = image_size * scale;

        let response = ui
            .centered_and_justified(|ui| {
                ui.add(egui::Image::new((self.texture.id(), display_size)).sense(Sense::click_and_drag()))
            })
            .inner;

        //camera navigation
        if state.editor_camera.handle_input(ui, &response) {
            state.mark_camera_changed();
        }

        //F = focus the selected object (egui only treats a release without drag as a click, so this doesn't fight orbiting)
        if response.hovered() && ui.input(|i| i.key_pressed(egui::Key::F)) {
            if let Some(index) = state.selected_object_index() {
                let object = &state.scene.scene_objects[index];
                let transform = object.get_transform();
                let (target, distance) = object
                    .world_bounds()
                    .map(|bounds| (bounds.center(), (bounds.radius() * 4.0).max(2.0)))
                    .unwrap_or_else(|| {
                        (
                            transform.get_translation(),
                            (transform.get_scale().max_element() * 4.0).max(2.0),
                        )
                    });
                state.editor_camera.focus(target, distance);
                state.mark_camera_changed();
            }
        }

        if response.clicked() {
            if let Some(pos) = response.interact_pointer_pos() {
                Self::pick(state, response.rect, pos);
            }
        }
    }

    //Same math as Render::render_to_film: screen position -> (s,t) -> camera ray -> nearest hit
    fn pick(state: &mut EditorState, image_rect: egui::Rect, pos: egui::Pos2) {
        let s = (pos.x - image_rect.min.x) / image_rect.width();
        let t = 1.0 - (pos.y - image_rect.min.y) / image_rect.height();

        let ray = state.editor_camera.camera().get_perspective_ray(s, t); //use the editor cam

        let mut nearest: Option<usize> = None;
        let mut nearest_t = f32::INFINITY;
        for (index, object) in state.scene.scene_objects.iter().enumerate() {
            if let Some(hit) = object.get_ray_intersection_result(ray) {
                if hit.t < nearest_t {
                    nearest_t = hit.t;
                    nearest = Some(index);
                }
            }
        }
        if state.selected_object != nearest {
            state.selected_object = nearest; //clicking empty sky deselects
            state.object_dirty = true;
        }
    }
}

fn film_image(film: &Film) -> ColorImage {
    ColorImage::from_rgba_unmultiplied(
        [film.get_width() as usize, film.get_height() as usize],
        &film.rgba_bytes(),
    )
}
