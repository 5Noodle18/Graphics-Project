use eframe::{egui::{self, ColorImage, TextureHandle, TextureOptions, Vec2}};
use glam::Vec3;

use crate::{color::Color, film::Film, scene::{Scene, WIDTH, HEIGHT}, render::Render};

const SCENE_MAIN: usize = 0;
const SCENE_CORNER: usize = 1;
const SCENE_COMPARE: usize = 2;
const SCENE_PYRAMID: usize = 3;
const SCENE_SUZY: usize = 4;
const SCENE_VASE: usize = 5;
const SCENE_EARTH: usize = 6;

pub fn run(scene: Scene) -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 760.0])
            .with_min_inner_size([760.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Ray Tracer Scene Preview",
        options,
        Box::new(move |creation_context| {
            Ok(Box::new(PreviewApp::new(creation_context, scene)))
        }),
    )
}

struct PreviewApp {
    scene: Scene,
    film: Film,
    texture: TextureHandle,
    selected_scene: usize,
    selected_camera: usize,
    selected_object: usize,
    selected_light: usize,
    filename: String,
}

impl PreviewApp {
    fn new(creation_context: &eframe::CreationContext<'_>, scene: Scene) -> Self {
        // The last camera is the default preview camera in the current scene presets.
        let selected_camera = scene.cameras.len().saturating_sub(1);
        let film = scene.render_preview(selected_camera);
        let texture = creation_context.egui_ctx.load_texture(
            "scene-preview",
            film_image(&film),
            TextureOptions::NEAREST,
        );

        Self {
            scene,
            film,
            texture,
            selected_scene: SCENE_EARTH,
            selected_camera,
            selected_object: 0,
            selected_light: 0,
            filename : "final_image".to_string()
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui, should_render: &mut bool) {
        ui.heading("Scene preview");
        ui.label("One camera, rendered at preview resolution.");
        ui.separator();

        let mut next_scene = self.selected_scene;
        egui::ComboBox::from_label("Scene")
            .selected_text(scene_name(next_scene))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut next_scene, SCENE_MAIN, scene_name(SCENE_MAIN));
                ui.selectable_value(&mut next_scene, SCENE_CORNER, scene_name(SCENE_CORNER));
                ui.selectable_value(&mut next_scene, SCENE_COMPARE, scene_name(SCENE_COMPARE));
                ui.selectable_value(&mut next_scene, SCENE_PYRAMID, scene_name(SCENE_PYRAMID));
                ui.selectable_value(&mut next_scene, SCENE_SUZY, scene_name(SCENE_SUZY));
                ui.selectable_value(&mut next_scene, SCENE_VASE, scene_name(SCENE_VASE));
                ui.selectable_value(&mut next_scene, SCENE_EARTH, scene_name(SCENE_EARTH));
            });
        if next_scene != self.selected_scene {
            self.selected_scene = next_scene;
            self.scene = make_scene(next_scene);
            self.selected_camera = self.scene.cameras.len().saturating_sub(2);
            self.selected_object = 0;
            *should_render = true;
        }

        let mut next_camera = self.selected_camera;
        egui::ComboBox::from_label("Camera")
            .selected_text(format!("Camera {}", next_camera + 1))
            .show_ui(ui, |ui| {
                for index in 0..self.scene.cameras.len() {
                    ui.selectable_value(
                        &mut next_camera,
                        index,
                        format!("Camera {}", index + 1),
                    );
                }
            });
        if next_camera != self.selected_camera {
            self.selected_camera = next_camera;
            *should_render = true;
        }

        ui.separator();
        ui.label("Object material");
        if !self.scene.scene_objects.is_empty() {
            self.selected_object = self
                .selected_object
                .min(self.scene.scene_objects.len() - 1);
            let mut next_object = self.selected_object;
            egui::ComboBox::from_label("Object")
                .selected_text(format!("Object {}", next_object + 1))
                .show_ui(ui, |ui| {
                    for index in 0..self.scene.scene_objects.len() {
                        ui.selectable_value(
                            &mut next_object,
                            index,
                            format!("Object {}", index + 1),
                        );
                    }
                });
            self.selected_object = next_object;
            //now that we have index, we can get the material of the selected object and allow the user to edit its color, diffuse, specular and phong values
            let mut material = self.scene.scene_objects[self.selected_object].get_mat();
            //color editing
            let color = material.get_color();
            let mut object_rgb = [color.r, color.g, color.b];
            if ui.color_edit_button_rgb(&mut object_rgb).changed() {
                material.set_color(Color::new(object_rgb[0], object_rgb[1], object_rgb[2]));
                self.scene.scene_objects[self.selected_object].set_mat(material);
                *should_render = true;
            }
            //diffuse editing
            let mut diffuse = material.get_diffuse();
            if ui
                .add(egui::Slider::new(&mut diffuse, 0.0..=1.0).text("Diffuse"))
                .changed()
            {
                material.set_diffuse(diffuse);
                self.scene.scene_objects[self.selected_object].set_mat(material);
                *should_render = true;
            }
            //specular editing
            let mut specular = material.get_specular();
            if ui
                .add(egui::Slider::new(&mut specular, 0.0..=1.0).text("Specular"))
                .changed()
            {
                material.set_specular(specular);
                self.scene.scene_objects[self.selected_object].set_mat(material);
                *should_render = true;
            }
            //phong editing
            let mut phong = material.get_phong();
            if ui
                .add(egui::Slider::new(&mut phong, 0.0..=100.0).text("Phong"))
                .changed()
            {
                material.set_phong(phong);
                self.scene.scene_objects[self.selected_object].set_mat(material);
                *should_render = true;
            }
        }

        ui.separator();
        ui.label("Lighting");
        let mut ambient_intensity = self.scene.ambient_light.get_intensity();
        if ui
            .add(egui::Slider::new(&mut ambient_intensity, 0.0..=1.0).text("Ambient"))
            .changed()
        {   // if the slider value changed, update the scene's ambient light intensity
            self.scene.ambient_light.set_intensity(ambient_intensity);
            *should_render = true;
        }

        if !self.scene.scene_lights.is_empty() {                //check if lights exist
            self.selected_light = self
                .selected_light 
                .min(self.scene.scene_lights.len() - 1);        //default to first light
            let mut next_light = self.selected_light;    //store into a mut
            egui::ComboBox::from_label("Light")         //creates a dropdown menu for lights
                .selected_text(format!("Light {}", next_light + 1))
                .show_ui(ui, |ui| {
                    for index in 0..self.scene.scene_lights.len() {
                        ui.selectable_value(
                            &mut next_light,
                            index,
                            format!("Light {}", index + 1),
                        );
                    }
                });
            self.selected_light = next_light;                   //update the selected light index

            let mut light = self.scene.scene_lights[self.selected_light];  //get the selected light
            let mut light_intensity = light.get_intensity();
            if ui
                .add(egui::Slider::new(&mut light_intensity, 0.0..=3.0).text("Light Intensity"))
                .changed()
            {   //same as ambient light, just for the selected light
                light.set_intensity(light_intensity);
                self.scene.scene_lights[self.selected_light] = light;  //update the scene's light with the new intensity
                *should_render = true;
            }
                //also enable color editing for the selected light
            let color = light.get_base_color();
            let mut light_rgb = [color.r, color.g, color.b];
            if ui.color_edit_button_rgb(&mut light_rgb).changed() { //detects if the color was changed
                light.set_color(Color::new(light_rgb[0], light_rgb[1], light_rgb[2]));
                self.scene.scene_lights[self.selected_light] = light;  //update the scene's light with the new intensity
                *should_render = true;
            }
        }

        ui.separator();
        ui.label("Sky color");
        let mut sky_rgb = [
            self.scene.sky_color.r,
            self.scene.sky_color.g,
            self.scene.sky_color.b,
        ];
        if ui.color_edit_button_rgb(&mut sky_rgb).changed() {
            self.scene.sky_color = Color::new(sky_rgb[0], sky_rgb[1], sky_rgb[2]);
            *should_render = true;
        }

        ui.add_space(8.0);
        ui.label(format!(
            "Preview: {} x {}",
            self.film.get_width(),
            self.film.get_height()
        ));

        // Add a button to save a final image of the scene at full resolution with a given path
        ui.add_space(10.0);
        ui.separator();
        ui.label("Render Final Image");
        // allow the user to input a path for the final image
        ui.horizontal(|ui| {
            ui.label("Enter file name:");
            ui.text_edit_singleline(&mut self.filename);
        });
        //Create String version as owned version
        let full_path_string = if !self.filename.trim().is_empty() {
            format!("render/{}.png", self.filename.trim())
        }
        else {
            "render/final_image.png".to_string()
        };
        if ui.button("Render!").clicked() {
            //temporarily create high res film and use the last selected camera, last selected scene
            let high_res = Film::new(WIDTH, HEIGHT);
            let cam = &self.scene.cameras[self.selected_camera];
            let mut render = Render::new(*cam, high_res, &self.scene);
            render.capture_image(&full_path_string); //use & to deref and convert String to &str
        }
        
    }
}

impl eframe::App for PreviewApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        let mut should_render = false;

        egui::SidePanel::left("preview-controls")
            .resizable(false)
            .default_width(250.0)
            .show(context, |ui| self.controls(ui, &mut should_render));

        if should_render {
            self.film = self.scene.render_preview(self.selected_camera);
            self.texture
                .set(film_image(&self.film), TextureOptions::NEAREST);
        }

        egui::CentralPanel::default().show(context, |ui| {
            let available = ui.available_size();
            let image_size = Vec2::new(
                self.film.get_width() as f32,
                self.film.get_height() as f32,
            );
            let scale = (available.x / image_size.x)
                .min(available.y / image_size.y)
                .max(0.1);
            let display_size = image_size * scale;
            ui.centered_and_justified(|ui| {
                ui.image((self.texture.id(), display_size));
            });
        });
    }
}

fn film_image(film: &Film) -> ColorImage {
    ColorImage::from_rgba_unmultiplied(
        [film.get_width() as usize, film.get_height() as usize],
        &film.rgba_bytes(),
    )
}

fn scene_name(index: usize) -> &'static str {
    match index {
        0 => "Main Scene",
        1 => "Corner Scene",
        2 => "Comparison Scene",
        3 => "Pyramid Scene",
        4 => "Suzanne Scene",
        5 => "Vase Scene",
        _ => "Earth Scene",
    }
}

fn make_scene(index: usize) -> Scene {
    match index {
        0 => Scene::new_main1(),
        1 => Scene::corner(Some(Vec3::new(-7.0, -2.0, -4.0))),
        2 => Scene::comparison(),
        3 => Scene::pyramid(),
        4 => Scene::mesh_test(),
        5 => Scene::mesh_vase(),
        _ => Scene::earth(),
    }
}
