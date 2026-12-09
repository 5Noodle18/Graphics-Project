use crate::{camera::Camera, color::Color, film::Film, material::Material, ray::Ray, scene::Scene, shape::{Hit, Shape}};
use glam::{Vec2, Vec3};

/* Goal: Create an image using:
    - 1024x768 film
    - camera
    Firing a single camera ray per pixel in the image
    Since this hot loop has access to all of the Rust structures, it makes most sense for shading/lighting to occur here (prevents spaghettification).
*/

const EPSILON: f32 = 0.001;

pub struct Render<'a> {
    camera: Camera,
    film: Film,
    scene: &'a Scene        //<'a> and &'a denote this scene can be re-used over its lifetime
}

impl<'a> Render<'a> {
    pub fn new(cam: Camera, film: Film, scene: &'a Scene) -> Self {
        Render {
            camera: cam,
            film,
            scene
        }
    }

    pub fn capture_image(&mut self, path: &str) {
        /*The amount of rays is determined by the amount of pixels, which comes from Film.
        Recall that the Camera can parameterize a Ray with a 2D coord system (s,t),
        so convert x,y index from Film --> s,t normalized for Camera ray
        Then, we can fire this ray out and see what color we get as a result against the scene.
        We store the *closest* object in the scene to the camera in order to calculate its shading based off hit normal.
            1. For each pixel index, parameterize to s,t
            2. Get perspective ray for s,t
            3. Cast ray out into scene
            4. Perform lighting/shading effects on that color (if exists)
            5. Receive color to write back into pixel index
        */
        
        self.render_to_film();
        self.film.save(path).expect("Failed to save image.");
    }

    pub fn render_to_film(&mut self) {
        for y in 0..self.film.get_height() { //row loop
            for x in 0..self.film.get_width() { //column loop
                let s: f32 = (x as f32 + 0.5) / self.film.get_width() as f32;
                let t: f32 = 1.0 - (y as f32 + 0.5) / self.film.get_height() as f32; 
                let color = Self::sample(self.scene, self.camera, s, t);
                self.film.set_pixel(x, y, color);
            }
        }
    }

    pub fn sample(scene: &Scene, camera: Camera, s: f32, t: f32) -> Color {
        let curr_ray = camera.get_perspective_ray(s, t);
        let mut min_distance = f32::INFINITY;
        let mut captured_color = scene.sky_color;
        let mut hit_data = Hit {
            t: 0.0,
            point: Vec3::ZERO,
            normal: Vec3::ZERO,
            mat: Material::new_default(),
        };
        let mut captured_object: Option<&dyn Shape> = None;
        for object in &scene.scene_objects {
            if let Some(hit) = object.get_ray_intersection_result(curr_ray)
                && hit.t < min_distance
            {
                min_distance = hit.t;
                hit_data = hit;
                captured_color = hit_data.mat.get_color();
                captured_object = Some(object.as_ref());
            }
        }

        let mut shaded_color = captured_color;
        if let Some(shape) = captured_object {
            let uv = shape.get_uv(&hit_data);
            shaded_color = Self::shade_pixel(scene, hit_data, hit_data.mat, uv, camera);
        }

        for glow in &scene.glows {
            let to_center = glow.center - curr_ray.get_origin();
            let dir = curr_ray.get_direction().normalize();
            let t_closest = to_center.dot(dir);
            if t_closest <= 0.0 || t_closest > min_distance {
                continue;
            }

            let closest = (curr_ray.get_origin() + dir * t_closest - glow.center).length();
            let x = closest / glow.radius;
            let falloff = (-3.0 * x * x).exp();
            let add = glow.color * (glow.strength * falloff);
            shaded_color = Color {
                r: (shaded_color.get_r() + add.get_r()).clamp(0.0, 1.0),
                g: (shaded_color.get_g() + add.get_g()).clamp(0.0, 1.0),
                b: (shaded_color.get_b() + add.get_b()).clamp(0.0, 1.0),
                opacity: shaded_color.get_opacity(),
            };
        }
        shaded_color
    }

    pub fn into_film(self) -> Film {
        self.film
    }


    //helper to shade a pixel
    pub fn shade_pixel(scene: &Scene, hit_data: Hit, mat: Material, uv: Vec2, cam: Camera) -> Color {
        /*            diffuse                                  specular
            L = [kd * l * max(0, n.dot(l.direction))] + [ks * l * max(0, n.dot(h))^p]
            where:
                L = final_intensity, n = normal, h = half-vector
                l = light = (light.color * light.intensity)
                kd = diffuse, ks = specular, p = Blinn-Phong

            Note: this must be done PER light ray in the scene.
                  THEN finally, we can add the ambient lightings
                  L_final = ka*ambient.intensity + SUM([L])
        */

        //initializing
            //base color = texture map OR base color if none
        let base_color = match mat.get_texture() {
            Some(id) => scene.textures.get(id).sample(uv.x, uv.y),
            None => mat.get_color()
        };

            //EARLY EXIT - don't waste lighting calcs on materials that will always be fully lit
        if mat.is_emissive() { return base_color; }

        let mut color_sum = base_color * scene.ambient_light.get_color();  //tint base with ambient - our 'blank' canvas
        let n = hit_data.normal.normalize();         //we can do this out here since hit_data doesn't change
        let eye_dir = (cam.get_position() - hit_data.point).normalize();            //v unit vector
        //light loop
        for light_ray in &scene.scene_lights {

            //shadow ray CHECK: if LoS with light is obstructed, don't shade for this particular light!
            let shadow = light_ray.get_direction_from(hit_data.point);
            if shadow.is_none() { continue; } //if the light is at the same position
            
            let shadow_ray = Ray::new(hit_data.point + (n * EPSILON), shadow.unwrap().0); //EPSILON to avoid shadow acne, .0 to retrieve Vec3 from Option<(Vec3, f32)>
            let distance = shadow.unwrap().1;  //distance to light from point, .1 to retrieve f32 from Option<(Vec3, f32)>
            let mut is_shadowed = false;
            for object in &scene.scene_objects {
                //SKIP objects that are emmissive, they shouldn't block light sources
                if object.get_mat().is_emissive() { continue; }

                if let Some(hit) = object.get_ray_intersection_result(shadow_ray) {
                    //HIT, means the LoS is obstructed and we shouldn't light,
                    //but check if t is valid in:    epsilon < t < t_light (distance)
                    if hit.t > 0.0 && hit.t < distance {
                        is_shadowed = true; //LoS obstructed
                        break;              //don't need to check other objects, point is already shadowed
                    }
                }
            }
            if is_shadowed { continue; }    //don't shade this light, try next light

            //GREEN LIGHT - LoS is clear, start shading//
            //store values
            let light_color = light_ray.get_color();                               //light color
            let light_dir = shadow_ray.get_direction().normalize();                 //light direction coming FROM shade (hit) point
            let h = (eye_dir + light_dir).normalize();                              //half vector between eye and light
                                          
            let diffusion_dot = n.dot(light_dir).clamp(0.0, 1.0);           //from light
            let specular_dot = n.dot(h).clamp(0.0, 1.0);                    //from camera
            let phong = specular_dot.powf(mat.get_phong());                          //exponentiate

            //diffusion term: base color * kd * light color * angle(light)
            let diffuse = base_color * light_color * mat.get_diffuse() * diffusion_dot;

            //specular term: ks * light color * angle(cam)
            let specular = light_color * mat.get_specular() * phong;

            //combine and return to sum
            color_sum = color_sum + diffuse + specular;
        }
        //finally
        let final_color = color_sum;

        Color {
            r: final_color.get_r().clamp(0.0, 1.0),
            g: final_color.get_g().clamp(0.0, 1.0),
            b: final_color.get_b().clamp(0.0, 1.0),
            opacity: final_color.get_opacity()
        }
    }
}
