use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use glam::Vec3;
use rayon::prelude::*;

use crate::{camera::Camera, render::Render, scene::Scene};

const UPDATE_QUEUE_CAPACITY: usize = 3;
const PREVIEW_WIDTH: u32 = 320;
const PREVIEW_HEIGHT: u32 = 240;

#[derive(Clone)]
pub struct RenderFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<[u8]>,
}

pub enum ProgressiveRenderUpdate {
    Frame {
        generation: u64,
        frame: RenderFrame,
        sample: u32,
        target_samples: u32,
        preview: bool,
        complete: bool,
        elapsed: Duration,
    },
    Cancelled {
        generation: u64,
    },
    Failed {
        generation: u64,
        message: String,
    },
}

struct ActiveWorker {
    cancel: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}

pub struct ProgressiveRenderController {
    sender: SyncSender<ProgressiveRenderUpdate>,
    receiver: Receiver<ProgressiveRenderUpdate>,
    active: Option<ActiveWorker>,
    retired: Vec<ActiveWorker>,
    generation: u64,
}

impl ProgressiveRenderController {
    pub fn new() -> Self {
        let (sender, receiver) = mpsc::sync_channel(UPDATE_QUEUE_CAPACITY);
        Self {
            sender,
            receiver,
            active: None,
            retired: Vec::new(),
            generation: 0,
        }
    }

    pub fn start(&mut self, scene: &Scene, camera: Camera, target_samples: u32) -> u64 {
        self.cancel_active();
        self.reap_finished();
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let snapshot = scene.snapshot();
        let sender = self.sender.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let handle = thread::spawn(move || {
            let failure_sender = sender.clone();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                render_job(
                    generation,
                    snapshot.into_scene(),
                    camera,
                    target_samples.clamp(1, 64),
                    worker_cancel,
                    sender,
                );
            }));
            if let Err(payload) = result {
                let message = payload
                    .downcast_ref::<&str>()
                    .map(|message| (*message).to_string())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "render worker panicked".to_string());
                send_intermediate(
                    &failure_sender,
                    ProgressiveRenderUpdate::Failed {
                        generation,
                        message,
                    },
                );
            }
        });
        self.active = Some(ActiveWorker { cancel, handle });
        generation
    }

    pub fn stop(&mut self) {
        self.cancel_active();
        self.generation = self.generation.wrapping_add(1);
        self.reap_finished();
    }

    pub fn poll(&mut self) -> Vec<ProgressiveRenderUpdate> {
        let updates = self.receiver.try_iter().collect();
        self.reap_finished();
        updates
    }

    pub fn is_running(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|worker| !worker.handle.is_finished())
    }

    fn cancel_active(&mut self) {
        if let Some(worker) = self.active.take() {
            worker.cancel.store(true, Ordering::Release);
            self.retired.push(worker);
        }
    }

    fn reap_finished(&mut self) {
        if self
            .active
            .as_ref()
            .is_some_and(|worker| worker.handle.is_finished())
        {
            let worker = self.active.take().unwrap();
            let _ = worker.handle.join();
        }
        let mut pending = Vec::new();
        for worker in self.retired.drain(..) {
            if worker.handle.is_finished() {
                let _ = worker.handle.join();
            } else {
                pending.push(worker);
            }
        }
        self.retired = pending;
    }
}

impl Default for ProgressiveRenderController {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ProgressiveRenderController {
    fn drop(&mut self) {
        if let Some(worker) = self.active.take() {
            worker.cancel.store(true, Ordering::Release);
            self.retired.push(worker);
        }
        for worker in self.retired.drain(..) {
            worker.cancel.store(true, Ordering::Release);
            let _ = worker.handle.join();
        }
    }
}

fn render_job(
    generation: u64,
    scene: Scene,
    camera: Camera,
    target_samples: u32,
    cancel: Arc<AtomicBool>,
    sender: SyncSender<ProgressiveRenderUpdate>,
) {
    let started = Instant::now();
    let full_width = scene.film.get_width();
    let full_height = scene.film.get_height();
    let preview_width = full_width.clamp(1, PREVIEW_WIDTH);
    let preview_height = full_height.clamp(1, PREVIEW_HEIGHT);

    let preview = render_center_sample(
        &scene,
        camera,
        preview_width,
        preview_height,
        &cancel,
    );
    let Some(preview) = preview else {
        send_intermediate(
            &sender,
            ProgressiveRenderUpdate::Cancelled { generation },
        );
        return;
    };
    send_intermediate(
        &sender,
        ProgressiveRenderUpdate::Frame {
            generation,
            frame: preview,
            sample: 0,
            target_samples,
            preview: true,
            complete: false,
            elapsed: started.elapsed(),
        },
    );

    let pixel_count = full_width as usize * full_height as usize;
    let mut accumulation = vec![Vec3::ZERO; pixel_count];
    for sample in 0..target_samples {
        accumulation
            .par_iter_mut()
            .enumerate()
            .for_each(|(pixel_index, total)| {
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                let x = pixel_index as u32 % full_width;
                let y = pixel_index as u32 / full_width;
                let (jitter_x, jitter_y) = sample_jitter(x, y, sample);
                let s = (x as f32 + jitter_x) / full_width as f32;
                let t = 1.0 - (y as f32 + jitter_y) / full_height as f32;
                let color = Render::sample(&scene, camera, s, t);
                *total += Vec3::new(color.r, color.g, color.b);
            });

        if cancel.load(Ordering::Acquire) {
            send_intermediate(
                &sender,
                ProgressiveRenderUpdate::Cancelled { generation },
            );
            return;
        }

        let completed_samples = sample + 1;
        let frame = accumulated_frame(
            full_width,
            full_height,
            &accumulation,
            completed_samples,
        );
        let update = ProgressiveRenderUpdate::Frame {
            generation,
            frame,
            sample: completed_samples,
            target_samples,
            preview: false,
            complete: completed_samples == target_samples,
            elapsed: started.elapsed(),
        };
        if completed_samples == target_samples {
            send_final(&sender, &cancel, update);
        } else {
            send_intermediate(&sender, update);
        }
    }
}

fn render_center_sample(
    scene: &Scene,
    camera: Camera,
    width: u32,
    height: u32,
    cancel: &AtomicBool,
) -> Option<RenderFrame> {
    let mut pixels = vec![Vec3::ZERO; width as usize * height as usize];
    pixels
        .par_iter_mut()
        .enumerate()
        .for_each(|(pixel_index, pixel)| {
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let x = pixel_index as u32 % width;
            let y = pixel_index as u32 / width;
            let s = (x as f32 + 0.5) / width as f32;
            let t = 1.0 - (y as f32 + 0.5) / height as f32;
            let color = Render::sample(scene, camera, s, t);
            *pixel = Vec3::new(color.r, color.g, color.b);
        });
    if cancel.load(Ordering::Acquire) {
        return None;
    }
    Some(accumulated_frame(width, height, &pixels, 1))
}

fn accumulated_frame(
    width: u32,
    height: u32,
    accumulation: &[Vec3],
    samples: u32,
) -> RenderFrame {
    let inverse_samples = 1.0 / samples as f32;
    let mut rgba = vec![0_u8; accumulation.len() * 4];
    rgba.par_chunks_mut(4)
        .zip(accumulation.par_iter())
        .for_each(|(pixel, total)| {
            let color = (*total * inverse_samples).clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
            pixel[0] = color.x.round() as u8;
            pixel[1] = color.y.round() as u8;
            pixel[2] = color.z.round() as u8;
            pixel[3] = 255;
        });
    RenderFrame {
        width,
        height,
        rgba: rgba.into(),
    }
}

fn sample_jitter(x: u32, y: u32, sample: u32) -> (f32, f32) {
    if sample == 0 {
        return (0.5, 0.5);
    }
    let seed = (x as u64)
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add((y as u64).wrapping_mul(0x85EB_CA6B))
        .wrapping_add((sample as u64).wrapping_mul(0xC2B2_AE35));
    (hash_unit(seed), hash_unit(seed ^ 0xA24B_AED4_963E_E407))
}

fn hash_unit(mut value: u64) -> f32 {
    value ^= value >> 33;
    value = value.wrapping_mul(0xff51_afd7_ed55_8ccd);
    value ^= value >> 33;
    value = value.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    value ^= value >> 33;
    ((value >> 40) as u32) as f32 / (1_u32 << 24) as f32
}

fn send_intermediate(
    sender: &SyncSender<ProgressiveRenderUpdate>,
    update: ProgressiveRenderUpdate,
) {
    let _ = sender.try_send(update);
}

fn send_final(
    sender: &SyncSender<ProgressiveRenderUpdate>,
    cancel: &AtomicBool,
    mut update: ProgressiveRenderUpdate,
) {
    loop {
        match sender.try_send(update) {
            Ok(()) => return,
            Err(TrySendError::Full(returned)) => {
                if cancel.load(Ordering::Acquire) {
                    return;
                }
                update = returned;
                thread::sleep(Duration::from_millis(2));
            }
            Err(TrySendError::Disconnected(_)) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::Film;

    #[test]
    fn first_sample_is_centered_and_later_samples_are_deterministic() {
        assert_eq!(sample_jitter(3, 4, 0), (0.5, 0.5));
        assert_eq!(sample_jitter(3, 4, 7), sample_jitter(3, 4, 7));
        assert_ne!(sample_jitter(3, 4, 7), sample_jitter(3, 4, 8));
    }

    #[test]
    fn controller_delivers_preview_and_completed_samples() {
        let mut scene = Scene::new_main1();
        scene.film = Film::new(8, 6);
        let camera = scene.preview_cam;
        let mut controller = ProgressiveRenderController::new();
        let generation = controller.start(&scene, camera, 2);
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut saw_preview = false;
        let mut samples = Vec::new();
        while Instant::now() < deadline {
            for update in controller.poll() {
                if let ProgressiveRenderUpdate::Frame {
                    generation: update_generation,
                    sample,
                    preview,
                    complete,
                    ..
                } = update
                {
                    if update_generation != generation {
                        continue;
                    }
                    saw_preview |= preview;
                    if !preview {
                        samples.push(sample);
                    }
                    if complete {
                        assert!(saw_preview);
                        assert_eq!(sample, 2);
                        assert!(samples.windows(2).all(|pair| pair[0] < pair[1]));
                        return;
                    }
                }
            }
            thread::sleep(Duration::from_millis(2));
        }
        panic!("progressive render did not complete");
    }

    #[test]
    fn restarting_uses_a_new_generation_and_completes_latest_job() {
        let mut scene = Scene::new_main1();
        scene.film = Film::new(8, 6);
        let camera = scene.preview_cam;
        let mut controller = ProgressiveRenderController::new();
        let first = controller.start(&scene, camera, 64);
        let latest = controller.start(&scene, camera, 1);
        assert_ne!(first, latest);

        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            for update in controller.poll() {
                if let ProgressiveRenderUpdate::Frame {
                    generation,
                    complete: true,
                    ..
                } = update
                    && generation == latest
                {
                    return;
                }
            }
            thread::sleep(Duration::from_millis(2));
        }
        panic!("replacement render did not complete");
    }
}
