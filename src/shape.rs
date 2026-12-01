/*
Defines a trait Shape that other objects can implement a common function for 
Defines a struct Hit as a common return for this common function
Defines a struct Transform as a common factor for world space, size and orientation

Addended IDEA: 
Every Shape describes its geometry in LOCAL space. Transform places it in WORLD space.
Thus, if we want to implement transformations, we must consider intersection results with different spaces.
Renderer will call get_ray_intersection_result(), but sources to interesect_local()

    world ray --(inverse matrix) --> local ray --> intersect_local() --> local hit --(normal matrix) --> world hit
 */

use std::any::Any;

use glam::{Vec3, Vec2, Quat, Mat3, Mat4};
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
    pub rotation: Quat,     //what orientation

    //cached matrices - ideally refreshed after a setter
    matrix: Mat4,           //local -> world
    inverse: Mat4,          //world -> local
    normal_matrix: Mat3,    //local normal -> world normal (inverse-transpose)
}

impl Transform {
    pub fn new(translation: Vec3) -> Self {
        //point to new constructor so old calls don't break
        Self::with_all_transform(
            translation,
            Vec3::ONE,
            Quat::IDENTITY
        )
    }

    //new constructor for all transform fields
    pub fn with_all_transform(translation: Vec3, scale: Vec3, rotation: Quat) -> Self {
        let mut transform = Transform {
            translation,
            scale: scale.max(Vec3::splat(f32::MIN_POSITIVE)),
            rotation: rotation.normalize(),
            matrix: Mat4::IDENTITY,
            inverse: Mat4::IDENTITY,
            normal_matrix: Mat3::IDENTITY
        };

        transform.rebuild();
        transform
    }

    //update function
    fn rebuild(&mut self) {
        //use glam library
        self.matrix = Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation);
        self.inverse = self.matrix.inverse();
        self.normal_matrix = Mat3::from_mat4(self.inverse).transpose();
    }

    //transform getters
    pub fn get_translation(&self) -> Vec3 { self.translation }
    pub fn get_rotation(&self) -> Quat { self.rotation }
    pub fn get_scale(&self) -> Vec3 { self.scale }
    pub fn get_matrix(&self) -> &Mat4 { &self.matrix }
    pub fn get_inverse(&self) -> &Mat4 { &self.inverse }
    pub fn get_normal_matrix(&self) -> Mat3 { self.normal_matrix }

    //transform setters
    pub fn set_translation(&mut self, translation: Vec3) {
        self.translation = translation;
        self.rebuild();
    }

    pub fn set_rotation(&mut self, rotation: Quat) {
        self.rotation = rotation.normalize();
        self.rebuild();
    }

    pub fn set_scale(&mut self, scale: Vec3) {
        self.scale = scale.max(Vec3::splat(f32::MIN_POSITIVE));
        self.rebuild();
    }
}

//We need to clone Box<dyn Shape> to snapshot a scene for the background renderer thread
//Every shape that is Clone gets this for free
pub trait ShapeClone {
    fn clone_box(&self) -> Box<dyn Shape>;
}

impl<T> ShapeClone for T
where //'where' keyword is a constraint for implementation
    T: 'static + Shape + Clone, //this is how we will use in the trait (see pub trait Shape)
    {
        fn clone_box(&self) -> Box<dyn Shape> {
            Box::new(self.clone())
        }
    }

impl Clone for Box<dyn Shape> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

//Send + Sync were added so that scenes can be handed to a render thread and cross-communicate between views
pub trait Shape: ShapeClone + Send + Sync {
    fn as_any(&self) -> &dyn Any;

    //getters for the types Shape holds
    fn get_transform(&self) -> &Transform;
    fn get_transform_mut(&mut self) -> &mut Transform;
    fn get_mat(&self) -> Material;
    fn set_mat(&mut self, material: Material);

    //Needed to test intersections against the shape's LOCAL geometry
    //Polymorphic behavior is pushed HERE, called by get_ray_intersection_result
    fn intersect_local(&self, ray: Ray) -> Option<Hit>;

    //wrap result in an Option because it could return None, or return Some
    fn get_ray_intersection_result(&self, ray: Ray) -> Option<Hit> {
        let transform = self.get_transform();

        //move from world ray to local ray using our shape's inverse
        let local_ray = ray.transform(transform.get_inverse());
        let local_hit = self.intersect_local(local_ray)?; //the polymorph behavior

        Some(Hit {
            t: local_hit.t,
            point: ray.evaluate(local_hit.t),
            normal: (transform.get_normal_matrix() * local_hit.normal).normalize_or_zero(),
            mat: local_hit.mat,
        })
    }
    
    //for planes, which will override this to be true. Useful for framing and BVHs.
    fn is_infinite(&self) -> bool { false }

    fn get_uv(&self, _hit: &Hit) -> Vec2 {
        Vec2::ZERO //return 0,0 when undefined
    }

    //transform helpers
    fn set_transform(&mut self, transform: Transform) {
        *self.get_transform_mut() = transform;
    }

    fn translate(&mut self, delta: Vec3) {
        let transform = self.get_transform_mut();
        let current = transform.get_translation();
        transform.set_translation(current + delta);
    }

    fn rotate(&mut self, rotation: Quat) {
        //rotation is applied on top of the current orientation, around the world axes
        let transform = self.get_transform_mut();
        let current = transform.get_rotation();
        transform.set_rotation(rotation * current);
    }

    fn scale(&mut self, factor: Vec3) {
        //component-wise multiply of the current scale
        let transform = self.get_transform_mut();
        let current = transform.get_scale();
        transform.set_scale(current * factor);
    }
}
