/*
Implements a Material structure that each Shape should have.
This replaces the basic Color each Shape had before,
by representing (1) diffuse (2) specular highlight (3) Blinn-Phong coefficient with Colors instead

Provides a method to shade a given Color using the Material's properties
*/

use crate::{color::Color, texture::TextureId};

#[derive(Clone, Copy, Debug)]
pub struct Material {                                  //VALUE RANGE:
    base_color: Color,       //base color                - Color(0,1) OR Color(0,255)
    diffuse: f32,            //matte intensity           - [0, 1]
    specular: f32,           //glossiness                - [0, 1]
    blinn_phong: f32,        //the intensity of specular - [0, INFINITY] higher the sharper the effect
    texture: Option<TextureId>,
    emissive: bool,
}

impl Material {

    pub fn new(base: Color, diffuse: f32, specular: f32, shininess: f32) -> Self {
        Material {
            base_color: base,
            diffuse: diffuse.clamp(0.0, 1.0),
            specular: specular.clamp(0.0, 1.0),
            blinn_phong: shininess,
            texture: None,
            emissive: false,
        }
    }

    pub fn new_default() -> Self {
        Material {
            base_color: Color:: black(),
            diffuse: 1.0,
            specular: 1.0,
            blinn_phong: 0.0,
            texture: None,
            emissive: false,
        }
    }

    pub fn with_texture(base: Color, diffuse: f32, specular: f32, shininess: f32, texture_id: TextureId) -> Self {
        Material {
            base_color: base,
            diffuse: diffuse.clamp(0.0, 1.0),
            specular: specular.clamp(0.0, 1.0),
            blinn_phong: shininess,
            texture: Some(texture_id),
            emissive: false,
        }
    }

    pub fn get_color(&self) -> Color { self.base_color }
    pub fn get_diffuse(&self) -> f32 { self.diffuse }
    pub fn get_specular(&self) -> f32 { self.specular }
    pub fn get_phong(&self) -> f32 { self.blinn_phong }
    pub fn get_texture(&self) -> Option<TextureId> { self. texture }
    pub fn is_emissive(&self) -> bool { self.emissive }

    pub fn set_color(&mut self, color: Color) {
        self.base_color = color;
    }
    pub fn set_diffuse(&mut self, diffuse: f32) {
        self.diffuse = diffuse.clamp(0.0, 1.0);
    }
    pub fn set_specular(&mut self, specular: f32) {
        self.specular = specular.clamp(0.0, 1.0);
    }
    pub fn set_phong(&mut self, phong: f32) {
        self.blinn_phong = phong;
    }
    pub fn set_texture(&mut self, id: Option<TextureId>) {
        self.texture = id;
    }
    pub fn emissive(mut self) -> Self { 
        self.emissive = true; //set flag to true
        self    //return self to self lol
    }
}
