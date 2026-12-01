/*
Implements Shape trait. A plane can be defined as 2 axis, with its normal being the 3rd.
Using Transform from Shape, its point can be transform.translation, and its normal vector be transform.rotation.
*/

use glam::{Vec3, Quat};

use crate::{color::Color, material::Material, ray::Ray, shape::{Shape, Transform, Hit}};

#[derive(Clone, Copy, Debug)]
pub struct Plane {
    transform: Transform,
    mat: Material,
}

impl Shape for Plane {

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn get_mat(&self) -> Material {
        self.mat
    }

    fn set_mat(&mut self, material: Material) {
        self.mat = material;
    }

    fn get_transform(&self) -> &Transform {
        &self.transform
    }

    fn get_transform_mut(&mut self) -> &mut Transform {
        &mut self.transform
    }

    fn intersect_local(&self, ray: Ray) -> Option<Hit> {
        //since we only pass local rays now, the plane is on x-z axis and normal = +Y
        let denom = ray.get_direction().y;

        if denom.abs() < 1e-6 {
            return None;
        }

        let t = -ray.get_origin().y / denom;

        if t > 0.0 {
            Some(Hit {
                t,
                point: ray.evaluate(t),
                normal: Vec3::Y,       //since normal is the same anywhere on a plane, this is fine
                mat: self.mat
            })
        } else {
            None
        }
    }

    fn is_infinite(&self) -> bool {
        true
    }
}

impl Plane {

    pub fn new(point: Vec3, normal: Vec3, mat: Material) -> Self {
        //convert normal to rotation by getting angle between the normal dir and +Y
        let rotation = Quat::from_rotation_arc(Vec3::Y, normal.normalize());
        Plane {
            transform: Transform::with_all_transform(
                point,
                Vec3::ONE,
                rotation),
            mat
        }
    }

    pub fn new_only_color(point: Vec3, normal: Vec3, color: Color) -> Self {
        Plane::new(point, normal, Material::new(color, 1.0, 1.0, 1.0))
    }

    pub fn new_default() -> Self {
        Plane::new_only_color(Vec3::ZERO, Vec3::Y, Color::white())
    }

    //getters
    pub fn get_point(&self) -> Vec3 { self.transform.get_translation() }
    pub fn get_normal(&self) -> Vec3 { self.transform.get_rotation() * Vec3::Y }
    pub fn get_color(&self) -> Color { self.mat.get_color() }
}
