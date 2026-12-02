//ObjectView: the inspector-style close-up of the selected object.
//Currently a placeholder. Next steps:
//  - build a tiny single-object Scene (no textures, plain lighting) and render it with its own camera framed on the object
//  - object maker: add primitives / point lights, import .obj
//  - texture assignment

use eframe::egui::{self, TextureHandle, TextureOptions, ColorImage};
use glam::{Vec3, Quat};
use crate::{camera::Camera, color::Color, film::Film, light::Light, scene::Scene, shape::Shape, texture::TextureStore};

use super::{
    object_import::{ImportPoll, ObjectImporter},
    state::EditorState,
};

const PREVIEW_SIZE: u32 = 240;

pub struct ObjectView {
    film: Film,
    texture: TextureHandle, //not to be confused from any of my texture structs. This is from egui to paint literal images.
    current_object: Option<usize>, //the current object's index from state.selected_object --> state.scene.scene_objects
    importer: ObjectImporter,
}

impl ObjectView {
    pub fn new(ctx: &egui::Context) -> Self {
        let film = Film::new(240, 240);
        let texture = ctx.load_texture("object-view", film_image(&film), TextureOptions::NEAREST);
        Self {
            film,
            texture,
            current_object: None,
            importer: ObjectImporter::new(),
        }
    }

    pub fn refresh(&mut self, state: &mut EditorState) -> bool {
        if !state.object_dirty {
            return false;
        }
        state.object_dirty = false;

        let selected_object = state.selected_object_index();
        let is_stale = self.current_object != selected_object   //is stale if not the same object index
            || (selected_object.is_some() && state.needs_preview_render);  //is stale if scene is stale
        //early exit. Don't update if we don't need to.
        if !is_stale {
            return false;
        }

        self.current_object = selected_object;
        if let Some(index) = selected_object { //open selected_object
            let scene = Self::object_scene(state, index);
            self.film = scene.render_with_camera_and_film(scene.preview_cam, self.film.clone()); //burn new colors into the film
            self.texture.set(film_image(&self.film), TextureOptions::NEAREST); //set the egui's image
        }

        true
    }

    pub fn show(&mut self, ui: &mut egui::Ui, state: &mut EditorState) {
        match self.importer.poll() {
            ImportPoll::Idle => {}
            ImportPoll::Pending => ui.ctx().request_repaint_after(std::time::Duration::from_millis(25)),
            ImportPoll::Finished { path, result } => match result {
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

        ui.heading("Object View");
        ui.separator();

        ui.horizontal(|ui| {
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
                state.object_status = Some("Removed selected object. Undo is available.".to_string());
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

        match state.selected_object_index() {
            Some(index) => {
                ui.label(format!("Focused: Object {}", index + 1));
                ui.label("Close-up render goes here.");

                let available = ui.available_size();
                let image_size = egui::vec2(self.film.get_width() as f32, self.film.get_height() as f32);
                let scale = (available.x / image_size.x)
                    .min(available.y / image_size.y)
                    .max(0.1);
                let display_size = image_size * scale;
                ui.add(egui::Image::new((self.texture.id(), display_size)));    //this is what prints the image

            }
            None => {
                ui.label("Click an object in the Scene View to focus it here.");
            }
        }
    }

    //render a static close-up scene given an object. Meant to look like a preview like in Blender
    fn object_scene(state: &EditorState, object_index: usize) -> Scene {

        let mut radius: f32 = 1.0;  //is for the distance, which is dynamic per object

        //object population = a clone of the object that's focused
        let mut scene_objects: Vec<Box<dyn Shape>> = vec![];
        if let Some(object) = state.scene.get_scene_objects().get(object_index) {
            //clone the object for our purposes
            let mut copy = object.clone();
            copy.get_transform_mut().set_translation(Vec3::ZERO); //push it back to origin
            //strip the texture since that's reliant on Disk I/O (the TextureStore) and this scene's TextureStore is empty on purpose
            let mut mat = copy.get_mat();
            if mat.get_texture().is_some() {
                mat.set_texture(None);  //strip
                copy.set_mat(mat);
            }

            //reset planes for perfect framing
            if copy.is_infinite() { //note that only planes return this as true
                copy.get_transform_mut().set_rotation(Quat::IDENTITY);
                copy.get_transform_mut().set_scale(Vec3::ONE);
            }

            radius = copy.get_transform().get_scale().max_element().max(0.1); //update distance

            scene_objects.push(copy);
        }
        
        //camera population - the singular cam at a 3/4 angle towards origin
        let film = Film::new(PREVIEW_SIZE, PREVIEW_SIZE); //square render 
        let cameras = vec![];
        let distance = radius * 3.0;
        let eye = Vec3::new(0.6, 0.5, 1.0).normalize() * distance;
        let preview_cam = Camera::new(
            eye,
            Vec3::ZERO,
            film.aspect(), 60.0, 1.0);
        
        //lighting population = ambient + 1 point light
        let [right, up, _] = preview_cam.get_basis();   //local coords
        let key_light_position= eye + (-right * 0.5 + up * 0.8) * distance; //position is always relative to object
        let ambient_light = Light::new_global(0.25, Color::white());
        let scene_lights = vec![
            Light::new(key_light_position, 0.9, Color::white())
        ];

        Scene {
            ambient_light,
            scene_lights,
            scene_objects,
            sky_color: Color::from_255_to_rgb8(128, 126, 120), //light-gray background
            cameras,
            preview_cam,
            film,
            textures: TextureStore::default(),
            glows: Vec::default(),
        }
    }
}

//helper to transform my film struct into egui's ColorImage
fn film_image(film: &Film) -> ColorImage {
    ColorImage::from_rgba_unmultiplied(
        [film.get_width() as usize, film.get_height() as usize],
        &film.rgba_bytes(),
    )
}
