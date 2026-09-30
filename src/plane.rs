use glam::Vec3;

use crate::{color::Color, material::Material, ray::Ray, shape::{Shape, Transform, Hit}};

#[derive(Clone, Copy, Debug)]
pub struct Plane {
    transform: Transform,
    normal: Vec3,
    mat: Material,
}

impl Shape for Plane {

    fn get_mat(&self) -> Material {
        self.mat
    }

    fn set_mat(&mut self, material: Material) {
        self.mat = material;
    }

    fn get_transform(&self) -> Transform {
        self.transform
    }

    fn get_ray_intersection_result(&self, ray: Ray) -> Option<Hit> {
        let denom = ray.get_direction().dot(self.normal);

        if denom.abs() < 1e-6 {
            return None;
        }

        let t = (self.get_transform().translation - ray.get_origin()).dot(self.normal) / denom;

        if t > 0.0 {
            Some(Hit {
                t,
                point: ray.evaluate(t),
                normal: self.normal,        //since normal is the same anywhere on a plane, this is fine
                mat: self.mat
            })
        } else {
            None
        }
    }
}

impl Plane {

    pub fn new(point: Vec3, normal: Vec3, mat: Material) -> Self {
        let normal = normal.normalize();
        Plane {
            transform: Transform::new(point),
            normal,
            mat
        }
    }

    pub fn new_only_color(point: Vec3, normal: Vec3, color: Color) -> Self {
        let normal = normal.normalize();
        Plane {
            transform: Transform::new(point),
            normal,
            mat: Material::new(color, 1.0, 1.0, 1.0)
        }
    }

    pub fn new_default() -> Self {
        Plane::new_only_color(Vec3::ZERO, Vec3::Y, Color::white())
    }

    //getters
    pub fn get_transform(&self) -> Transform { self.transform }
    pub fn get_point(&self) -> Vec3 { self.transform.translation }
    pub fn get_normal(&self) -> Vec3 { self.normal }
    pub fn get_mat(&self) -> Material { self.mat }
    pub fn get_color(&self) -> Color { self.mat.get_color() }
}
