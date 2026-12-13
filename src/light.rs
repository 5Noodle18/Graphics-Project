// A point light emits from one position in every direction.

use glam::Vec3;
use crate::color::Color;

#[derive(Clone, Copy)]
pub struct Light {
    position: Vec3,
    intensity: f32,
    color: Color
}

impl Light {

    pub fn new(position: Vec3, intensity: f32, color: Color) -> Self {
        Light {
            position,
            intensity,
            color
        }
    }
    
    pub fn new_global(intensity: f32, color: Color) -> Self {
        Light {
            position: Vec3::ZERO,
            intensity,
            color
        }
    }

    //getters
    pub fn get_position(&self) -> Vec3 { self.position }
    pub fn get_intensity(&self) -> f32 { self.intensity }
    pub fn get_base_color(&self) -> Color { self.color }
    pub fn get_color(&self) -> Color { self.color * self.intensity }

    pub fn get_direction_from(&self, point: Vec3) -> Option<(Vec3, f32)> {
        let to_light = self.position - point;
        let distance = to_light.length();
        if distance <= f32::EPSILON {
            None    // avoid internal errors when the point is at the light's position
        } else {
            Some((to_light / distance, distance))
        }
    }

    pub fn set_intensity(&mut self, intensity: f32) {
        self.intensity = intensity.max(0.0);
    }

    pub fn set_color(&mut self, color: Color) {
        self.color = color;
    }

    pub fn set_position(&mut self, position: Vec3) {
        self.position = position;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_from_points_toward_light_position() {
        let light = Light::new(Vec3::new(5.0, 5.0, 1.0), 0.6, Color::white());
        let (direction, distance) = light.get_direction_from(Vec3::new(1.0, 1.0, 1.0)).unwrap();

        let expected_direction = Vec3::new(1.0 / 2.0_f32.sqrt(), 1.0 / 2.0_f32.sqrt(), 0.0);
        assert!(direction.abs_diff_eq(expected_direction, 1e-6));
        assert!((distance - 4.0 * 2.0_f32.sqrt()).abs() < 1e-6);
    }

    #[test]
    fn direction_is_none_at_the_light_position() {
        let position = Vec3::new(5.0, 5.0, 1.0);
        let light = Light::new(position, 0.6, Color::white());

        assert!(light.get_direction_from(position).is_none());
    }
}