use glam::{Vec2, Vec3};

use crate::ray::Ray;

/*
Implements the Camera structure. 
Constructor takes 5 inputs: eye, target, aspect ratio, fov, and viewplane_distance.
With these 5 values, it can calculate the rest of the fields in the struct.

Has methods to return a perspective or othographic ray based on parameters s,t that represent horizontal, vertical 

Tests were generated using Claude Sonnet 5 (Medium). Running 'cargo test camera' passes all 15 tests.
 */

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    eye_position: Vec3,
    target_position: Vec3,
    aspect_ratio: f32,
    fov: f32, //vertical
    viewplane_distance: f32,
    height: f32,
    width: f32,
    basis: [Vec3; 3],
    center: Vec3,
    lower_left: Vec3,
}

impl Camera {
    // 5 inputs (params) = eye, target, aspect ratio, fov, viewplane distance
    pub fn new(eye: Vec3, target: Vec3, ratio: f32, fov: f32, distance: f32) -> Self {
        /* Useful info:
        height = 2*(eye-viewplane distance)*tan(theta/2)s
        width = aspect * height
        basis => (explained in calculate_basis())     
        Note:
            horizontal = width * u
            vertical = height * v
        The viewplane can be determined since we know viewplane_distance and w. 
            center(viewplane) = eye - distance * w
        From the center, we're able to determine any point on the viewplane using u (right-left span) and v (top-bottom span)
            viewplane_point = center + param_width * u + param_height * v
            --> lower_left = center - (width/2)*u - (height/2)*v
        */
        let fov_rads = fov.to_radians();
        let theta = (fov_rads/2.0).tan();
        let height: f32 = 2.0*distance*theta;
        let width = ratio * height;

        let [u, v, w] = Self::calculate_basis(eye, target, Vec3::new(0.0, 1.0, 0.0));
        let center = eye - distance * w;
        let lower_left = center - (width / 2.0) * u - (height / 2.0) * v;

        Camera {
            eye_position: eye,
            target_position: target,
            aspect_ratio: ratio,
            fov,
            viewplane_distance: distance,
            height: height,
            width: width,
            basis: [u, v, w],
            center: center,
            lower_left: lower_left
        }
    }

    #[cfg(test)]
    fn default_camera() -> Camera {
        Camera::new(
            Vec3::ZERO,
            Vec3::new(0.0, 0.0, -5.0), 
            16.0 / 9.0, 
            90.0, 
            1.0)
    }

    //helper method to calc the basis (u, v, w) - the camera's local coord system - based off eye, target and world.up
    //  w = local backward (orientation) = (eye - target) / || eye - target ||
    //  u = local right                  = (worldUp  * w) / || worldUp  * w ||
    //  v = local up                     = w * u
    pub fn calculate_basis(eye: Vec3, target: Vec3, world_up: Vec3) -> [Vec3; 3] {
        let w = (eye - target).normalize();
        //mut u because we could potentially divide by zero here when normalizing
        let mut u = world_up.cross(w);
        if u.length_squared() < 1e-8 {
            u = Vec3::Z.cross(w); //use Z instead
        }
        let u = u.normalize();
        let v = w.cross(u);
        [u, v , w]
    }

    /*Returns ray given parameters (s,t) on viewplane
        s = normalized 'x' of viewplane = (x+0.5)/width       = spanned by u (local right)
        t = normalized 'y' of viewplane = (1-(y+0.5))/height  = spanned by v (local up)
    A ray is just a position + direction. We want to shoot a ray from the eye through the point (s,t)
        Position begins with the eye, so they are the same.
        Direction is tricker. We have to calculation the Point on the viewplane (s,t) exists on:
            p = lower_left(viewplane) + s*horizontal + t*vertical (gives normalized point on 2D view plane)
            direction = p - eye
    */
    pub fn get_perspective_ray(&self, s: f32, t: f32) -> Ray {
        let [u, v, _w] = self.basis;
        
        let point = self.lower_left + (s * self.width * u) + (t * self.height * v);

        Ray::new(
            self.eye_position,
            (point - self.eye_position).normalize()
        )
    }

    //Orthographic has a fixed direction (-w, towards target),
    //so the origin simply slides along with s,t
    pub fn get_ortho_ray(&self, s: f32, t: f32) -> Ray {
        let [u, v ,w] = self.basis; 

        //need to offset by -0.5 since eye_position is already centered.
        let point = self.eye_position + ((s - 0.5) * self.width * u) + ((t - 0.5) * self.height * v);

        Ray::new(
            point,
            -w
        )
    }

    /// Projects a world-space point into normalized image coordinates.
    /// Returns `(uv, depth)`, where `uv` uses the renderer's bottom-left origin.
    pub fn project_point(&self, point: Vec3) -> Option<(Vec2, f32)> {
        let [right, up, backward] = self.basis;
        let relative = point - self.eye_position;
        let depth = -relative.dot(backward);
        if depth <= 1.0e-5 {
            return None;
        }

        let plane_scale = self.viewplane_distance / depth;
        let plane_x = relative.dot(right) * plane_scale;
        let plane_y = relative.dot(up) * plane_scale;
        Some((
            Vec2::new(plane_x / self.width + 0.5, plane_y / self.height + 0.5),
            depth,
        ))
    }



    //getters
    pub fn get_position(&self) -> Vec3 {
        self.eye_position
    }
    pub fn get_target_position(&self) -> Vec3 {
        self.target_position
    }
    pub fn get_aspect(&self) -> f32 {
        self.aspect_ratio
    }
    pub fn get_fov(&self) -> f32 {
        self.fov
    }
    pub fn get_height(&self) -> f32 {
        self.height
    }
    pub fn get_width(&self) -> f32 {
        self.width
    }
    pub fn get_viewplane_distance(&self) -> f32 {
        self.viewplane_distance
    }
    pub fn get_basis(&self) -> [Vec3; 3] {
        self.basis
    }

    pub fn set_aspect(&mut self, new_aspect: f32) {
        self.aspect_ratio = new_aspect;
        self.width = new_aspect * self.height;
        let [u, v, _w] = self.basis;
        self.lower_left = self.center - (self.width / 2.0) * u - (self.height / 2.0) * v;
    }
}


// Unit Testing
#[cfg(test)] // this attribute tells Rust to only compile and run this block only when testing
mod tests {
    use super::*;   // brings all items from the parent module into scope for testing

    const EPS: f32 = 1e-5;
    const ASPECT: f32 = 16.0 / 9.0;

    //need this assertion helper
    fn assert_vec3_eq(actual: Vec3, expected: Vec3) {
        assert!(
            actual.abs_diff_eq(expected, EPS),
            "expected {expected:?}, got {actual:?}"
        );
    }

    // Fires a perspective ray at (s, t) and checks it starts at the eye
    // and points at `expected_point` on the viewplane.
    fn assert_perspective_ray(cam: &Camera, s: f32, t: f32, expected_point: Vec3) {
        let ray = cam.get_perspective_ray(s, t);
        assert_vec3_eq(ray.get_origin(), cam.get_position());
        assert_vec3_eq(
            ray.get_direction(),
            (expected_point - cam.get_position()).normalize(),
        );
    }

    // Arbitrary position/orientation so the tests don't only pass for axis-aligned cameras.
    fn rotated_camera() -> Camera {
        Camera::new(
            Vec3::new(1.0, 2.0, 3.0),
            Vec3::new(4.0, -1.0, 7.0),
            1.5,
            70.0,
            2.0,
        )
    }

    // ---- construction tests ---- //
    #[test]
    fn initialization_test() {
        let cam = Camera::default_camera();

        assert_vec3_eq(cam.get_position(), Vec3::ZERO);
        assert_vec3_eq(cam.get_target_position(), Vec3::new(0.0, 0.0, -5.0));
        assert_eq!(cam.get_aspect(), ASPECT);
        assert_eq!(cam.get_fov(), 90.0);
        assert_eq!(cam.get_viewplane_distance(), 1.0);

        // tan(45°) = 1, so height = 2 * 1 * 1 = 2 and width = aspect * height
        assert!((cam.get_height() - 2.0).abs() < EPS);
        assert!((cam.get_width() - 2.0 * ASPECT).abs() < EPS);

        // viewplane center is `distance` in front of the eye
        assert_vec3_eq(cam.center, Vec3::new(0.0, 0.0, -1.0));
    }

    #[test]
    fn basis_of_default_camera() {
        let [u, v, w] = Camera::default_camera().get_basis();
        assert_vec3_eq(u, Vec3::X);
        assert_vec3_eq(v, Vec3::Y);
        assert_vec3_eq(w, Vec3::Z);
    }

    #[test]
    fn basis_is_orthonormal_and_right_handed() {
        let cam = rotated_camera();
        let [u, v, w] = cam.get_basis();

        // unit length
        assert!((u.length() - 1.0).abs() < EPS);
        assert!((v.length() - 1.0).abs() < EPS);
        assert!((w.length() - 1.0).abs() < EPS);

        // mutually perpendicular
        assert!(u.dot(v).abs() < EPS);
        assert!(u.dot(w).abs() < EPS);
        assert!(v.dot(w).abs() < EPS);

        // right-handed: u x v = w
        assert_vec3_eq(u.cross(v), w);

        // w points from the target back toward the eye
        assert_vec3_eq(w, (cam.get_position() - cam.get_target_position()).normalize());

        // no roll: "right" stays horizontal when world up is +Y
        assert!(u.y.abs() < EPS);
    }

    // ---- perspective tests ---- //
    #[test]
    fn evaluate_lower_left() {
        let cam = Camera::default_camera();
        let corner = Vec3::new(-ASPECT, -1.0, -1.0);
        assert_vec3_eq(cam.lower_left, corner);
        assert_perspective_ray(&cam, 0.0, 0.0, corner);
    }

    #[test]
    fn evaluate_lower_right() {
        let cam = Camera::default_camera();
        assert_perspective_ray(&cam, 1.0, 0.0, Vec3::new(ASPECT, -1.0, -1.0));
    }

    #[test]
    fn evaluate_top_left() {
        let cam = Camera::default_camera();
        assert_perspective_ray(&cam, 0.0, 1.0, Vec3::new(-ASPECT, 1.0, -1.0));
    }

    #[test]
    fn evaluate_top_right() {
        let cam = Camera::default_camera();
        assert_perspective_ray(&cam, 1.0, 1.0, Vec3::new(ASPECT, 1.0, -1.0));
    }

    #[test]
    fn center_ray_points_straight_ahead() {
        let ray = Camera::default_camera().get_perspective_ray(0.5, 0.5);
        assert_vec3_eq(ray.get_direction(), Vec3::new(0.0, 0.0, -1.0));
    }

    #[test]
    fn center_ray_points_at_target_for_rotated_camera() {
        let cam = rotated_camera();
        let ray = cam.get_perspective_ray(0.5, 0.5);
        assert_vec3_eq(
            ray.get_direction(),
            (cam.get_target_position() - cam.get_position()).normalize(),
        );
    }

    #[test]
    fn perspective_rays_have_unit_direction_and_start_at_eye() {
        let cam = rotated_camera();
        for i in 0..=4 {
            for j in 0..=4 {
                let (s, t) = (i as f32 / 4.0, j as f32 / 4.0);
                let ray = cam.get_perspective_ray(s, t);
                assert!((ray.get_direction().length() - 1.0).abs() < EPS, "({s}, {t})");
                assert_vec3_eq(ray.get_origin(), cam.get_position());
            }
        }
    }

    #[test]
    fn vertical_fov_is_angle_between_top_and_bottom_rays() {
        let cam = Camera::new(Vec3::ZERO, Vec3::new(0.0, 0.0, -5.0), ASPECT, 60.0, 1.0);
        let top = cam.get_perspective_ray(0.5, 1.0).get_direction();
        let bottom = cam.get_perspective_ray(0.5, 0.0).get_direction();
        let angle = top.angle_between(bottom).to_degrees();
        assert!((angle - 60.0).abs() < 1e-3, "got {angle}");
    }

    #[test]
    fn perspective_directions_do_not_depend_on_viewplane_distance() {
        let eye = Vec3::new(1.0, 2.0, 3.0);
        let target = Vec3::new(4.0, -1.0, 7.0);
        let near = Camera::new(eye, target, 1.5, 70.0, 1.0);
        let far = Camera::new(eye, target, 1.5, 70.0, 10.0);

        for &(s, t) in &[(0.0, 0.0), (1.0, 0.0), (0.25, 0.75), (1.0, 1.0)] {
            assert_vec3_eq(
                near.get_perspective_ray(s, t).get_direction(),
                far.get_perspective_ray(s, t).get_direction(),
            );
        }
    }

    // ---- orthographic tests ---- //

    #[test]
    fn ortho_direction_is_minus_w_everywhere() {
        let cam = rotated_camera();
        let [_, _, w] = cam.get_basis();
        for &(s, t) in &[(0.0, 0.0), (1.0, 0.0), (0.5, 0.5), (0.3, 0.9)] {
            assert_vec3_eq(cam.get_ortho_ray(s, t).get_direction(), -w);
        }
    }

    #[test]
    fn ortho_center_ray_starts_at_eye() {
        let cam = rotated_camera();
        assert_vec3_eq(cam.get_ortho_ray(0.5, 0.5).get_origin(), cam.get_position());
    }

    #[test]
    fn ortho_corner_origins_span_the_viewplane() {
        let cam = Camera::default_camera();
        assert_vec3_eq(cam.get_ortho_ray(0.0, 0.0).get_origin(), Vec3::new(-ASPECT, -1.0, 0.0));
        assert_vec3_eq(cam.get_ortho_ray(1.0, 0.0).get_origin(), Vec3::new(ASPECT, -1.0, 0.0));
        assert_vec3_eq(cam.get_ortho_ray(0.0, 1.0).get_origin(), Vec3::new(-ASPECT, 1.0, 0.0));
        assert_vec3_eq(cam.get_ortho_ray(1.0, 1.0).get_origin(), Vec3::new(ASPECT, 1.0, 0.0));
    }

    #[test]
    fn project_point_matches_center_and_rejects_points_behind_camera() {
        let camera = Camera::default_camera();
        let (uv, depth) = camera.project_point(Vec3::new(0.0, 0.0, -5.0)).unwrap();
        assert!(uv.abs_diff_eq(Vec2::splat(0.5), EPS));
        assert!((depth - 5.0).abs() < EPS);
        assert!(camera.project_point(Vec3::new(0.0, 0.0, 1.0)).is_none());
    }
}
