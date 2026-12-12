//SceneView: the low-res render of the whole scene. Click an object to select it.
//Overlays (light markers and gizmos) are drawn on top AFTER a render and use image_rect
//which is what the image itself is actually painted in

use eframe::egui::{self, ColorImage, Sense, TextureHandle, TextureOptions};

use crate::film::Film;
use super::{object_view::scene_wireframe_segments, state::EditorState, selection::Selection, light_markers};
use super::gizmo::{translate::GizmoTranslate, GizmoSpace};

pub struct SceneView {
    film: Film,
    texture: TextureHandle,
    wireframes: Vec<Vec<[glam::Vec3; 2]>>,
    gizmo_t: GizmoTranslate,
}

impl SceneView {
    pub fn new(ctx: &egui::Context, state: &EditorState) -> Self {
        let film = state.scene.render_preview_with_camera(state.editor_camera.camera()); //renders once and returns the preview film
        let texture = ctx.load_texture("scene-view", film_image(&film), TextureOptions::NEAREST);
        let wireframes = state
            .scene
            .scene_objects
            .iter()
            .map(|object| scene_wireframe_segments(object.as_ref()))
            .collect();
        Self {
            film,
            texture,
            wireframes,
            gizmo_t: GizmoTranslate::new(),
        }
    }

    //Re-render the preview if any view flagged a change. Returns true if it rendered.
    pub fn refresh(&mut self, state: &mut EditorState) -> bool {
        if !state.needs_preview_render {
            return false;
        }
        state.needs_preview_render = false;
        if state.wireframe_mode {
            self.wireframes = state
                .scene
                .scene_objects
                .iter()
                .map(|object| scene_wireframe_segments(object.as_ref()))
                .collect();
        } else {
            self.film = state
                .scene
                .render_preview_with_camera(state.editor_camera.camera());
            self.texture
                .set(film_image(&self.film), TextureOptions::NEAREST);
        }
        true
    }

    pub fn show(&mut self, ui: &mut egui::Ui, state: &mut EditorState) {
        //Headers and Labels
        ui.heading("Scene View");
        ui.label(format!(   //label for type of mode
            "{}: {} x {}",
            if state.wireframe_mode {
                "Wireframe"
            } else {
                "Preview"
            },
            self.film.get_width(),
            self.film.get_height()
        ));
        ui.horizontal(|ui| { //label for Gizmo space
            ui.label("Gizmo Space:");
            ui.selectable_value(&mut self.gizmo_t.space, GizmoSpace::World, "World");
            ui.selectable_value(&mut self.gizmo_t.space, GizmoSpace::Local, "Local");
        });

        //size of the image once it's fitted into the space we have left
        let available = ui.available_size();
        let image_size = egui::vec2(self.film.get_width() as f32, self.film.get_height() as f32);
        let scale = (available.x / image_size.x)
            .min(available.y / image_size.y)
            .max(0.1);
        let display_size = image_size * scale;

        //Claim ALL the remaining space for input, then center the image inside it ourselves.
        //(centered_and_justified stretches the widget to fill the whole area while the image is drawn smaller
        // in the middle, so response.rect was bigger than the picture. Projecting overlays through that bigger rect
        // squashed them vertically around the center, which is why gizmos drifted off their objects.)
        let (area, response) = ui.allocate_exact_size(available, Sense::click_and_drag());
        let image_rect = egui::Align2::CENTER_CENTER.align_size_within_rect(display_size, area);
        let painter = ui.painter_at(image_rect); //clips overlays to the image, like a viewport

        if state.wireframe_mode {
            self.paint_wireframe(
                painter.clone(),
                image_rect,
                state.editor_camera.camera(),
                state.selected_object,
            );
        } else {
            painter.image(
                self.texture.id(),
                image_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }

        //camera navigation
        let gizmo_status = self.gizmo_t.interact(ui, &response, image_rect, state); //call the interact method from GizmoTranslate to know if user is dragging
        if !gizmo_status.dragging && state.editor_camera.handle_input(ui, &response) {
            state.mark_camera_changed();
        }

        //F = focus the selected object (egui only treats a release without drag as a click, so this doesn't fight orbiting)
        if response.hovered() && ui.input(|i| i.key_pressed(egui::Key::F)) {
            state.focus_selection();
        }

        //render the markers and gizmos
        let markers = light_markers::layout(state, image_rect);
        light_markers::paint(&painter, state, &markers);                //overlay light markers
        self.gizmo_t.paint(&painter, state, image_rect);                //overlay gizmos

        //if hovering something clickable (using hit test), set the icon to a pointing hand
        if response
            .hover_pos()
            .and_then(|pos| light_markers::hit_test(&markers, pos))
            .is_some()
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        //if gizmos
        if gizmo_status.dragging {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);   //let user know they are dragging
        } else if gizmo_status.hovering {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);       //let user know they *can* drag
        }

        //On click, either deal with the marker overlays or object picking, in that order
        if response.clicked() && !gizmo_status.hovering {
            if let Some(pos) = response.interact_pointer_pos() {
                match light_markers::hit_test(&markers, pos) {
                    Some(index) => state.select(Selection::Light(index)),           //markers win ties
                    None if image_rect.contains(pos) => Self::pick(state, image_rect, pos), //only pick inside the picture
                    None => {}
                }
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

        state.select(Selection::from_object(nearest)); //clicking empty sky deselects
    }

    fn paint_wireframe(
        &self,
        painter: egui::Painter,
        rect: egui::Rect,
        camera: crate::camera::Camera,
        selected_object: Option<usize>,
    ) {
        painter.rect_filled(rect, 0.0, egui::Color32::from_gray(20));
        for (object_index, segments) in self.wireframes.iter().enumerate() {
            let color = if selected_object == Some(object_index) {
                egui::Color32::from_rgb(100, 225, 255)
            } else {
                egui::Color32::from_gray(155)
            };
            let stroke = egui::Stroke::new(1.0_f32, color);
            for &[start, end] in segments {
                let (Some((start_uv, _)), Some((end_uv, _))) =
                    (camera.project_point(start), camera.project_point(end))
                else {
                    continue;
                };
                let start = egui::pos2(
                    rect.left() + start_uv.x * rect.width(),
                    rect.bottom() - start_uv.y * rect.height(),
                );
                let end = egui::pos2(
                    rect.left() + end_uv.x * rect.width(),
                    rect.bottom() - end_uv.y * rect.height(),
                );
                painter.line_segment([start, end], stroke);
            }
        }
    }
}

fn film_image(film: &Film) -> ColorImage {
    ColorImage::from_rgba_unmultiplied(
        [film.get_width() as usize, film.get_height() as usize],
        &film.rgba_bytes(),
    )
}