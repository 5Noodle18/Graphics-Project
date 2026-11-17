//Editor camera. State is a target point plus yaw / pitch / distance (spherical coordinates around it).
//Every frame it can hand back a plain LookAt `Camera` for the renderer, so camera.rs stays as it is.
//
//Controls (inside SceneView):
//  left-drag            orbit around the target
//  shift+left / middle  pan (moves the target sideways / up-down)
//  scroll               zoom (changes distance)
//  right-drag           look around from the eye; hold W/A/S/D (+Q/E down/up, Shift = faster) to fly
//
//Yaw 0 puts the eye on the +Z side of the target looking toward -Z (same as the default camera).
//Positive pitch puts the eye ABOVE the target looking down; negative looks up from below.
//Pitch is clamped just short of straight up/down so the camera basis never degenerates.

use eframe::egui::{self, Key, PointerButton};
use glam::Vec3;

use crate::camera::Camera;

const MIN_DISTANCE: f32 = 0.1;
const MAX_DISTANCE: f32 = 1000.0;
const PITCH_LIMIT: f32 = 1.553_343;     //89 degrees in radians
const ORBIT_SENSITIVITY: f32 = 0.005;   //radians per pixel
const PAN_SENSITIVITY: f32 = 0.0015;    //scaled by distance so panning feels the same at any zoom
const ZOOM_SENSITIVITY: f32 = 0.01;
const FLY_SPEED: f32 = 5.0;             //units per second
const FLY_BOOST: f32 = 3.0;             //Shift multiplier

#[derive(Clone, Copy, Debug)]
pub struct CameraController {
    target: Vec3,
    yaw: f32,       //radians, around the world Y axis
    pitch: f32,     //radians, clamped to +-PITCH_LIMIT
    distance: f32,  //eye <-> target, always > 0

    //carried over so the controller can rebuild an equivalent Camera
    aspect: f32,
    fov: f32,
    viewplane_distance: f32,
}

impl CameraController {
    //Start from an existing LookAt camera (e.g. one of the scene's preset cameras)
    pub fn from_camera(camera: &Camera) -> Self {
        let target = camera.get_target_position();
        let offset = camera.get_position() - target;
        let distance = offset.length().max(MIN_DISTANCE);

        Self {
            target,
            yaw: offset.x.atan2(offset.z),
            pitch: (offset.y / distance).clamp(-1.0, 1.0).asin().clamp(-PITCH_LIMIT, PITCH_LIMIT),
            distance,
            aspect: camera.get_aspect(),
            fov: camera.get_fov(),
            viewplane_distance: camera.get_viewplane_distance(),
        }
    }

    //eye relative to the target
    fn offset(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        self.distance * Vec3::new(cos_pitch * sin_yaw, sin_pitch, cos_pitch * cos_yaw)
    }

    pub fn eye(&self) -> Vec3 {
        self.target + self.offset()
    }

    pub fn target(&self) -> Vec3 {
        self.target
    }

    //The LookAt camera the renderer uses. Cheap: just a handful of vector ops.
    pub fn camera(&self) -> Camera {
        Camera::new(self.eye(), self.target, self.aspect, self.fov, self.viewplane_distance)
    }

    //camera-local right (u) and up (v), same convention as Camera::calculate_basis
    fn right_up(&self) -> (Vec3, Vec3) {
        let w = self.offset().normalize();
        let u = Vec3::Y.cross(w).normalize();
        let v = w.cross(u);
        (u, v)
    }

    // ---------- operations (all take raw pixel deltas, so they're easy to reuse from a gizmo or hotkeys) ---------- //

    //Eye swings around the fixed target. Dragging right moves the scene right; dragging down shows more of the top.
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * ORBIT_SENSITIVITY;
        self.pitch = (self.pitch + dy * ORBIT_SENSITIVITY).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    //Eye stays put, the view turns. Implemented by rotating then moving the target to keep the eye where it was.
    pub fn look(&mut self, dx: f32, dy: f32) {
        let eye = self.eye();
        self.orbit(dx, dy);
        self.target = eye - self.offset();
    }

    //Slide the target (and so the eye) in the camera's own right/up plane
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let (right, up) = self.right_up();
        let scale = self.distance * PAN_SENSITIVITY;
        self.target += -right * dx * scale + up * dy * scale;
    }

    pub fn zoom(&mut self, scroll: f32) {
        self.distance = (self.distance * (-scroll * ZOOM_SENSITIVITY).exp()).clamp(MIN_DISTANCE, MAX_DISTANCE);
    }

    //Move eye+target together. Axes are in -1..1: forward along the view direction, right, and world up.
    pub fn fly(&mut self, forward: f32, right: f32, up: f32, speed: f32) {
        let (right_dir, _) = self.right_up();
        let forward_dir = -self.offset().normalize();
        self.target += (forward_dir * forward + right_dir * right + Vec3::Y * up) * speed;
    }

    //Re-center on a point (e.g. the selected object)
    pub fn focus(&mut self, point: Vec3, distance: f32) {
        self.target = point;
        self.distance = distance.clamp(MIN_DISTANCE, MAX_DISTANCE);
    }

    //Reads mouse/keyboard from the SceneView image response. Returns true if the camera moved.
    pub fn handle_input(&mut self, ui: &egui::Ui, response: &egui::Response) -> bool {
        let mut changed = false;
        let delta = response.drag_delta();

        if response.dragged_by(PointerButton::Primary) {
            if ui.input(|i| i.modifiers.shift) {
                self.pan(delta.x, delta.y);
            } else {
                self.orbit(delta.x, delta.y);
            }
            changed |= delta != egui::Vec2::ZERO;
        }

        if response.dragged_by(PointerButton::Middle) {
            self.pan(delta.x, delta.y);
            changed |= delta != egui::Vec2::ZERO;
        }

        if response.dragged_by(PointerButton::Secondary) {
            self.look(delta.x, delta.y);
            changed |= delta != egui::Vec2::ZERO;

            //WASD fly while right mouse is held
            let (axis_forward, axis_right, axis_up, dt, boost) = ui.input(|i| {
                let axis = |positive: Key, negative: Key| {
                    (i.key_down(positive) as i32 - i.key_down(negative) as i32) as f32
                };
                (
                    axis(Key::W, Key::S),
                    axis(Key::D, Key::A),
                    axis(Key::E, Key::Q),
                    i.stable_dt,
                    if i.modifiers.shift { FLY_BOOST } else { 1.0 },
                )
            });
            if axis_forward != 0.0 || axis_right != 0.0 || axis_up != 0.0 {
                self.fly(axis_forward, axis_right, axis_up, FLY_SPEED * boost * dt);
                changed = true;
                ui.ctx().request_repaint(); //keep frames coming while a key is held
            }
        }

        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.zoom(scroll);
                changed = true;
            }
        }

        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn controller() -> CameraController {
        CameraController::from_camera(&Camera::new(
            Vec3::new(0.0, 0.0, 5.0),
            Vec3::ZERO,
            4.0 / 3.0,
            60.0,
            1.0,
        ))
    }

    #[test]
    fn round_trips_through_a_lookat_camera() {
        let c = controller();
        assert!((c.eye() - Vec3::new(0.0, 0.0, 5.0)).length() < 1e-5);
        assert!((c.camera().get_position() - c.eye()).length() < 1e-5);
    }

    #[test]
    fn pitch_is_clamped_short_of_the_poles() {
        let mut c = controller();
        c.orbit(0.0, 1.0e6);
        assert!(c.pitch <= PITCH_LIMIT);
        let basis = c.camera().get_basis();
        assert!(basis.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn orbit_keeps_distance_to_target() {
        let mut c = controller();
        c.orbit(123.0, -45.0);
        assert!(((c.eye() - c.target()).length() - 5.0).abs() < 1e-4);
    }

    #[test]
    fn look_keeps_the_eye_fixed() {
        let mut c = controller();
        let eye = c.eye();
        c.look(80.0, 30.0);
        assert!((c.eye() - eye).length() < 1e-4);
    }

    #[test]
    fn zoom_never_reaches_zero() {
        let mut c = controller();
        c.zoom(1.0e6);
        assert!(c.distance >= MIN_DISTANCE);
    }
}