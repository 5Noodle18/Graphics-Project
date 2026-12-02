//texture.rs, defined to physically load and sample from a texture
// The KEY IDEA is to load it into memory ONCE and provide a layer of abstraction (ID)
// so other things can POINT to it

use std::{path::{Path, PathBuf}, sync::Arc};
use image::RgbImage;
use crate::color::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureId(usize);    //basically an enum to represent an integer only for texture Id'ing

//basically, a texture is the image itself
#[derive(Clone)]
pub struct Texture { 
    img: Arc<RgbImage>,
    source_path: Option<PathBuf>,
}

impl Texture {
    //this gets called only ONCE
    pub fn load(path: &Path) -> Result<Self, image::ImageError> {
        Ok(Texture { 
            img: Arc::new(image::open(path)?.to_rgb8()),
            source_path: Some(path.to_path_buf()),
        })
    }

    pub fn get_source_path(&self) -> Option<&Path> {
        self.source_path.as_deref()
    }

    /// u wraps around (longitude), v is clamped (pole to pole). v = 0 is the top row.
    pub fn sample(&self, u: f32, v: f32) -> Color {
        //get width and height
        let (w, h) = self.img.dimensions(); //from RgbImage api
        //transform u and v into x and y
        let x = ((u.rem_euclid(1.0) * w as f32) as u32).min(w - 1); //rem_euclid is useful for clamping 
        let y = ((v.clamp(0.0, 1.0) * h as f32) as u32).min(h - 1);
        //retrieve the pixel
        let p = self.img.get_pixel(x, y);

        Color { 
            r: p[0] as f32 / 255.0, 
            g: p[1] as f32 / 255.0, 
            b: p[2] as f32 / 255.0, 
            opacity: 1.0 
        }
    }
}

//struct to manage multiple textures. This gets used in Scene.rs
#[derive(Clone, Default)]
pub struct TextureStore { 
    textures: Vec<Texture> 
}

impl TextureStore {
    //the idea is to call add() and retrieve its id at the same time
    //ex: let myTextureID = add.(myTexture)
    pub fn add(&mut self, t: Texture) -> TextureId {
        self.textures.push(t);
        TextureId(self.textures.len() - 1) //id is the most recent length
    }

    pub fn get(&self, id: TextureId) -> &Texture { &self.textures[id.0] }

    pub fn iter(&self) -> impl Iterator<Item = (TextureId, &Texture)> {
        self.textures
            .iter()
            .enumerate()
            .map(|(index, texture)| (TextureId(index), texture))
    }
}

impl TextureId {
    pub fn index(self) -> usize {
        self.0
    }
}
