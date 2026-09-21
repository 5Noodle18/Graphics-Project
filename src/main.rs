//imports
use glam::{Vec3};

use crate::{sphere::Sphere, color::Color, film::Film, camera::Camera, render::Render};
//modules
mod ray;
mod camera;
mod film;
mod sphere;
mod color;
mod render;

fn main() {
    /*Create:
        A camera for the scene
        A corresponding film
        A set of 3 spheres for the scene
    I'll put these around true origin, and orbit the camera around true origin for the 3 different shots.
    */
    const WIDTH: u32 = 1024;
    const HEIGHT: u32 = 768;

    let sphere1 = Sphere::new(Vec3::new(1.0, 1.0, 1.0), 1.0, Color::from_255_to_rgb8(255.0, 192.0, 103.0, 255.0)); //orange
    let sphere2 = Sphere::new(Vec3::new(0.0, 0.0, 0.0), 1.0, Color::from_255_to_rgb8(130.0, 200.0, 229.0, 255.0)); //blue in true origin
    let sphere3 = Sphere::new(Vec3::new(0.0, 2.0, -1.0), 1.0, Color::from_255_to_rgb8(255.0, 0.0, 255.0, 255.0)); //magenta
    let sphere4 = Sphere::new(Vec3::new(-5.0, -0.5, 0.0), 2.5, Color::from_255_to_rgb8(100.0, 255.0, 0.0, 255.0)); //green
    //sorry couldn't resist a 4th
    let spheres: Vec<Sphere> = vec![sphere1, sphere2, sphere3, sphere4];

    let film1 = Film::new(WIDTH, HEIGHT);
    let film2 = Film::new(WIDTH, HEIGHT);
    let film3 = Film::new(WIDTH, HEIGHT);

    let cam1 = Camera::new(Vec3::new(0.0, 0.0, -5.0),Vec3::ZERO, film1.aspect(), 60.0, 1.0);
    let cam2 = Camera::new(Vec3::new(0.0, 0.0, 5.0),Vec3::ZERO, film2.aspect(), 50.0, 1.0); 
    let cam3 = Camera::new(Vec3::new(10.0, 0.0, 5.0),Vec3::ZERO, film3.aspect(), 40.0, 2.1);

    //capture images using the same spheres
    let mut render1 = Render::new(cam1, film1, spheres.clone());
    render1.capture_image("test/shot1.png");
    let mut render2 = Render::new(cam2, film2, spheres.clone());
    render2.capture_image("test/shot2.png");
    let mut render3 = Render::new(cam3, film3, spheres.clone());
    render3.capture_image("test/shot3.png");

    //Note that since blue sphere is at true origin, all renders should have the sphere in the center.
    //Also, since all cameras sit at the same y-level, we should see that blue < orange < magenta in height
}