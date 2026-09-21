use glam::{Vec3,Vec4,Mat4};
use std::fmt;

#[derive(Clone, Copy)]
//Vec3 from glam represents a 3-dimensional vector with f32 components, so use these instead of generic Vec<f32>
pub struct Ray {
    origin: Vec3,
    direction: Vec3
}

impl Ray {
    //default constructor takes two int arrays to store an origin point and direction Vec3tor
    pub fn new(origin: Vec3, direction: Vec3) -> Self { 
        Ray { 
            origin, 
            direction 
        }
    }

    pub fn new_default() -> Self {
        Ray {
            origin : Vec3::new(0.0,0.0,0.0),
            direction : Vec3::new(0.0,0.0,0.0)       
        }
    }

    //getters
    pub fn get_origin(&self) -> Vec3 {
        self.origin
    }

    pub fn get_direction(&self) -> Vec3 {
        self.direction
    }

    //take a floating point value and find point in space (since origin + direction is an equation)
    pub fn evaluate(&self, t: f32) -> Vec3 {
        // point = origin + direction * t
        // ex: o = (1,1), d = (2,1), t = 1 --> (3,2), t = 2 --> (5,3)
        // GOAL: operate per coordinate axis

        //initialize the result Vec3 to store the evaluated point
        let mut result: Vec3 = Vec3::new(0.0,0.0,0.0);
        //compute for each coordinate axis
        result.x = self.origin.x + self.direction.x * t;
        result.y = self.origin.y + self.direction.y * t;
        result.z = self.origin.z + self.direction.z * t;

        result  // return the Vec3. x is the first coordinate, y is the second, etc.
    }

    // transform the Ray using a 4x4 matrix
    pub fn transform(&self, matrix: &Mat4) -> Ray {
        //declare new Vec3 variables to store the transformed origin and direction
        let mut new_origin: Vec3 = Vec3::new(0.0,0.0,0.0);
        let mut new_direction: Vec3 = Vec3::new(0.0,0.0,0.0);

        //transform the origin and direction using the matrix
        //Note: we extend the Ray's Vec3s to Vec4s to apply the 4x4 matrix transformation correctly
        //      * is overloaded because Mat4 multiplication with Vec4 is defined in glam
        let transformed_origin: Vec4 = *matrix * self.origin.extend(1.0);  // w = 1 for points
        let transformed_direction: Vec4 = *matrix * self.direction.extend(0.0);  // w = 0 for directions

        //extract the x, y, z components from the transformed Vec4 and store them in the new Vec3 variables
        //NOTE: this leaves out the w (transform) component
        new_origin.x = transformed_origin.x;
        new_origin.y = transformed_origin.y;
        new_origin.z = transformed_origin.z;

        new_direction.x = transformed_direction.x;
        new_direction.y = transformed_direction.y;
        new_direction.z = transformed_direction.z;

        Ray { //return a new Ray with the new values
            origin: new_origin,
            direction: new_direction,
        }
    }
}   


//NOTE: each implementation must be its own block
impl fmt::Display for Ray {  // call this using to_string()
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f, //this is our formatter, a variable to dump the formatted string into
            "Ray {{ origin: ({}), direction: ({}) }}",  //literal string with placeholders
            self.origin, self.direction                 //variables for placeholders
        )
    }
}

// Unit Testing
#[cfg(test)] // this attribute tells Rust to only compile and run this block only when testing
mod tests {
    use super::*;   // brings all items from the parent module into scope for testing
    /* Basic Methodology:
    1. Create a new Ray instance with specific origin and direction.
    2. (Optional) Perform any operation on the Ray
    3. Perform an assertion
    */

    #[test] // this attribute marks the following function as a test case
    fn new_set_origin() {
        let r = Ray::new(Vec3::new(1.0,2.0,3.0), Vec3::new(0.0, 1.0, 0.0));
        assert_eq!(r.get_origin(), Vec3::new(1.0, 2.0, 3.0)); //compare r's origin with (1,2,3)
        //should be TRUE
    }

    #[test] 
    fn new_set_direction() {
        let r = Ray::new(Vec3::new(1.0, 2.0, 3.0), Vec3::new(0.0, 1.0, 0.0));
        assert_eq!(r.get_direction(), Vec3::new(0.0, 1.0, 0.0)); //compare r's direction with (0,1,0)
        //should be TRUE
    }

    #[test] 
    fn new_default_set() {
        let r = Ray::new_default();
        assert_eq!(r.get_origin(), Vec3::new(0.0, 0.0, 0.0)); //compare r's origin with (0,0,0)
        assert_eq!(r.get_direction(), Vec3::new(0.0, 0.0, 0.0)); //compare r's direction with (0,0,0)
        //should be TRUE
    }

    #[test]
    fn evaluate_no_direction() {
        let r = Ray::new(Vec3::new(2.0,-1.0,4.0), Vec3::new(0.0,0.0,0.0));
        let test = r.evaluate(-1.0);
        assert_eq!(r.get_origin(), test); //since no direction magnitude, any evaluation should default to origin
        let test = r.evaluate(1.0);
        assert_eq!(r.get_origin(), test); //since no direction magnitude, any evaluation should default to origin
        let test = r.evaluate(0.0);
        assert_eq!(r.get_origin(), test); //since no direction magnitude, any evaluation should default to origin
    }

    #[test]
    fn evaluate_all_coords() {
        let r = Ray::new(Vec3::new(0.0,0.0,0.0), Vec3::new(1.0,2.0,3.0));
        let test = r.evaluate(2.5);
        assert_eq!(Vec3::new(2.5,5.0,7.5), test);
    }

    #[test]
    fn transform_with_identity_matrix() {
        let r = Ray::new(Vec3::new(1.0, 2.0, 3.0), Vec3::new(0.0, 1.0, 0.0));
        let identity = Mat4::IDENTITY;
        let transformed = r.transform(&identity);
        assert_eq!(transformed.get_origin(), r.get_origin());
        assert_eq!(transformed.get_direction(), r.get_direction()); //ideally, nothing changes
    }

    #[test]
    fn transform_origin() {
        let r = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0));
        let translation = Mat4::from_translation(Vec3::new(5.0, 2.0, 1.0));
        let transformed = r.transform(&translation);
        assert_eq!(transformed.get_origin(), Vec3::new(5.0, 2.0, 1.0));
        assert_eq!(transformed.get_direction(), Vec3::new(1.0, 0.0, 0.0)); //direction unchanged
    }

    #[test]
    fn transform_direction() {
        let r = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0));
        let translation = Mat4::from_rotation_x(100.0);
        let transformed = r.transform(&translation);
        assert_eq!(transformed.get_origin(), Vec3::new(0.0, 0.0, 0.0)); //origin unchanged
        assert_eq!(transformed.get_direction(), Vec3::new(1.0, 0.0, 0.0));
    }

    #[test]
    fn display_formats_as_expected() {
        let r = Ray::new(Vec3::new(1.0, 2.0, 3.0), Vec3::new(0.0, 1.0, 0.0));
        let output = r.to_string();
        assert_eq!(output, "Ray { origin: ([1, 2, 3]), direction: ([0, 1, 0]) }");
    }
}