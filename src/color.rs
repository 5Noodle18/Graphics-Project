#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub opacity: f32
}

impl Color {
    pub fn new(r: f32, g: f32, b: f32, opacity: f32) -> Self {
        Color { r, g, b, opacity }
    }

    pub fn black() -> Self {
        Color { r: 0.0, g: 0.0, b: 0.0, opacity: 1.0}
    }

    pub fn white() -> Self {
        Color { r: 1.0, g: 1.0, b: 1.0, opacity: 1.0}
    }

    //helper to convert
    pub fn from_255_to_rgb8(r: f32, g: f32, b: f32, o: f32) -> Self {
        Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, o as f32 / 255.0)
    }
}