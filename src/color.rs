use std::ops::{Add, Mul}; //done so I can override * + color operators

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub opacity: f32
}

impl Color {
    pub fn new(r: f32, g: f32, b: f32) -> Self {
        Color { r, g, b, opacity: 1.0 }
    }

    pub fn new_with_opacity(r: f32, g: f32, b: f32, opacity: f32) -> Self {
        Color { r, g, b, opacity }
    }

    pub fn black() -> Self {
        Color { r: 0.0, g: 0.0, b: 0.0, opacity: 1.0}
    }

    pub fn white() -> Self {
        Color { r: 1.0, g: 1.0, b: 1.0, opacity: 1.0}
    }

    //helper to convert
    pub fn from_255_to_rgb8(r: i32, g: i32, b: i32) -> Self {
        Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
    }

    //getters
    pub fn get_r(&self) -> f32 { self.r }
    pub fn get_g(&self) -> f32 { self.g }
    pub fn get_b(&self) -> f32 { self.b }
    pub fn get_opacity(&self) -> f32 { self.opacity }
}

//overrides Color * Color
impl Mul<Color> for Color {
    type Output = Color; //defines output type of this operation
    fn mul(self, other: Color) -> Color {
        Color {
            r: (self.r * other.r),
            g: (self.g * other.g),
            b: (self.b * other.b),
            opacity: self.opacity
        }
    }
}

//overrides Color * f32
impl Mul<f32> for Color {
    type Output = Color;
    fn mul(self, scale: f32) -> Color {
        Color {
            r: (self.r * scale),
            g: (self.g * scale),
            b: (self.b * scale),
            opacity: self.opacity
        }
    }
}

//overrides Color + Color
impl Add<Color> for Color {
    type Output = Color;
    fn add(self, other: Color) -> Color {
        Color {
            r: (self.r + other.r), //can't go over parameter [0,1]
            g: (self.g + other.g),
            b: (self.b + other.b),
            opacity: self.opacity
        }
    }
}