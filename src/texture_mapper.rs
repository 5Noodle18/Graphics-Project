/*
This file is meant to encapsulate the logic around mapping an image texture onto a Shape
NOTE: Each Shape requires its own type of mapping, so:
    - Plane gets its own (tile mapping)
    - Sphere gets its own (spherical coordinates)
    - PolyMesh gets its own (defined by artist from .obj file, "vt" header)
 */

use std::{f32::consts::PI};
use glam::{Vec2, Vec3};
use crate::{shape::Hit, sphere::Sphere};

pub struct TextureMapper {
    
}

impl TextureMapper {
    //Key goal = create one function per shape. These are static maps.
    //Later, we can perform procedural maps as well.

    pub fn sphere_uv(sphere: Sphere, hit: Hit) -> Vec2 {
        //From hit.point, we transform x,y,z into spherical coordinates r', theta, phi
            //Note: theta is x-z axis (horizontal angle), phi is vertical angle (y). We are assuming r' is always radius.
        //We use these spherical coordinates to get a u,v of a sphere
        //Use this u,v to extract a pixel from the image at path, and return that pixel as a color
        //Note: ideally this is called to replace the material's diffuse color, so we can use the texture as a diffuse map

        let point = hit.point - sphere.get_position(); //get the point relative to the sphere's center
        let radius = sphere.get_radius();
        let local_direction = (point / radius).normalize(); //normalize to get a direction vector

        //theta = arctan(z/x) 
        let theta = -local_direction.z.atan2(local_direction.x); //should be in range[-PI, PI]
        //phi = arccos(y/r) <-- note: y is already divided by r
        let phi = local_direction.y.clamp(-1.0,1.0).acos(); //should be in range [0 (north), PI (south)]

        let u = (theta + PI) / (2.0 * PI);
        let v = phi / PI;
        Vec2::new(u, v)
    }
}