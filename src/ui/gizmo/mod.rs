//Shared gizmo plumbing. GizmoTranslate lives in translate.rs; GizmoRotate and GizmoScale will reuse everything here.
//
//SPACES, in one place:
//  * A gizmo works in WORLD space. Transform::translation is the object's world position (M = T * R * S), and there is
//    no parenting, so what a translate drag produces is always "a new world position".
//  * GizmoSpace only picks the DIRECTION of the three axes: World = (1,0,0)(0,1,0)(0,0,1),
//    Local = those rotated by the object's rotation. The result is still a world-space offset.
//  * The conversion that actually matters is SCREEN -> WORLD: the mouse is 2D, the axis is a 3D line.
//    We solve it with a camera ray through the mouse and the closest point between that ray and the axis line.
//    (The world <-> local conversion in shape.rs is for ray intersection and is unrelated to gizmos.)

pub mod rotate;
pub mod scale;
pub mod translate;

use eframe::egui::{self, Color32, Pos2};
use glam::{Quat, Vec3};

use crate::{camera::Camera, ray::Ray};
use self::{rotate::GizmoRotate, scale::GizmoScale, translate::GizmoTranslate};
use super::{history::EditKey, selection::Selection, state::EditorState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GizmoSpace {
    World,
    Local,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub const ALL: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

    pub fn unit(self) -> Vec3 {
        match self {
            Axis::X => Vec3::X,
            Axis::Y => Vec3::Y,
            Axis::Z => Vec3::Z,
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Axis::X => Color32::from_rgb(230, 70, 70),
            Axis::Y => Color32::from_rgb(90, 200, 90),
            Axis::Z => Color32::from_rgb(70, 120, 240),
        }
    }
}

//What a gizmo tells the Scene View each frame, so it can decide what else may react to the pointer.
#[derive(Clone, Copy, Debug, Default)]
pub struct GizmoStatus {
    pub hovering: bool, //pointer is over a handle: don't treat a click as an object pick
    pub dragging: bool, //a handle is being dragged: don't orbit the camera
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GizmoMode {
    Translate,
    Rotate,
    Scale,
}

//Owns every gizmo plus the two settings they share (mode and space).
//Only the active mode is drawn or reacts to the pointer; switching modes cancels any drag in progress.
pub struct Gizmos {
    pub mode: GizmoMode,
    pub space: GizmoSpace,
    translate: GizmoTranslate,
    rotate: GizmoRotate,
    scale: GizmoScale,
}

impl Gizmos {
    pub fn new() -> Self {
        Self {
            mode: GizmoMode::Translate,
            space: GizmoSpace::World,
            translate: GizmoTranslate::new(),
            rotate: GizmoRotate::new(),
            scale: GizmoScale::new(),
        }
    }

    pub fn set_mode(&mut self, mode: GizmoMode) {
        if self.mode != mode {
            self.mode = mode;
            self.translate.cancel();
            self.rotate.cancel();
            self.scale.cancel();
        }
    }

    //1 = Translate, 2 = Rotate, 3 = Scale (ignored while a text field has keyboard focus)
    pub fn handle_hotkeys(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let (one, two, three) = ctx.input(|input| {
            (
                input.key_pressed(egui::Key::Num1),
                input.key_pressed(egui::Key::Num2),
                input.key_pressed(egui::Key::Num3),
            )
        });
        if one {
            self.set_mode(GizmoMode::Translate);
        } else if two {
            self.set_mode(GizmoMode::Rotate);
        } else if three {
            self.set_mode(GizmoMode::Scale);
        }
    }

    //"Gizmo Mode: Translate | Rotate | Scale     Gizmo Space: World | Local     [chain] Uniform (Scale mode only)"
    //`uniform_scale` is shared with the Properties panel (EditorState::uniform_scale).
    pub fn show_controls(&mut self, ui: &mut egui::Ui, uniform_scale: &mut bool) {
        //Scale always works along the object's own axes (a world-space non-uniform scale of a rotated object
        //would need shear, which a translation/rotation/scale transform can't store), so Space doesn't apply to it.
        let space_enabled = self.mode != GizmoMode::Scale;
        ui.horizontal_wrapped(|ui| {
            ui.label("Gizmo Mode:");
            let mut mode = self.mode;
            ui.selectable_value(&mut mode, GizmoMode::Translate, "Translate")
                .on_hover_text("Shortcut: 1");
            ui.selectable_value(&mut mode, GizmoMode::Rotate, "Rotate")
                .on_hover_text("Shortcut: 2");
            ui.selectable_value(&mut mode, GizmoMode::Scale, "Scale")
                .on_hover_text("Shortcut: 3. Always uses the object's own axes.");
            self.set_mode(mode);

            ui.separator();
            ui.label("Gizmo Space:");
            ui.add_enabled_ui(space_enabled, |ui| {
                ui.selectable_value(&mut self.space, GizmoSpace::World, "World");
                ui.selectable_value(&mut self.space, GizmoSpace::Local, "Local");
            });

            if self.mode == GizmoMode::Scale {
                ui.separator();
                ui.toggle_value(uniform_scale, "\u{1F517} Uniform")
                    .on_hover_text("Scale all three axes together, keeping their proportions");
            }
        });
    }

    //Input only: call BEFORE camera navigation and picking, paint() afterwards.
    pub fn interact(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        rect: egui::Rect,
        state: &mut EditorState,
    ) -> GizmoStatus {
        match self.mode {
            GizmoMode::Translate => self.translate.interact(ui, response, rect, self.space, state),
            GizmoMode::Rotate => self.rotate.interact(ui, response, rect, self.space, state),
            GizmoMode::Scale => self.scale.interact(ui, response, rect, state),
        }
    }

    pub fn paint(&self, painter: &egui::Painter, state: &EditorState, rect: egui::Rect) {
        match self.mode {
            GizmoMode::Translate => self.translate.paint(painter, state, rect, self.space),
            GizmoMode::Rotate => self.rotate.paint(painter, state, rect, self.space),
            GizmoMode::Scale => self.scale.paint(painter, state, rect),
        }
    }
}

//What the gizmo is attached to: the selected object, or the selected point light.
pub struct GizmoTarget {
    pub selection: Selection,
    pub origin: Vec3,
    pub rotation: Quat, //identity for lights
    pub scale: Vec3,    //one for lights
}

pub fn target_of(state: &EditorState) -> Option<GizmoTarget> {
    let selection = state.selection();
    match selection {
        Selection::Object(index) => {
            let transform = state.scene.scene_objects[index].get_transform();
            Some(GizmoTarget {
                selection,
                origin: transform.get_translation(),
                rotation: transform.get_rotation(),
                scale: transform.get_scale(),
            })
        }
        Selection::Light(index) => Some(GizmoTarget {
            selection,
            origin: state.scene.scene_lights[index].get_position(),
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }),
        Selection::Ambient | Selection::None => None,
    }
}

//Write a new world position through the same setters and undo keys the Properties panel uses,
//so the two stay in sync and drags are one undo step.
pub fn move_target(state: &mut EditorState, selection: Selection, position: Vec3) {
    match selection {
        Selection::Object(index) => {
            state.begin_scene_edit(EditKey::Transform(index));
            state.scene.scene_objects[index]
                .get_transform_mut()
                .set_translation(position);
        }
        Selection::Light(index) => {
            state.begin_scene_edit(EditKey::PointLight(index));
            let mut light = state.scene.scene_lights[index];
            light.set_position(position);
            state.scene.scene_lights[index] = light;
        }
        Selection::Ambient | Selection::None => return,
    }
    state.mark_scene_changed();
}

//Write a new rotation through the same setter and undo key as the Properties panel. Objects only (lights have no rotation).
pub fn rotate_target(state: &mut EditorState, selection: Selection, rotation: Quat) {
    if let Selection::Object(index) = selection {
        state.begin_scene_edit(EditKey::Transform(index));
        state.scene.scene_objects[index]
            .get_transform_mut()
            .set_rotation(rotation);
        state.mark_scene_changed();
    }
}

//Write a new scale through the same setter and undo key as the Properties panel. Objects only.
pub fn scale_target(state: &mut EditorState, selection: Selection, scale: Vec3) {
    if let Selection::Object(index) = selection {
        state.begin_scene_edit(EditKey::Transform(index));
        state.scene.scene_objects[index].get_transform_mut().set_scale(scale);
        state.mark_scene_changed();
    }
}

//The gizmo target if (and only if) an object is selected: lights have no rotation or scale
pub fn object_target(state: &EditorState) -> Option<GizmoTarget> {
    target_of(state).filter(|target| matches!(target.selection, Selection::Object(_)))
}

//The three axis directions in WORLD space for the current space mode (shared by every gizmo)
pub fn axis_directions(space: GizmoSpace, target: &GizmoTarget) -> [Vec3; 3] {
    Axis::ALL.map(|axis| match space {
        GizmoSpace::World => axis.unit(),
        GizmoSpace::Local => (target.rotation * axis.unit()).normalize_or_zero(),
    })
}

//World <-> screen helper for the Scene View image rect. Holds copies only, so it never borrows the state.
pub struct ScreenFrame {
    camera: Camera,
    rect: egui::Rect,
    eye: Vec3,
    forward: Vec3,
    focal_px: f32, //pixels per world unit at depth 1
}

impl ScreenFrame {
    pub fn new(state: &EditorState, rect: egui::Rect) -> Self {
        let camera = state.editor_camera.camera();
        let [_, _, w] = camera.get_basis();
        Self {
            camera,
            rect,
            eye: camera.get_position(),
            forward: -w,
            focal_px: (rect.height() * 0.5) / (camera.get_fov().to_radians() * 0.5).tan(),
        }
    }

    pub fn depth(&self, point: Vec3) -> f32 {
        (point - self.eye).dot(self.forward)
    }

    //None if the point is behind the camera
    pub fn project(&self, point: Vec3) -> Option<Pos2> {
        if self.depth(point) <= 0.0 {
            return None;
        }
        let (uv, _) = self.camera.project_point(point)?;
        Some(egui::pos2(
            self.rect.left() + uv.x * self.rect.width(),
            self.rect.bottom() - uv.y * self.rect.height(),
        ))
    }

    //World length that covers `pixels` on screen at the depth of `at` (keeps gizmos a constant on-screen size)
    pub fn world_length(&self, at: Vec3, pixels: f32) -> f32 {
        pixels * self.depth(at).max(0.01) / self.focal_px
    }

    //Camera ray through a screen position (same mapping as picking)
    pub fn ray_through(&self, pos: Pos2) -> Ray {
        let s = (pos.x - self.rect.left()) / self.rect.width();
        let t = 1.0 - (pos.y - self.rect.top()) / self.rect.height();
        self.camera.get_perspective_ray(s, t)
    }
}

//Parameter t of the point on the axis line (axis_origin + t * axis_dir) that is closest to the ray.
//Closest points between two lines P(s) = O + s*u and Q(t) = Q0 + t*v:
//  w0 = O - Q0, a = u.u, b = u.v, c = v.v, d = u.w0, e = v.w0     =>     t = (a*e - b*d) / (a*c - b*b)
//None when the ray is nearly parallel to the axis (looking straight down it): the answer blows up there.
pub fn closest_axis_param(ray: &Ray, axis_origin: Vec3, axis_dir: Vec3) -> Option<f32> {
    let u = ray.get_direction();
    let v = axis_dir;
    let w0 = ray.get_origin() - axis_origin;
    let (a, b, c) = (u.dot(u), u.dot(v), v.dot(v));
    let (d, e) = (u.dot(w0), v.dot(w0));
    let denominator = a * c - b * b;
    if denominator < 1.0e-3 * a * c {
        return None;
    }
    Some((a * e - b * d) / denominator)
}

//Distance from point p to the segment a-b, in screen pixels
pub fn distance_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let length_squared = ab.length_sq();
    if length_squared <= f32::EPSILON {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / length_squared).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closest_axis_param_finds_where_the_ray_passes_over_the_axis() {
        //ray from (3, 0, 10) looking down -Z passes over x = 3 on the X axis
        let ray = Ray::new(Vec3::new(3.0, 0.0, 10.0), -Vec3::Z);
        let t = closest_axis_param(&ray, Vec3::ZERO, Vec3::X).unwrap();
        assert!((t - 3.0).abs() < 1.0e-5);
    }

    #[test]
    fn closest_axis_param_respects_the_axis_origin() {
        let ray = Ray::new(Vec3::new(3.0, 0.0, 10.0), -Vec3::Z);
        let t = closest_axis_param(&ray, Vec3::new(1.0, 0.0, 0.0), Vec3::X).unwrap();
        assert!((t - 2.0).abs() < 1.0e-5);
    }

    #[test]
    fn closest_axis_param_gives_up_when_ray_is_parallel_to_axis() {
        let ray = Ray::new(Vec3::new(0.0, 1.0, 0.0), Vec3::X);
        assert!(closest_axis_param(&ray, Vec3::ZERO, Vec3::X).is_none());
    }

    #[test]
    fn segment_distance_covers_middle_and_ends() {
        let (a, b) = (egui::pos2(0.0, 0.0), egui::pos2(10.0, 0.0));
        assert!((distance_to_segment(egui::pos2(5.0, 3.0), a, b) - 3.0).abs() < 1.0e-5);
        assert!((distance_to_segment(egui::pos2(-4.0, 3.0), a, b) - 5.0).abs() < 1.0e-5);
        assert!((distance_to_segment(egui::pos2(13.0, 4.0), a, b) - 5.0).abs() < 1.0e-5);
    }
}