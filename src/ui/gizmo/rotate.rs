//GizmoRotate: three rings (X red, Y green, Z blue) around the selected object, one per axis.
//Grab a ring and drag to spin the object about that axis.
//
//The drag is a straight "swipe", not a circular motion (like Unity):
//  1. On press, find the ring segment under the cursor and take its on-screen DIRECTION OF INCREASING ANGLE
//     (the tangent). This is measured on screen, so it's right from any camera angle, even when the ring is edge-on.
//  2. Every frame, project the cursor's movement since the press onto that tangent.
//  3. angle = projected distance / ring radius in pixels, so for small drags it matches following the ring exactly,
//     but you don't have to keep circling: swiping along the tangent keeps spinning it.
//Rotation is applied about the axis as it was when the drag started: new = axis_angle(axis, angle) * start_rotation.
//
//Only the camera-facing half of each ring is solid and grabbable; the far half is drawn faint.

use eframe::egui::{self, Color32, PointerButton, Pos2, Stroke, Vec2};
use glam::{Quat, Vec3};

use super::{
    axis_directions, distance_to_segment, rotate_target, target_of, Axis, GizmoSpace, GizmoStatus,
    GizmoTarget, ScreenFrame,
};
use crate::ui::{selection::Selection, state::EditorState};

const RING_PIXELS: f32 = 80.0;      //on-screen ring radius, regardless of camera distance
const SEGMENTS: usize = 72;
const PICK_PX: f32 = 8.0;           //distance to tolerate pixel misses
const MIN_TANGENT_PX: f32 = 0.5;    //angle to tolerate to drag ring
const BACK_ALPHA: u8 = 70;
const HIGHLIGHT: Color32 = Color32::from_rgb(255, 230, 90);

#[derive(Clone, Copy)]
struct RingPoint {
    screen: Pos2,
    front: bool, //on the camera-facing half of the ring
}

#[derive(Clone, Copy)]
struct Drag {
    axis: Axis,
    direction: Vec3,        //world-space rotation axis, fixed for the whole drag
    start_rotation: Quat,
    press: Pos2,
    tangent: Vec2,          //unit screen direction of increasing angle at the grab point
}

pub struct GizmoRotate {
    hovered: Option<Axis>,
    drag: Option<Drag>,
}

impl GizmoRotate {
    pub fn new() -> Self {
        Self { 
            hovered: None, 
            drag: None 
        }
    }

    //Forget hover/drag state (used when the gizmo mode changes)
    pub fn cancel(&mut self) {
        self.hovered = None;
        self.drag = None;
    }

    //Input only. Call BEFORE camera navigation and picking; paint() draws afterwards.
    pub fn interact(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        rect: egui::Rect, //the rect the image is actually painted in (NOT response.rect)
        space: GizmoSpace,
        state: &mut EditorState,
    ) -> GizmoStatus {
        let Some(target) = rotation_target(state) else {
            self.cancel();
            return GizmoStatus::default();
        };
        let frame = ScreenFrame::new(state, rect);
        let directions = axis_directions(space, &target);

        //1. a drag in progress
        if let Some(drag) = self.drag {
            if response.dragged_by(PointerButton::Primary) {
                if let Some(pos) = response.interact_pointer_pos() {
                    let angle = drag_angle(pos - drag.press, drag.tangent);
                    let rotation =
                        (Quat::from_axis_angle(drag.direction, angle) * drag.start_rotation).normalize();
                    rotate_target(state, target.selection, rotation);
                }
                return GizmoStatus { hovering: true, dragging: true };
            }
            self.drag = None; //released
        }

        //2. hover highlight
        self.hovered = response
            .hover_pos()
            .and_then(|pos| Self::hit_test(&frame, &target, directions, pos))
            .map(|(axis, _)| axis);

        //3. start a drag from where the button went down
        if response.drag_started_by(PointerButton::Primary) {
            if let Some(press) = ui.input(|input| input.pointer.press_origin()) {
                if let Some((axis, tangent)) = Self::hit_test(&frame, &target, directions, press) {
                    self.drag = Some(Drag {
                        axis,
                        direction: directions[axis as usize],
                        start_rotation: target.rotation,
                        press,
                        tangent,
                    });
                    self.hovered = Some(axis);
                    return GizmoStatus { hovering: true, dragging: true };
                }
            }
        }

        GizmoStatus {
            hovering: self.hovered.is_some(),
            dragging: false,
        }
    }

    pub fn paint(&self, painter: &egui::Painter, state: &EditorState, rect: egui::Rect, space: GizmoSpace) {
        let Some(target) = rotation_target(state) else {
            return;
        };
        let frame = ScreenFrame::new(state, rect);
        let directions = axis_directions(space, &target);

        let rings: Vec<(Axis, bool, Vec<Option<RingPoint>>)> = Axis::ALL
            .into_iter()
            .zip(directions)
            .map(|(axis, direction)| {
                let active = self.hovered == Some(axis) || self.drag.is_some_and(|drag| drag.axis == axis);
                (axis, active, ring(&frame, target.origin, direction))
            })
            .collect();

        //pass 1: far halves of every ring, faint, so near halves always draw over them
        for (axis, active, points) in &rings {
            let base = if *active { HIGHLIGHT } else { axis.color() };
            let faint = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), BACK_ALPHA);
            for pair in points.windows(2) {
                let (Some(a), Some(b)) = (pair[0], pair[1]) else { continue };
                if !(a.front && b.front) {
                    painter.line_segment([a.screen, b.screen], Stroke::new(1.5, faint));
                }
            }
        }

        //pass 2: near halves, solid with a dark underlay so they read on any background
        let dark = Color32::from_rgba_unmultiplied(20, 20, 20, 200);
        for (axis, active, points) in &rings {
            let base = if *active { HIGHLIGHT } else { axis.color() };
            let width = if *active { 3.5 } else { 2.5 };
            for pair in points.windows(2) {
                let (Some(a), Some(b)) = (pair[0], pair[1]) else { continue };
                if a.front && b.front {
                    painter.line_segment([a.screen, b.screen], Stroke::new(width + 2.0, dark));
                }
            }
            for pair in points.windows(2) {
                let (Some(a), Some(b)) = (pair[0], pair[1]) else { continue };
                if a.front && b.front {
                    painter.line_segment([a.screen, b.screen], Stroke::new(width, base));
                }
            }
        }

        if let Some(origin) = frame.project(target.origin) {
            painter.circle_filled(origin, 4.0, Color32::WHITE);
            painter.circle_stroke(origin, 4.0, Stroke::new(1.0, Color32::from_gray(30)));
        }
    }

    //Nearest ring segment (near half only) within PICK_PX of `pos`: the axis and its screen tangent there.
    fn hit_test(
        frame: &ScreenFrame,
        target: &GizmoTarget,
        directions: [Vec3; 3],
        pos: Pos2,
    ) -> Option<(Axis, Vec2)> {
        let mut best: Option<(Axis, f32, Vec2)> = None;
        for (axis, direction) in Axis::ALL.into_iter().zip(directions) {
            let points = ring(frame, target.origin, direction);
            for pair in points.windows(2) {
                let (Some(a), Some(b)) = (pair[0], pair[1]) else { continue };
                if !(a.front && b.front) {
                    continue;
                }
                let distance = distance_to_segment(pos, a.screen, b.screen);
                let tangent = b.screen - a.screen; //points toward increasing angle
                if distance <= PICK_PX
                    && tangent.length() >= MIN_TANGENT_PX
                    && best.map_or(true, |(_, best_distance, _)| distance < best_distance)
                {
                    best = Some((axis, distance, tangent.normalized()));
                }
            }
        }
        best.map(|(axis, _, tangent)| (axis, tangent))
    }
}

//Rotation only makes sense for objects (lights are just a position)
fn rotation_target(state: &EditorState) -> Option<GizmoTarget> {
    target_of(state).filter(|target| matches!(target.selection, Selection::Object(_)))
}

//Two perpendicular unit vectors (u, v) in the plane normal to `axis`, with u x v = axis,
//so angle theta -> cos(theta)*u + sin(theta)*v turns in the right-hand direction about `axis`.
fn ring_basis(axis: Vec3) -> (Vec3, Vec3) {
    let helper = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = (helper - axis * axis.dot(helper)).normalize();
    (u, axis.cross(u))
}

//The ring's points in screen space, in order of increasing angle (None where a point is behind the camera)
fn ring(frame: &ScreenFrame, center: Vec3, direction: Vec3) -> Vec<Option<RingPoint>> {
    let radius = frame.world_length(center, RING_PIXELS);
    let (u, v) = ring_basis(direction);
    let center_depth = frame.depth(center);
    (0..=SEGMENTS)
        .map(|index| {
            let angle = std::f32::consts::TAU * index as f32 / SEGMENTS as f32;
            let point = center + radius * (angle.cos() * u + angle.sin() * v);
            Some(RingPoint {
                screen: frame.project(point)?,
                front: frame.depth(point) <= center_depth,
            })
        })
        .collect()
}

//Cursor movement since the press, projected on the grab-point tangent, as radians of rotation
fn drag_angle(delta: Vec2, tangent: Vec2) -> f32 {
    delta.dot(tangent) / RING_PIXELS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_basis_is_orthonormal_and_right_handed() {
        for axis in [Vec3::X, Vec3::Y, Vec3::Z, Vec3::new(1.0, 2.0, 3.0).normalize()] {
            let (u, v) = ring_basis(axis);
            assert!((u.length() - 1.0).abs() < 1.0e-5 && (v.length() - 1.0).abs() < 1.0e-5);
            assert!(u.dot(v).abs() < 1.0e-5 && u.dot(axis).abs() < 1.0e-5);
            assert!((u.cross(v) - axis).length() < 1.0e-5);
        }
    }

    #[test]
    fn drag_angle_only_counts_motion_along_the_tangent() {
        let tangent = egui::vec2(1.0, 0.0);
        //80px along the tangent is one radian; sideways motion adds nothing
        assert!((drag_angle(egui::vec2(80.0, 25.0), tangent) - 1.0).abs() < 1.0e-5);
        assert!((drag_angle(egui::vec2(-40.0, 100.0), tangent) + 0.5).abs() < 1.0e-5);
    }
}