//imports
use glam::{Vec3,Vec4,Mat4};
//modules
mod Ray;

fn main() {
    println!("Hello, world!");
    let my_ray: Ray::Ray = Ray::Ray::new(Vec3::new(0.0,0.0,0.0), Vec3::new(1.0,0.0,0.0));
    println!("My ray: {}", my_ray);
}
