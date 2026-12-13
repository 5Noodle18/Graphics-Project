//GizmoScale: three handles (X red, Y green, Z blue), each a line ending in a cube, on the selected object.
//Dragging a handle scales the object along that one axis. With "Uniform" on (EditorState::uniform_scale), dragging any
//handle scales all three axes by the same factor, keeping the object's proportions.
//
//SPACE: scale always uses the object's OWN axes. Transform stores translation, rotation and scale as T * R * S, so scale
//is applied in the object's local frame; scaling a rotated object along a world axis would need shear, which that
//representation can't hold. That is why the World/Local switch doesn't apply here (Unity behaves the same way).
//
//How a drag works (same ray-vs-axis-line solve as GizmoTranslate):
//  1. On press, remember the starting scale, the axis, the handle's world length L, and start_param (where along the
//     axis the cursor was pointing).
//  2. Every frame: factor = 1 + (param - start_param) / L. Dragging outward by one handle length doubles the scale,
//     inward shrinks it, and it doesn't matter where along the line you grabbed.
//  3. new scale = start scale with that axis (or all three, when Uniform) multiplied by factor.
//While dragging, the cube follows the cursor (the handle is drawn at L * factor).

use eframe::egui::{self, Color32, PointerButton, Pos2, Stroke};
use glam::Vec3;

use super::{
    axis_directions, closest_axis_param, distance_to_segment, object_target, scale_target, Axis,
    GizmoSpace, GizmoStatus, GizmoTarget, ScreenFrame,
};
use crate::ui::state::EditorState;

const HANDLE_PIXELS: f32 = 90.0;        //on-screen handle length, regardless of camera distance
const CUBE_HALF_PX: f32 = 6.0;
const PICK_PX: f32 = 8.0;
const MIN_SCREEN_LENGTH_PX: f32 = 20.0; //a handle pointing nearly at the camera shrinks to nothing: hide it
const MIN_FACTOR: f32 = 0.01;           //never drag a scale to zero or negative
const MIN_SCALE: f32 = 0.01;
const HIGHLIGHT: Color32 = Color32::from_rgb(255, 230, 90);

#[derive(Clone, Copy)]
struct Drag {
    axis: Axis,
    direction: Vec3,        //the object's local axis in world space, fixed for the drag
    start_scale: Vec3,
    start_param: f32,
    start_length: f32,      //world length of the handle when the drag began
    factor: f32,            //current scale factor, for drawing the cube where the cursor is
}

pub struct GizmoScale {
    hovered: Option<Axis>,
    drag: Option<Drag>,
}

impl GizmoScale {
    pub fn new() -> Self {
        Self { hovered: None, drag: None }
    }

    //Forget hover/drag state (used when the gizmo mode changes)
    pub fn cancel(&mut self) {
        self.hovered = None;
        self.drag = None;
    }

    //Screen endpoints of a handle of the given world length
    fn segment(frame: &ScreenFrame, origin: Vec3, direction: Vec3, world_length: f32) -> Option<(Pos2, Pos2)> {
        Some((frame.project(origin)?, frame.project(origin + direction * world_length)?))
    }

    //A resting handle: hidden if it's too foreshortened to use
    fn handle_segment(frame: &ScreenFrame, origin: Vec3, direction: Vec3) -> Option<(Pos2, Pos2)> {
        let length = frame.world_length(origin, HANDLE_PIXELS);
        let (start, end) = Self::segment(frame, origin, direction, length)?;
        (start.distance(end) >= MIN_SCREEN_LENGTH_PX).then_some((start, end))
    }

    fn hit_test(frame: &ScreenFrame, target: &GizmoTarget, directions: [Vec3; 3], pos: Pos2) -> Option<Axis> {
        Axis::ALL
            .iter()
            .zip(directions)
            .filter_map(|(&axis, direction)| {
                let (start, end) = Self::handle_segment(frame, target.origin, direction)?;
                let distance = distance_to_segment(pos, start, end);
                (distance <= PICK_PX).then_some((axis, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(axis, _)| axis)
    }

    //Input only. Call BEFORE camera navigation and picking; paint() draws afterwards.
    pub fn interact(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        rect: egui::Rect, //the rect the image is actually painted in (NOT response.rect)
        state: &mut EditorState,
    ) -> GizmoStatus {
        let Some(target) = object_target(state) else {
            self.cancel();
            return GizmoStatus::default();
        };
        let frame = ScreenFrame::new(state, rect);
        let directions = axis_directions(GizmoSpace::Local, &target); //scale is always along the object's own axes

        //1. a drag in progress
        if let Some(mut drag) = self.drag {
            if response.dragged_by(PointerButton::Primary) {
                if let Some(pos) = response.interact_pointer_pos() {
                    if let Some(param) =
                        closest_axis_param(&frame.ray_through(pos), target.origin, drag.direction)
                    {
                        drag.factor = drag_factor(param, drag.start_param, drag.start_length);
                        let scale = scaled(drag.start_scale, drag.axis, drag.factor, state.uniform_scale);
                        scale_target(state, target.selection, scale);
                    }
                }
                self.drag = Some(drag);
                return GizmoStatus { hovering: true, dragging: true };
            }
            self.drag = None; //released
        }

        //2. hover highlight
        self.hovered = response
            .hover_pos()
            .and_then(|pos| Self::hit_test(&frame, &target, directions, pos));

        //3. start a drag from where the button went down
        if response.drag_started_by(PointerButton::Primary) {
            if let Some(press) = ui.input(|input| input.pointer.press_origin()) {
                if let Some(axis) = Self::hit_test(&frame, &target, directions, press) {
                    let direction = directions[axis as usize];
                    if let Some(start_param) =
                        closest_axis_param(&frame.ray_through(press), target.origin, direction)
                    {
                        self.drag = Some(Drag {
                            axis,
                            direction,
                            start_scale: target.scale,
                            start_param,
                            start_length: frame.world_length(target.origin, HANDLE_PIXELS),
                            factor: 1.0,
                        });
                        self.hovered = Some(axis);
                        return GizmoStatus { hovering: true, dragging: true };
                    }
                }
            }
        }

        GizmoStatus {
            hovering: self.hovered.is_some(),
            dragging: false,
        }
    }

    pub fn paint(&self, painter: &egui::Painter, state: &EditorState, rect: egui::Rect) {
        let Some(target) = object_target(state) else {
            return;
        };
        let frame = ScreenFrame::new(state, rect);
        let directions = axis_directions(GizmoSpace::Local, &target);

        for (axis, direction) in Axis::ALL.into_iter().zip(directions) {
            //while dragging, the dragged handle (or all three, when Uniform) is drawn at its scaled length
            let scaling = self
                .drag
                .filter(|drag| drag.axis == axis || state.uniform_scale);
            let segment = match scaling {
                Some(drag) => Self::segment(&frame, target.origin, direction, drag.start_length * drag.factor),
                None => Self::handle_segment(&frame, target.origin, direction),
            };
            let Some((start, end)) = segment else {
                continue;
            };
            let active = self.hovered == Some(axis) || scaling.is_some();
            draw_handle(painter, start, end, if active { HIGHLIGHT } else { axis.color() });
        }

        if let Some(origin) = frame.project(target.origin) {
            painter.circle_filled(origin, 4.0, Color32::WHITE);
            painter.circle_stroke(origin, 4.0, Stroke::new(1.0_f32, Color32::from_gray(30)));
        }
    }
}

fn draw_handle(painter: &egui::Painter, start: Pos2, end: Pos2, color: Color32) {
    let dark = Color32::from_rgba_unmultiplied(20, 20, 20, 200);

    //shaft: dark underlay first so it reads on any background
    painter.line_segment([start, end], Stroke::new(5.0_f32, dark));
    painter.line_segment([start, end], Stroke::new(3.0_f32, color));

    //cube
    let cube = egui::Rect::from_center_size(end, egui::vec2(CUBE_HALF_PX * 2.0, CUBE_HALF_PX * 2.0));
    painter.rect_filled(cube, 0.0, color);
    painter.add(egui::Shape::closed_line(
        vec![cube.left_top(), cube.right_top(), cube.right_bottom(), cube.left_bottom()],
        Stroke::new(1.0_f32, dark),
    ));
}

//Scale factor for a drag: one handle length outward from where you grabbed doubles the scale
fn drag_factor(param: f32, start_param: f32, start_length: f32) -> f32 {
    (1.0 + (param - start_param) / start_length.max(1.0e-6)).max(MIN_FACTOR)
}

//Apply a factor to one axis, or to all three when Uniform
fn scaled(start: Vec3, axis: Axis, factor: f32, uniform: bool) -> Vec3 {
    let mut scale = start;
    if uniform {
        scale *= factor;
    } else {
        scale[axis as usize] *= factor;
    }
    scale.max(Vec3::splat(MIN_SCALE))
}

//For the Properties panel's Scale row with Uniform on: you edited one box, so scale all three by that box's ratio.
//(Keeps the object's proportions. Change this to `Vec3::splat(after[changed])` if you'd rather force equal values.)
pub fn linked_scale(before: Vec3, after: Vec3) -> Vec3 {
    let changed = (0..3)
        .max_by(|&a, &b| {
            (after[a] - before[a])
                .abs()
                .total_cmp(&(after[b] - before[b]).abs())
        })
        .unwrap_or(0);
    if before[changed].abs() <= 1.0e-6 {
        return after;
    }
    before * (after[changed] / before[changed])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_factor_doubles_after_one_handle_length_outward() {
        assert!((drag_factor(3.0, 1.0, 2.0) - 2.0).abs() < 1.0e-6);
        assert!((drag_factor(1.0, 1.0, 2.0) - 1.0).abs() < 1.0e-6);
        assert!((drag_factor(0.0, 1.0, 2.0) - 0.5).abs() < 1.0e-6);
    }

    #[test]
    fn drag_factor_never_goes_to_zero_or_negative() {
        assert_eq!(drag_factor(-100.0, 1.0, 2.0), MIN_FACTOR);
    }

    #[test]
    fn scaled_changes_one_axis_or_all_three() {
        let start = Vec3::new(1.0, 2.0, 3.0);
        assert_eq!(scaled(start, Axis::Y, 2.0, false), Vec3::new(1.0, 4.0, 3.0));
        assert_eq!(scaled(start, Axis::Y, 2.0, true), Vec3::new(2.0, 4.0, 6.0));
    }

    #[test]
    fn linked_scale_keeps_proportions_from_whichever_box_changed() {
        let before = Vec3::new(1.0, 2.0, 3.0);
        assert!((linked_scale(before, Vec3::new(2.0, 2.0, 3.0)) - Vec3::new(2.0, 4.0, 6.0)).length() < 1.0e-5);
        assert!((linked_scale(before, Vec3::new(1.0, 2.0, 1.5)) - Vec3::new(0.5, 1.0, 1.5)).length() < 1.0e-5);
        assert_eq!(linked_scale(before, before), before);
    }
}