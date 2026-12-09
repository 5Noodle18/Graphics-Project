use std::{path::Path, time::Duration};

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};

use super::{
    progressive_renderer::{
        ProgressiveRenderController, ProgressiveRenderUpdate, RenderFrame,
    },
    state::EditorState,
};

pub struct RenderView {
    controller: ProgressiveRenderController,
    enabled: bool,
    target_samples: u32,
    submitted_revision: Option<u64>,
    submitted_samples: u32,
    current_generation: u64,
    current_frame: Option<RenderFrame>,
    texture: TextureHandle,
    sample: u32,
    elapsed: Duration,
    status: String,
    save_status: Option<String>,
}

impl RenderView {
    pub fn new(ctx: &egui::Context) -> Self {
        let image = ColorImage::from_rgba_unmultiplied([1, 1], &[0, 0, 0, 255]);
        let texture = ctx.load_texture("progressive-render", image, TextureOptions::LINEAR);
        Self {
            controller: ProgressiveRenderController::new(),
            enabled: false,
            target_samples: 8,
            submitted_revision: None,
            submitted_samples: 0,
            current_generation: 0,
            current_frame: None,
            texture,
            sample: 0,
            elapsed: Duration::ZERO,
            status: "Idle".to_string(),
            save_status: None,
        }
    }

    pub fn update(&mut self, ctx: &egui::Context, state: &EditorState) {
        if self.enabled
            && (self.submitted_revision != Some(state.render_revision)
                || self.submitted_samples != self.target_samples)
        {
            self.current_generation = self.controller.start(
                &state.scene,
                state.editor_camera.camera(),
                self.target_samples,
            );
            self.submitted_revision = Some(state.render_revision);
            self.submitted_samples = self.target_samples;
            self.sample = 0;
            self.status = "Rendering quick preview...".to_string();
            self.save_status = None;
        }

        for update in self.controller.poll() {
            match update {
                ProgressiveRenderUpdate::Frame {
                    generation,
                    frame,
                    sample,
                    target_samples,
                    preview,
                    complete,
                    elapsed,
                } if generation == self.current_generation => {
                    self.texture.set(
                        ColorImage::from_rgba_unmultiplied(
                            [frame.width as usize, frame.height as usize],
                            &frame.rgba,
                        ),
                        TextureOptions::LINEAR,
                    );
                    self.current_frame = Some(frame);
                    self.sample = sample;
                    self.elapsed = elapsed;
                    self.status = if preview {
                        "Preview ready; rendering full resolution...".to_string()
                    } else if complete {
                        format!("Complete: {sample}/{target_samples} samples")
                    } else {
                        format!("Rendering: {sample}/{target_samples} samples")
                    };
                }
                ProgressiveRenderUpdate::Cancelled { generation }
                    if generation == self.current_generation =>
                {
                    self.status = "Cancelled".to_string();
                }
                ProgressiveRenderUpdate::Failed {
                    generation,
                    message,
                } if generation == self.current_generation => {
                    self.status = format!("Render failed: {message}");
                }
                _ => {}
            }
        }

        if self.controller.is_running() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, state: &mut EditorState) {
        ui.heading("Render View");
        ui.horizontal(|ui| {
            if ui
                .toggle_value(&mut self.enabled, "Progressive Rendering")
                .changed()
            {
                if self.enabled {
                    self.submitted_revision = None;
                    self.status = "Starting...".to_string();
                } else {
                    self.controller.stop();
                    self.current_generation = 0;
                    self.submitted_revision = None;
                    self.status = "Stopped; last image retained".to_string();
                }
            }
            let response = ui.add(
                egui::Slider::new(&mut self.target_samples, 1..=64)
                    .text("Target samples")
                    .logarithmic(true),
            );
            if response.changed() {
                self.submitted_revision = None;
            }
        });

        let (width, height) = self
            .current_frame
            .as_ref()
            .map(|frame| (frame.width, frame.height))
            .unwrap_or((
                state.scene.film.get_width(),
                state.scene.film.get_height(),
            ));
        ui.label(format!(
            "{} | {}×{} | {:.2}s",
            self.status,
            width,
            height,
            self.elapsed.as_secs_f32()
        ));

        ui.horizontal(|ui| {
            ui.label("File name:");
            ui.text_edit_singleline(&mut state.filename);
            if ui
                .add_enabled(self.current_frame.is_some(), egui::Button::new("Save Image"))
                .clicked()
            {
                self.save_status = Some(match self.save_current(&state.filename) {
                    Ok(path) => format!("Saved {}", path.display()),
                    Err(error) => format!("Save failed: {error}"),
                });
            }
        });
        if let Some(status) = &self.save_status {
            ui.label(status);
        }

        let Some(frame) = &self.current_frame else {
            ui.centered_and_justified(|ui| {
                ui.label("Enable Progressive Rendering to begin.");
            });
            return;
        };
        let available = ui.available_size();
        let image_size = egui::vec2(frame.width as f32, frame.height as f32);
        let scale = (available.x / image_size.x)
            .min(available.y / image_size.y)
            .max(0.01);
        ui.centered_and_justified(|ui| {
            ui.add(egui::Image::new((self.texture.id(), image_size * scale)));
        });
    }

    fn save_current(&self, filename: &str) -> Result<std::path::PathBuf, String> {
        let frame = self
            .current_frame
            .as_ref()
            .ok_or_else(|| "no rendered image is available".to_string())?;
        let stem = filename.trim();
        let stem = if stem.is_empty() { "final_image" } else { stem };
        if Path::new(stem).file_name() != Some(std::ffi::OsStr::new(stem)) {
            return Err("use a file name without directory separators".to_string());
        }
        let path = Path::new("render").join(format!("{stem}.png"));
        std::fs::create_dir_all("render").map_err(|error| error.to_string())?;
        save_frame(frame, &path)?;
        Ok(path)
    }
}

fn save_frame(frame: &RenderFrame, path: &Path) -> Result<(), String> {
    image::save_buffer(
        path,
        &frame.rgba,
        frame.width,
        frame.height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn rendered_frame_saves_as_png() {
        let frame = RenderFrame {
            width: 2,
            height: 1,
            rgba: vec![255, 0, 0, 255, 0, 255, 0, 255].into(),
        };
        let directory = tempdir().unwrap();
        let path = directory.path().join("render.png");
        save_frame(&frame, &path).unwrap();
        let image = image::open(path).unwrap().to_rgba8();
        assert_eq!(image.dimensions(), (2, 1));
        assert_eq!(image.get_pixel(0, 0).0, [255, 0, 0, 255]);
    }
}
