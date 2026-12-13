use std::collections::HashSet;

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use super::selection::Selection;
use glam::Vec3;

use crate::{
    camera::Camera,
    color::Color,
    film::Film,
    light::Light,
    plane::Plane,
    poly_mesh::PolyMesh,
    scene::Scene,
    shape::{Bounds3, Shape},
    sphere::Sphere,
};

use super::{
    object_import::{ImportPoll, ObjectImporter},
    state::EditorState,
};

const PREVIEW_SIZE: u32 = 240;
const PREVIEW_FOV: f32 = 50.0;
const FRAME_PADDING: f32 = 1.15;

pub struct ObjectView {
    film: Film,
    texture: TextureHandle,
    current_object: Option<usize>,
    preview_camera: Option<Camera>,
    wireframe: Vec<[Vec3; 2]>,
    importer: ObjectImporter,
}

impl ObjectView {
    pub fn new(ctx: &egui::Context) -> Self {
        let film = Film::new(PREVIEW_SIZE, PREVIEW_SIZE);
        let texture = ctx.load_texture("object-view", film_image(&film), TextureOptions::NEAREST);
        Self {
            film,
            texture,
            current_object: None,
            preview_camera: None,
            wireframe: Vec::new(),
            importer: ObjectImporter::new(),
        }
    }

    pub fn refresh(&mut self, state: &mut EditorState) -> bool {
        if !state.object_dirty {
            return false;
        }
        state.object_dirty = false;
        self.current_object = state.selected_object_index();

        let Some(index) = self.current_object else {
            self.preview_camera = None;
            self.wireframe.clear();
            return true;
        };
        let object = &state.scene.scene_objects[index];
        let bounds = inspection_bounds(object.as_ref());
        let camera = framing_camera(bounds, 1.0);
        self.preview_camera = Some(camera);
        self.wireframe = wireframe_segments(object.as_ref());

        if !state.wireframe_mode {
            let scene = object_scene(state, index, camera);
            self.film = scene.render_with_camera_and_film(camera, self.film.clone());
            self.texture
                .set(film_image(&self.film), TextureOptions::NEAREST);
        }
        true
    }

    pub fn show(&mut self, ui: &mut egui::Ui, state: &mut EditorState) {
        self.poll_import(ui, state);

        ui.heading("Object View");
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.importer.is_pending(), egui::Button::new("Import OBJ"))
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Wavefront OBJ", &["obj"])
                    .pick_file()
                {
                    state.object_status = Some(format!("Importing {}...", path.display()));
                    self.importer.start(path);
                    ui.ctx().request_repaint();
                }
            }
            if ui
                .add_enabled(
                    state.selected_object_index().is_some(),
                    egui::Button::new("Remove Selected"),
                )
                .clicked()
            {
                state.remove_selected_object();
                state.object_status =
                    Some("Removed selected object. Undo is available.".to_string());
            }
        });

        if !ui.ctx().wants_keyboard_input()
            && ui.input(|input| input.key_pressed(egui::Key::Delete))
            && state.remove_selected_object()
        {
            state.object_status = Some("Removed selected object. Undo is available.".to_string());
        }
        if let Some(status) = &state.object_status {
            ui.label(status);
        }
        ui.separator();

        let Some(index) = state.selected_object_index() else {

            match state.selection() {
                Selection::Light(i) => {
                    ui.label(format!("Light {} (point light)", i + 1));
                }
                Selection::Ambient => {
                    ui.label("Ambient Light");
                }
                _ => {
                    ui.label("Click an object in the Scene View to focus it here.");
                }
            }
            return;
        };

        ui.horizontal_wrapped(|ui| {
            ui.label(format!("Focused: Object {}", index + 1));
            if ui
                .selectable_label(!state.wireframe_mode, "Shaded")
                .clicked()
            {
                state.set_wireframe_mode(false);
            }
            if ui
                .selectable_label(state.wireframe_mode, "Wireframe")
                .clicked()
            {
                state.set_wireframe_mode(true);
            }
        });

        if state.wireframe_mode {
            self.show_wireframe(ui, state, index);
        } else {
            self.show_shaded(ui);
        }
    }

    fn poll_import(&mut self, ui: &egui::Ui, state: &mut EditorState) {
        match self.importer.poll() {
            ImportPoll::Idle => {}
            ImportPoll::Pending => ui
                .ctx()
                .request_repaint_after(std::time::Duration::from_millis(25)),
            ImportPoll::Finished { path, result } => match *result {
                Ok(mesh) => {
                    state.add_object(Box::new(mesh));
                    state.object_status = Some(format!("Imported {}", path.display()));
                }
                Err(error) => state.object_status = Some(format!("Import failed: {error}")),
            },
            ImportPoll::WorkerFailed { path } => {
                state.object_status = Some(format!(
                    "Import worker stopped before loading {}",
                    path.display()
                ));
            }
        }
    }

    fn show_shaded(&self, ui: &mut egui::Ui) {
        let available = ui.available_size();
        let image_size = egui::vec2(self.film.get_width() as f32, self.film.get_height() as f32);
        let scale = (available.x / image_size.x)
            .min(available.y / image_size.y)
            .max(0.1);
        ui.add(egui::Image::new((self.texture.id(), image_size * scale)));
    }

    fn show_wireframe(&self, ui: &mut egui::Ui, state: &EditorState, index: usize) {
        let object = &state.scene.scene_objects[index];
        if let Some(mesh) = object.as_any().downcast_ref::<PolyMesh>() {
            ui.label(format!(
                "{} vertices, {} triangles, {} unique edges",
                mesh.get_vertices().len(),
                mesh.get_triangle_indices().len(),
                self.wireframe.len()
            ));
        } else if object.as_any().is::<Sphere>() {
            ui.label("Analytic sphere — generated inspection wireframe");
        } else if object.as_any().is::<Plane>() {
            ui.label("Infinite plane — generated finite inspection grid");
        }

        let available = ui.available_size();
        let side = available.x.min(available.y).max(1.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, egui::Color32::from_gray(24));
        let Some(camera) = self.preview_camera else {
            return;
        };
        for &[start, end] in &self.wireframe {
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
            painter.line_segment(
                [start, end],
                egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(130, 220, 255)),
            );
        }
    }
}

fn inspection_bounds(object: &dyn Shape) -> Bounds3 {
    object.world_bounds().unwrap_or_else(|| {
        let transform = object.get_transform();
        let center = transform.get_translation();
        let extent = transform.get_scale().max_element().max(0.5);
        Bounds3::new(center - Vec3::splat(extent), center + Vec3::splat(extent))
    })
}

fn framing_camera(bounds: Bounds3, aspect: f32) -> Camera {
    let center = bounds.center();
    let radius = bounds.radius().max(0.1);
    let vertical_half_fov = PREVIEW_FOV.to_radians() * 0.5;
    let horizontal_half_fov = (vertical_half_fov.tan() * aspect).atan();
    let half_fov = vertical_half_fov.min(horizontal_half_fov).max(0.01);
    let distance = radius / half_fov.sin() * FRAME_PADDING;
    let direction = Vec3::new(0.6, 0.5, 1.0).normalize();
    Camera::new(center + direction * distance, center, aspect, PREVIEW_FOV, 1.0)
}

fn object_scene(state: &EditorState, object_index: usize, preview_cam: Camera) -> Scene {
    let object = state.scene.scene_objects[object_index].clone();
    let radius = inspection_bounds(object.as_ref()).radius().max(0.1);
    let eye = preview_cam.get_position();
    let [right, up, _] = preview_cam.get_basis();
    let key_light_position = eye + (-right * 0.5 + up * 0.8) * radius * 3.0;
    Scene {
        ambient_light: Light::new_global(0.25, Color::white()),
        scene_lights: vec![Light::new(key_light_position, 0.9, Color::white())],
        scene_objects: vec![object],
        sky_color: Color::from_255_to_rgb8(128, 126, 120),
        cameras: Vec::new(),
        preview_cam,
        film: Film::new(PREVIEW_SIZE, PREVIEW_SIZE),
        textures: state.scene.textures.clone(),
        glows: Vec::new(),
    }
}

pub(crate) fn wireframe_segments(object: &dyn Shape) -> Vec<[Vec3; 2]> {
    let matrix = *object.get_transform().get_matrix();
    if let Some(mesh) = object.as_any().downcast_ref::<PolyMesh>() {
        let mut edges = HashSet::new();
        for &[a, b, c] in mesh.get_triangle_indices() {
            for (start, end) in [(a, b), (b, c), (c, a)] {
                edges.insert((start.min(end), start.max(end)));
            }
        }
        return edges
            .into_iter()
            .filter_map(|(a, b)| {
                Some([
                    matrix.transform_point3(*mesh.get_vertices().get(a)?),
                    matrix.transform_point3(*mesh.get_vertices().get(b)?),
                ])
            })
            .collect();
    }
    if object.as_any().is::<Sphere>() {
        return sphere_wireframe()
            .into_iter()
            .map(|[a, b]| [matrix.transform_point3(a), matrix.transform_point3(b)])
            .collect();
    }
    if object.as_any().is::<Plane>() {
        return plane_wireframe()
            .into_iter()
            .map(|[a, b]| [matrix.transform_point3(a), matrix.transform_point3(b)])
            .collect();
    }

    bounds_wireframe(inspection_bounds(object))
}

pub(crate) fn scene_wireframe_segments(object: &dyn Shape) -> Vec<[Vec3; 2]> {
    let matrix = *object.get_transform().get_matrix();
    if object.as_any().is::<Sphere>() {
        return simple_sphere_wireframe()
            .into_iter()
            .map(|[a, b]| [matrix.transform_point3(a), matrix.transform_point3(b)])
            .collect();
    }
    if object.as_any().is::<Plane>() {
        return scene_plane_wireframe()
            .into_iter()
            .map(|[a, b]| [matrix.transform_point3(a), matrix.transform_point3(b)])
            .collect();
    }
    wireframe_segments(object)
}

fn simple_sphere_wireframe() -> Vec<[Vec3; 2]> {
    const SEGMENTS: usize = 24;
    let mut lines = Vec::with_capacity(SEGMENTS * 3);
    for plane in 0..3 {
        for index in 0..SEGMENTS {
            let angle_a = std::f32::consts::TAU * index as f32 / SEGMENTS as f32;
            let angle_b = std::f32::consts::TAU * (index + 1) as f32 / SEGMENTS as f32;
            let point = |angle: f32| match plane {
                0 => Vec3::new(angle.cos(), angle.sin(), 0.0),
                1 => Vec3::new(angle.cos(), 0.0, angle.sin()),
                _ => Vec3::new(0.0, angle.cos(), angle.sin()),
            };
            lines.push([point(angle_a), point(angle_b)]);
        }
    }
    lines
}

fn scene_plane_wireframe() -> Vec<[Vec3; 2]> {
    const GRID: usize = 20;
    const EXTENT: f32 = 10.0;
    let mut segments = Vec::with_capacity((GRID + 1) * 2);
    for index in 0..=GRID {
        let value = -EXTENT + 2.0 * EXTENT * index as f32 / GRID as f32;
        segments.push([
            Vec3::new(-EXTENT, 0.0, value),
            Vec3::new(EXTENT, 0.0, value),
        ]);
        segments.push([
            Vec3::new(value, 0.0, -EXTENT),
            Vec3::new(value, 0.0, EXTENT),
        ]);
    }
    segments
}

fn sphere_wireframe() -> Vec<[Vec3; 2]> {
    const LONGITUDES: usize = 24;
    const LATITUDES: usize = 12;
    let point = |latitude: usize, longitude: usize| {
        let theta = std::f32::consts::PI * latitude as f32 / LATITUDES as f32;
        let phi = std::f32::consts::TAU * longitude as f32 / LONGITUDES as f32;
        Vec3::new(
            theta.sin() * phi.cos(),
            theta.cos(),
            theta.sin() * phi.sin(),
        )
    };
    let mut segments = Vec::new();
    for latitude in 1..LATITUDES {
        for longitude in 0..LONGITUDES {
            segments.push([
                point(latitude, longitude),
                point(latitude, (longitude + 1) % LONGITUDES),
            ]);
        }
    }
    for longitude in 0..LONGITUDES {
        for latitude in 0..LATITUDES {
            segments.push([point(latitude, longitude), point(latitude + 1, longitude)]);
        }
    }
    segments
}

fn plane_wireframe() -> Vec<[Vec3; 2]> {
    const GRID: usize = 10;
    let mut segments = Vec::new();
    for index in 0..=GRID {
        let value = -1.0 + 2.0 * index as f32 / GRID as f32;
        segments.push([Vec3::new(-1.0, 0.0, value), Vec3::new(1.0, 0.0, value)]);
        segments.push([Vec3::new(value, 0.0, -1.0), Vec3::new(value, 0.0, 1.0)]);
    }
    segments
}

fn bounds_wireframe(bounds: Bounds3) -> Vec<[Vec3; 2]> {
    let corners = bounds.corners();
    const EDGES: [(usize, usize); 12] = [
        (0, 1),
        (0, 2),
        (0, 4),
        (1, 3),
        (1, 5),
        (2, 3),
        (2, 6),
        (3, 7),
        (4, 5),
        (4, 6),
        (5, 7),
        (6, 7),
    ];
    EDGES
        .into_iter()
        .map(|(a, b)| [corners[a], corners[b]])
        .collect()
}

fn film_image(film: &Film) -> ColorImage {
    ColorImage::from_rgba_unmultiplied(
        [film.get_width() as usize, film.get_height() as usize],
        &film.rgba_bytes(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{material::Material, shape::Transform};

    #[test]
    fn framing_camera_contains_every_bound_corner() {
        let bounds = Bounds3::new(Vec3::new(10.0, -1.0, -4.0), Vec3::new(14.0, 3.0, 2.0));
        let camera = framing_camera(bounds, 1.0);
        for corner in bounds.corners() {
            let (uv, _) = camera.project_point(corner).expect("corner must be in front");
            assert!((0.0..=1.0).contains(&uv.x), "x outside frame: {uv:?}");
            assert!((0.0..=1.0).contains(&uv.y), "y outside frame: {uv:?}");
        }
    }

    #[test]
    fn mesh_wireframe_deduplicates_shared_edges() {
        let mesh = PolyMesh::new_with_triangles(
            Transform::new(Vec3::ZERO),
            Material::new_default(),
            vec![Vec3::ZERO, Vec3::X, Vec3::ONE, Vec3::Y],
            vec![[0, 1, 2], [0, 2, 3]],
        );
        assert_eq!(wireframe_segments(&mesh).len(), 5);
    }

    #[test]
    fn analytic_primitives_have_generated_wireframes() {
        assert!(!wireframe_segments(&Sphere::new_default()).is_empty());
        assert!(!wireframe_segments(&Plane::new_default()).is_empty());
    }

    #[test]
    fn scene_sphere_uses_compact_wireframe() {
        assert_eq!(scene_wireframe_segments(&Sphere::new_default()).len(), 72);
    }

    #[test]
    fn empty_mesh_uses_transform_center_for_inspection() {
        let transform = Transform::new(Vec3::new(4.0, 5.0, 6.0));
        let mesh = PolyMesh::new(transform, Material::new_default());
        assert!(inspection_bounds(&mesh)
            .center()
            .abs_diff_eq(Vec3::new(4.0, 5.0, 6.0), 1.0e-6));
    }
}
