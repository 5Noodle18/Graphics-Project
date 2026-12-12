//GizmoTranslate: three arrows (X red, Y green, Z blue) on the selected object or point light.
//Dragging an arrow moves the target along that axis, using the same setters and undo keys as the Properties panel.
//
//How a drag works:
//  1. On press, remember the target's position P0, the axis direction A, and where along the axis the mouse was pointing:
//     start_param = closest point between the camera ray through the mouse and the line P0 + t*A.
//  2. Every frame, repeat that with the current mouse position to get param.
//  3. New position = P0 + A * (param - start_param).
//Subtracting start_param is the "grab offset": the arrow doesn't jump to the cursor when you grab it away from its tip.
//Using a ray/line solve (not mouse pixel deltas) keeps the object under the cursor at any distance and angle.

use eframe::egui::{self, Color32, PointerButton, Pos2, Stroke};
use glam::Vec3;

use super::{
    closest_axis_param, distance_to_segment, move_target, target_of, Axis, GizmoSpace, GizmoStatus,
    GizmoTarget, ScreenFrame,
};
use crate::ui::state::EditorState;

const ARROW_PIXELS: f32 = 90.0;         //on-screen arrow length, regardless of camera distance
const HEAD_LENGTH_PX: f32 = 16.0;
const HEAD_HALF_WIDTH_PX: f32 = 6.0;
const PICK_PX: f32 = 8.0;               //how close the pointer must be to a shaft to grab it
const MIN_SCREEN_LENGTH_PX: f32 = 20.0; //an arrow pointing nearly at the camera shrinks to nothing: hide it
const HIGHLIGHT: Color32 = Color32::from_rgb(255, 230, 90);

#[derive(Clone, Copy)]
struct Drag {
    axis: Axis,
    direction: Vec3,        //fixed for the whole drag
    start_position: Vec3,
    start_param: f32,
}

pub struct GizmoTranslate {
    pub space: GizmoSpace,
    hovered: Option<Axis>,
    drag: Option<Drag>,
}

impl GizmoTranslate {
    pub fn new() -> Self {
        Self {
            space: GizmoSpace::World,
            hovered: None,
            drag: None,
        }
    }

    //The three axis directions in WORLD space for the current space mode
    fn directions(&self, target: &GizmoTarget) -> [Vec3; 3] {
        Axis::ALL.map(|axis| match self.space {
            GizmoSpace::World => axis.unit(),
            GizmoSpace::Local => (target.rotation * axis.unit()).normalize_or_zero(),
        })
    }

    //Screen endpoints of one arrow, or None if it's off-screen or too foreshortened to use
    fn handle_segment(frame: &ScreenFrame, origin: Vec3, direction: Vec3) -> Option<(Pos2, Pos2)> {
        let length = frame.world_length(origin, ARROW_PIXELS);
        let start = frame.project(origin)?;
        let end = frame.project(origin + direction * length)?;
        (start.distance(end) >= MIN_SCREEN_LENGTH_PX).then_some((start, end))
    }

    fn hit_test(
        frame: &ScreenFrame,
        target: &GizmoTarget,
        directions: [Vec3; 3],
        pos: Pos2,
    ) -> Option<Axis> {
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
        let Some(target) = target_of(state) else {
            self.hovered = None;
            self.drag = None;
            return GizmoStatus::default();
        };
        let frame = ScreenFrame::new(state, rect);
        let directions = self.directions(&target);

        //1. a drag in progress
        if let Some(drag) = self.drag {
            if response.dragged_by(PointerButton::Primary) {
                if let Some(pos) = response.interact_pointer_pos() {
                    if let Some(param) =
                        closest_axis_param(&frame.ray_through(pos), drag.start_position, drag.direction)
                    {
                        let position = drag.start_position + drag.direction * (param - drag.start_param);
                        move_target(state, target.selection, position);
                    }
                }
                return GizmoStatus { hovering: true, dragging: true };
            }
            self.drag = None; //released
        }

        //2. hover highlight
        self.hovered = response
            .hover_pos()
            .and_then(|pos| Self::hit_test(&frame, &target, directions, pos));

        //3. start a drag. press_origin is where the button went down, before egui decided it was a drag.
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
                            start_position: target.origin,
                            start_param,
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
        let Some(target) = target_of(state) else {
            return;
        };
        let frame = ScreenFrame::new(state, rect);
        let directions = self.directions(&target);

        for (axis, direction) in Axis::ALL.into_iter().zip(directions) {
            let Some((start, end)) = Self::handle_segment(&frame, target.origin, direction) else {
                continue;
            };
            let active = self.hovered == Some(axis) || self.drag.is_some_and(|drag| drag.axis == axis);
            draw_arrow(painter, start, end, if active { HIGHLIGHT } else { axis.color() });
        }

        if let Some(origin) = frame.project(target.origin) {
            painter.circle_filled(origin, 4.0, Color32::WHITE);
            painter.circle_stroke(origin, 4.0, Stroke::new(1.0, Color32::from_gray(30)));
        }
    }
}

fn draw_arrow(painter: &egui::Painter, start: Pos2, end: Pos2, color: Color32) {
    let dark = Color32::from_rgba_unmultiplied(20, 20, 20, 200);
    let direction = (end - start).normalized();
    let perpendicular = egui::vec2(-direction.y, direction.x);
    let base = end - direction * HEAD_LENGTH_PX;

    //shaft: dark underlay first so it reads on any background
    painter.line_segment([start, base], Stroke::new(5.0, dark));
    painter.line_segment([start, base], Stroke::new(3.0, color));

    painter.add(egui::Shape::convex_polygon(
        vec![
            end,
            base + perpendicular * HEAD_HALF_WIDTH_PX,
            base - perpendicular * HEAD_HALF_WIDTH_PX,
        ],
        color,
        Stroke::new(1.0, dark),
    ));
}