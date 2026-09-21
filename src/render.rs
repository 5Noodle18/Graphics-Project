use crate::{color::Color, film::Film, sphere::Sphere, camera::Camera};

/* Goal: Create an image using:
    - 1024x768 film
    - 3 different colored spheres
    - camera
    Firing a single camera ray per pixel in the image

    In main.rs, I will do this 3 times in different orientations for each camera shot.
*/
pub struct Render {
    camera: Camera,
    film: Film,
    spheres: Vec<Sphere>
}

impl Render {
    pub fn new(cam: Camera, film: Film, spheres: Vec<Sphere>) -> Self {
        Render {
            camera: cam,
            film,
            spheres
        }
    }

    pub fn capture_image(&mut self, path: &str) {
        /*The amount of rays is determined by the amount of pixels, which comes from Film.
        Recall that the Camera can parameterize a Ray with a 2D coord system (s,t),
        so convert x,y index from Film --> s,t normalized for Camera ray
        Then, we can fire this ray out and see what color we get as a result against the scene.
            1. For each pixel index, parameterize to s,t
            2. Get perspective ray for s,t
            3. Cast ray out into scene
            4. Receive color to write back into pixel index
        */
        
        for y in 0..self.film.get_height() { //row loop
            for x in 0..self.film.get_width() { //column loop
                //1. Parameterize
                //note: +0.5 samples pixel center, not corner for accuracy
                let s: f32 = (x as f32 + 0.5) / self.film.get_width() as f32;
                let t: f32 = 1.0 - (y as f32 + 0.5) / self.film.get_height() as f32; 

                //2. Get perspective ray
                let curr_ray = self.camera.get_perspective_ray(s, t);

                //3. Cast
                let mut min_distance: f32 = f32::INFINITY;
                let mut captured_color: Color = Color::black();
                for sphere in &self.spheres {
                    if let Some(distance) = sphere.get_ray_intersection_result(curr_ray) { //if hit
                        if distance < min_distance { //if its closer to the camera
                            min_distance = distance;
                            captured_color = sphere.get_color_for_ray(curr_ray);
                        }
                    }
                }

                //4. Write color back into the pixel it belongs to
                self.film.set_pixel(x, y, captured_color);

            }
        }

        self.film.save(path).expect("Failed to save image.");
    }
}