/*
Implements a UNIT sphere where origin is 0,0 in local space. The radius == uniform scale so we only a transform.
Provides method for calculating a ray intersection result given a Ray. 
World-local conversion is handled by parent trait.
 */

use glam::{Vec2, Vec3, Quat};
use crate::{material::Material, ray::Ray, shape::{Hit, Shape, Transform}, texture_mapper::TextureMapper};

#[derive(Clone, Copy)]
pub struct Sphere {
    transform: Transform,
    mat: Material
}

//abstract for polymorphism
impl Shape for Sphere {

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

    /*Intersection methods can be defined by t, p
        t = parameter along the ray WHERE the ray hit
        p = the hit point according to t ==>   p = e + t dot d
            p(t) = eye(ray origin) + t(parametric value) dot d(ray direction)
    
    For a sphere, there are three intersection results: Miss, Graze, Hit
                                where discriminant -->   <0     =0     >0
    coming from this equation:
        (d dot d)t^2  +   2d (e - c)t    +    (e - c) dot (e - c) - R^2
             At^2             Bt                        C
    */
    fn intersect_local(&self, ray: Ray) -> Option<Hit> {
        let eye = ray.get_origin();
        let d = ray.get_direction();

        let a = d.dot(d);
        let b = 2.0* d.dot(eye);
        //note: removed the (eye - self.get_position()) and self.get_radius() since we are now in local space
        let c = eye.dot(eye) - 1.0;

        let discriminant = b * b - 4.0 * a * c;

        if discriminant < 0.0 { //Miss
            return None;
        }
        else if discriminant == 0.0 { //Graze
            let t = -b / (2.0 * a);

            if t > 0.0 { //hit has to be in front of ray

                let point = ray.evaluate(t);
                //Deprecated because we are now in local space
                //let normal = self.get_normal_from_hit(point);

                Some(Hit {
                    t,
                    point,
                    normal: point,
                    mat: self.mat
                })
            } else {
                None
            }
        } else { //Hit
            let root_discriminant = discriminant.sqrt();
            let t_far = (-b + root_discriminant) / (2.0 * a);
            let t_near = (-b - root_discriminant) / (2.0 * a);
            
            if t_near > 0.0 {       //common case

                let point = ray.evaluate(t_near);
                let normal = self.get_normal_from_hit(point);

                Some(Hit {
                    t: t_near,
                    point,
                    normal: point,
                    mat: self.mat
                })
            } else if t_far > 0.0 { //ray started inside sphere
                let point = ray.evaluate(t_far);
                let normal = self.get_normal_from_hit(point);

                Some(Hit {
                    t: t_far,
                    point,
                    normal: point,
                    mat: self.mat
                })
            } else {
                None
            }
        }
    }

    fn get_uv(&self, hit: &Hit) -> Vec2 {
        TextureMapper::sphere_uv(*self, *hit)
    }
}

//concrete 
impl Sphere {
    pub fn new(position: Vec3, radius: f32, mat: Material) -> Self { 
        Sphere { 
            transform: Transform::with_all_transform(
                position, 
                Vec3::splat(radius), 
                Quat::IDENTITY),
            mat
        }
    }

    pub fn new_default() -> Self {
        Sphere::new(
            Vec3::ZERO,
            1.0,
            Material::new_default()
        )
    }

    //getters
    pub fn get_position(&self) -> Vec3 {
        self.transform.get_translation()
    }
    pub fn get_radius(&self) -> f32 {
        self.transform.get_scale().x //assuming uniform scale for UNIT sphere
    }

    //normal can be used for shading and lighting
    pub fn get_normal_from_hit(&self, hit_point: Vec3) -> Vec3 {
        // n = (p - c) / R
        //Note: -c because the normal always points directly away from center
        let normal = (hit_point - self.get_position()) / self.get_radius();

        normal
    }
}


// -------------- TEST SUITE ----------- //
/*
#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 1e-4;
    const RED: Color = Color { r: 1.0, g: 0.0, b: 0.0, opacity: 1.0 };

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < EPS,
            "expected {expected}, got {actual}"
        );
    }

    fn assert_vec3_eq(actual: Vec3, expected: Vec3) {
        assert!(
            actual.abs_diff_eq(expected, EPS),
            "expected {expected:?}, got {actual:?}"
        );
    }

    // Sphere at (0, 0, -5) with radius 1 spans z from -6 to -4 along the Z axis.
    fn sphere_ahead() -> Sphere {
        Sphere::new(Vec3::new(0.0, 0.0, -5.0), 1.0, RED, Material::new_default())
    }

    fn cast(sphere: &Sphere, origin: Vec3, dir: Vec3) -> Option<f32> {
        sphere.get_ray_intersection_result(Ray::new(origin, dir))
    }

    // ---------- construction ----------

    #[test]
    fn constructor_and_getters() {
        let s = Sphere::new(Vec3::new(1.0, 2.0, 3.0), 4.0, RED, Material::new_default());
        assert_vec3_eq(s.get_position(), Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(s.get_radius(), 4.0);
        assert_eq!(s.get_color(), RED);
    }

    #[test]
    fn default_sphere_is_unit_white_at_origin() {
        let s = Sphere::new_default();
        assert_vec3_eq(s.get_position(), Vec3::ZERO);
        assert_eq!(s.get_radius(), 1.0);
        assert_eq!(s.get_color(), Color::white());
    }

    // ---------- hits ----------

    // Straight down -Z: the front of the sphere is at z = -4, so t = 4 (the far side, t = 6, is ignored).
    #[test]
    fn head_on_hit_returns_near_intersection() {
        let s = sphere_ahead();
        let t = cast(&s, Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0)).expect("should hit");
        assert_close(t, 4.0);

        let p = Vec3::ZERO + t * Vec3::new(0.0, 0.0, -1.0);
        assert_vec3_eq(p, Vec3::new(0.0, 0.0, -4.0));
        assert_vec3_eq(s.get_normal_from_hit(p), Vec3::new(0.0, 0.0, 1.0)); // faces the camera
    }

    // Ray offset by 0.5 in x: x^2 + (z+5)^2 = 1  =>  z = -5 + sqrt(0.75), so t = 5 - sqrt(0.75).
    #[test]
    fn off_center_hit() {
        let s = sphere_ahead();
        let o = Vec3::new(0.5, 0.0, 0.0);
        let t = cast(&s, o, Vec3::new(0.0, 0.0, -1.0)).expect("should hit");
        assert_close(t, 5.0 - 0.75_f32.sqrt());
    }

    // 3-4-5 setup: center at distance 5 in direction (0.6, 0.8, 0). Near hit at t = 4,
    // hit point (2.4, 3.2, 0), normal (-0.6, -0.8, 0).
    #[test]
    fn diagonal_hit_point_and_normal() {
        let s = Sphere::new(Vec3::new(3.0, 4.0, 0.0), 1.0, RED, Material::new_default());
        let d = Vec3::new(0.6, 0.8, 0.0);
        let t = cast(&s, Vec3::ZERO, d).expect("should hit");
        assert_close(t, 4.0);

        let p = t * d;
        assert_vec3_eq(p, Vec3::new(2.4, 3.2, 0.0));
        assert_vec3_eq(s.get_normal_from_hit(p), Vec3::new(-0.6, -0.8, 0.0));
    }

    // Eye at the center of a radius-2 sphere: near root is -2 (behind), far root is +2.
    #[test]
    fn ray_starting_inside_uses_far_intersection() {
        let s = Sphere::new(Vec3::ZERO, 2.0, RED, Material::new_default());
        let t = cast(&s, Vec3::ZERO, Vec3::X).expect("should hit from inside");
        assert_close(t, 2.0);

        let p = t * Vec3::X;
        assert_vec3_eq(p, Vec3::new(2.0, 0.0, 0.0));
        assert_vec3_eq(s.get_normal_from_hit(p), Vec3::X); // normal points outward even from inside
    }

    // A direction of length 2 is passed in. Whatever Ray::new does with it (keep or normalize),
    // origin + t * direction must land on the surface, and here at (0, 0, -4).
    #[test]
    fn hit_point_is_on_surface_for_unnormalized_direction() {
        let s = sphere_ahead();
        let ray = Ray::new(Vec3::ZERO, Vec3::new(0.0, 0.0, -2.0));
        let (o, d) = (ray.get_origin(), ray.get_direction());

        let t = s.get_ray_intersection_result(ray).expect("should hit");
        let p = o + t * d;
        assert_close((p - s.get_position()).length(), 1.0);
        assert_vec3_eq(p, Vec3::new(0.0, 0.0, -4.0));
    }

    // ---------- misses ----------

    #[test]
    fn ray_passing_beside_sphere_misses() {
        let s = sphere_ahead();
        assert_eq!(cast(&s, Vec3::new(2.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0)), None);
    }

    #[test]
    fn ray_pointing_away_from_sphere_misses() {
        let s = sphere_ahead();
        assert_eq!(cast(&s, Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0)), None);
    }

    // Sphere is on the line of the ray, but entirely behind its origin: both roots are negative.
    #[test]
    fn sphere_behind_the_eye_misses() {
        let s = sphere_ahead();
        assert_eq!(cast(&s, Vec3::new(0.0, 0.0, -10.0), Vec3::new(0.0, 0.0, -1.0)), None);
    }

    // Origin exactly on the surface at (0, 0, -4), heading away. Roots are t = -2 and t = 0,
    // and neither is > 0. (Values are exactly representable, so this is deterministic here.)
    #[test]
    fn ray_leaving_the_surface_misses() {
        let s = sphere_ahead();
        assert_eq!(cast(&s, Vec3::new(0.0, 0.0, -4.0), Vec3::new(0.0, 0.0, 1.0)), None);
    }

    // ---------- grazing ----------

    // Ray at x = 1 down -Z is tangent to the sphere at (1, 0, -5), so the discriminant is exactly 0
    // and t = 5. This is exact only because every number involved is representable in f32.
    #[test]
    fn tangent_ray_grazes_at_single_point() {
        let s = sphere_ahead();
        let t = cast(&s, Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0)).expect("graze");
        assert_close(t, 5.0);
    }

    // Just inside vs just outside the tangent line (x = 0.999 vs x = 1.001) brackets the graze case
    // without relying on exact float equality.
    #[test]
    fn just_inside_and_just_outside_tangent() {
        let s = sphere_ahead();
        let dir = Vec3::new(0.0, 0.0, -1.0);
        assert!(cast(&s, Vec3::new(0.999, 0.0, 0.0), dir).is_some());
        assert!(cast(&s, Vec3::new(1.001, 0.0, 0.0), dir).is_none());
    }

    // ---------- properties over many rays ----------

    // Fire a 21x21 grid of rays from the origin through the plane z = -1 (x, y from -1.0 to 1.0).
    // The sphere subtends tan(theta) = 1/sqrt(24) ~ 0.204, so only grid points with
    // i^2 + j^2 <= 4 (in steps of 0.1) hit. That's exactly 13 rays.
    #[test]
    fn grid_of_rays_hits_land_on_surface_facing_the_ray() {
        let s = sphere_ahead();
        let (mut hits, mut misses) = (0, 0);

        for i in -10..=10 {
            for j in -10..=10 {
                let dir = Vec3::new(i as f32 / 10.0, j as f32 / 10.0, -1.0).normalize();
                let ray = Ray::new(Vec3::ZERO, dir);
                let (o, d) = (ray.get_origin(), ray.get_direction());

                match s.get_ray_intersection_result(ray) {
                    Some(t) => {
                        hits += 1;
                        let p = o + t * d;
                        assert_close((p - s.get_position()).length(), 1.0); // on the surface
                        let n = s.get_normal_from_hit(p);
                        assert_close(n.length(), 1.0);                       // unit normal
                        assert!(n.dot(d) < 0.0, "normal should face the incoming ray");
                    }
                    None => misses += 1,
                }
            }
        }
        assert_eq!(hits, 13);
        assert_eq!(hits + misses, 21 * 21);
    }

    // ---------- color and normals ----------

    #[test]
    fn color_for_ray_is_sphere_color_on_hit_and_black_on_miss() {
        let s = sphere_ahead();
        let hit = s.get_color_for_ray(Ray::new(Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0)));
        let miss = s.get_color_for_ray(Ray::new(Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0)));
        assert_eq!(hit, RED);
        assert_eq!(miss, Color::black());
    }

    // Sphere at (1, 2, 3), radius 2: points on the surface along each axis.
    #[test]
    fn normals_on_axis_aligned_points() {
        let s = Sphere::new(Vec3::new(1.0, 2.0, 3.0), 2.0, RED, Material::new_default());
        assert_vec3_eq(s.get_normal_from_hit(Vec3::new(3.0, 2.0, 3.0)), Vec3::X);
        assert_vec3_eq(s.get_normal_from_hit(Vec3::new(-1.0, 2.0, 3.0)), -Vec3::X);
        assert_vec3_eq(s.get_normal_from_hit(Vec3::new(1.0, 4.0, 3.0)), Vec3::Y);
        assert_vec3_eq(s.get_normal_from_hit(Vec3::new(1.0, 2.0, 1.0)), -Vec3::Z);
    }
}
    */
