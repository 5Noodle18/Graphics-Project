//Light markers: sun icons drawn as an egui overlay on top of the Scene View image.
//They are NOT scene geometry, so they never block shadow rays, never show up in the Hierarchy or picking
//rays, never get saved, and need no re-render.
//
//  - Size follows perspective: a fixed world radius projected to pixels, then clamped so far lights stay visible
//    and near lights don't swallow the screen.
//  - Occlusion: one ray from the camera to each light. If a surface is in front of it, the marker is dimmed (not hidden).
//  - Hit-testing: the Scene View checks markers BEFORE casting a pick ray, so markers win ties with objects.
//The ambient light has no position, so it has no marker.

use eframe::egui::{self, Color32, Pos2, Stroke};
use glam::Vec3;

use crate::ray::Ray;
use super::{selection::Selection, state::EditorState};

const WORLD_RADIUS: f32 = 0.2;          //marker core radius in world units, before clamping
const MIN_RADIUS_PX: f32 = 7.0;
const MAX_RADIUS_PX: f32 = 22.0;
const MIN_CLICK_RADIUS_PX: f32 = 10.0;  //easier to hit than it looks when far away
const RAY_COUNT: usize = 8;
const OCCLUDED_ALPHA: f32 = 0.1;
const OCCLUSION_TOLERANCE: f32 = 0.05;  //a surface this close to the light (e.g. a light resting on the floor) doesn't count as blocking
const SELECTED_COLOR: Color32 = Color32::from_rgb(100, 225, 255); //same cyan as the selected wireframe

pub struct LightMarker {
    pub index: usize,       //index into scene.scene_lights
    pub position: Vec3,     //world space
    pub center: Pos2,       //screen space
    pub radius: f32,        //screen pixels
}

//Where each light's marker is on screen. `rect` is the Scene View image rect.
pub fn layout(state: &EditorState, rect: egui::Rect) -> Vec<LightMarker> {
    let camera = state.editor_camera.camera();
    let eye = camera.get_position();
    let [_, _, w] = camera.get_basis();
    let forward = -w;
    //pixels per world unit at depth 1, from the vertical fov
    let focal_px = (rect.height() * 0.5) / (camera.get_fov().to_radians() * 0.5).tan();

    //iterate through the lights in a scene in order to overlay a lightmarker
    state
        .scene
        .scene_lights
        .iter()
        .enumerate()
        .filter_map(|(index, light)| {
            let position = light.get_position();
            let depth = (position - eye).dot(forward);
            if depth <= 0.0 {
                return None; //behind the camera
            }
            let (uv, _) = camera.project_point(position)?;
            Some(LightMarker {
                index,
                position,
                center: egui::pos2(
                    rect.left() + uv.x * rect.width(),
                    rect.bottom() - uv.y * rect.height(),
                ),
                radius: marker_radius(depth, focal_px),
            })
        })
        .collect()
}

//Index of the marker under `pos`, nearest center wins when several overlap.
pub fn hit_test(markers: &[LightMarker], pos: Pos2) -> Option<usize> {
    markers
        .iter()
        .filter_map(|marker| {
            let distance = marker.center.distance(pos);
            (distance <= marker.radius.max(MIN_CLICK_RADIUS_PX)).then_some((marker.index, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

pub fn paint(painter: &egui::Painter, state: &EditorState, markers: &[LightMarker]) {
    let eye = state.editor_camera.camera().get_position();
    let selection = state.selection();

    for marker in markers {
        let light = state.scene.scene_lights[marker.index];
        let color = light.get_base_color();
        let rgb = [to_u8(color.r), to_u8(color.g), to_u8(color.b)];

        //In wireframe mode nothing is drawn solid, so nothing visually occludes the light.
        let occluded = !state.wireframe_mode && is_occluded(state, eye, marker.position);
        let alpha = if occluded { OCCLUDED_ALPHA } else { 1.0 };

        draw_sun(painter, marker, rgb, alpha, selection == Selection::Light(marker.index));
    }
}

fn draw_sun(painter: &egui::Painter, marker: &LightMarker, rgb: [u8; 3], alpha: f32, selected: bool) {
    let tint = |a: f32| Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], (a * 255.0) as u8);
    let dark = |a: f32| Color32::from_rgba_unmultiplied(20, 20, 20, (a * 255.0) as u8);
    let (center, radius) = (marker.center, marker.radius);

    //rays: a dark underlay first so they read on both light and dark backgrounds
    for k in 0..RAY_COUNT {
        let angle = std::f32::consts::TAU * k as f32 / RAY_COUNT as f32;
        let direction = egui::vec2(angle.cos(), angle.sin());
        let (start, end) = (center + direction * radius * 1.4, center + direction * radius * 2.0);
        painter.line_segment([start, end], Stroke::new(3.0, dark(alpha * 0.8)));
        painter.line_segment([start, end], Stroke::new(1.5, tint(alpha)));
    }

    //core
    painter.circle_filled(center, radius, tint(alpha));
    painter.circle_stroke(center, radius, Stroke::new(1.5, dark(alpha * 0.9)));

    if selected {
        let ring = Color32::from_rgba_unmultiplied(
            SELECTED_COLOR.r(),
            SELECTED_COLOR.g(),
            SELECTED_COLOR.b(),
            (alpha.max(0.6) * 255.0) as u8,
        );
        painter.circle_stroke(center, radius * 2.5, Stroke::new(1.5, ring));
    }
}

//One ray from the camera to the light: is any surface nearer than the light?
fn is_occluded(state: &EditorState, eye: Vec3, light_position: Vec3) -> bool {
    let to_light = light_position - eye;
    let distance = to_light.length();
    if distance <= f32::EPSILON {
        return false;
    }
    let ray = Ray::new(eye, to_light / distance);
    state.scene.scene_objects.iter().any(|object| {
        object
            .get_ray_intersection_result(ray)
            .is_some_and(|hit| hit.t < distance - OCCLUSION_TOLERANCE)
    })
}

fn marker_radius(depth: f32, focal_px: f32) -> f32 {
    (WORLD_RADIUS * focal_px / depth).clamp(MIN_RADIUS_PX, MAX_RADIUS_PX)
}

fn to_u8(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marker(index: usize, x: f32, radius: f32) -> LightMarker {
        LightMarker { index, position: Vec3::ZERO, center: egui::pos2(x, 100.0), radius }
    }

    #[test]
    fn marker_shrinks_with_distance_but_stays_clamped() {
        let near = marker_radius(0.5, 400.0);
        let mid = marker_radius(10.0, 400.0);
        let far = marker_radius(1000.0, 400.0);
        assert_eq!(near, MAX_RADIUS_PX);
        assert_eq!(far, MIN_RADIUS_PX);
        assert!(near > mid && mid > far);
    }

    #[test]
    fn hit_test_picks_the_nearest_overlapping_marker() {
        let markers = vec![marker(0, 100.0, 12.0), marker(1, 110.0, 12.0)];
        assert_eq!(hit_test(&markers, egui::pos2(108.0, 100.0)), Some(1));
        assert_eq!(hit_test(&markers, egui::pos2(101.0, 100.0)), Some(0));
    }

    #[test]
    fn hit_test_misses_empty_space_and_small_far_markers_are_still_clickable() {
        let markers = vec![marker(0, 100.0, 7.0)];
        assert_eq!(hit_test(&markers, egui::pos2(300.0, 100.0)), None);
        //radius is 7 but the click radius floor is 10
        assert_eq!(hit_test(&markers, egui::pos2(109.0, 100.0)), Some(0));
    }
}