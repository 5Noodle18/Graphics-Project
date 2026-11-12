/*
Defines a trait Shape that other objects can implement a common function for 
Defines a struct Hit as a common return for this common function
Defines a struct Transform as a common factor for world space, size and orientation
 */

use glam::{Vec3, Vec2, Quat};
use crate::{ray::Ray, material::Material};

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub t: f32,         //the time at which ray intersects
    pub point: Vec3,    //the point at this time
    pub normal: Vec3,   //the normal vector at this time
    pub mat: Material   //the material at this time
    //note: we can't store a half since that requires the Camera
}

#[derive(Clone, Copy, Debug)]
pub struct Transform {
    pub translation: Vec3,  //where in space
    pub scale: Vec3,        //how large
    pub rotation: Quat      //what orientation
}

impl Transform {
    pub fn new(translation: Vec3) -> Self {
        Transform {
            translation,
            scale: Vec3::ONE,
            rotation: Quat::IDENTITY
        }
    }
}

pub trait Shape {
    //getters for the types Shape holds
    fn get_transform(&self) -> Transform;
    fn get_mat(&self) -> Material;
    fn set_mat(&mut self, material: Material);

    //wrap result in an Option because it could return None, or return Some
    fn get_ray_intersection_result(&self, ray: Ray) -> Option<Hit>;

    fn get_uv(&self, _hit: &Hit) -> Vec2 {
        Vec2::ZERO //return 0,0 when undefined
    }
}