/*
Scene structure to hold all the essentials of a scene. This gets thrown into the Render.
Should hold:
- list of point lights
- ambient light
- list of scene objects <--- this can by DYNAMIC Shape trait
- skybox color (default if no ray hit)
- list of camera, film pairs
*/

use std::path::Path;
use rand::prelude::*;
use glam::Vec3;
use crate::{camera::Camera, color::Color, film::Film, light::Light, material::Material, obj_loader::ObjLoader, plane::Plane, render::Render, shape::Shape, sphere::Sphere, texture::{Texture, TextureStore}};

pub const WIDTH: u32 = 1024;
pub const HEIGHT: u32 = 768;
pub const PREVIEW_WIDTH: u32 = 320;
pub const PREVIEW_HEIGHT: u32 = 240;

#[derive(Clone, Copy)]
pub struct Glow {
    pub center: Vec3,
    pub radius: f32,    //how far the halo reaches (bigger than the sun sphere)
    pub color: Color,
    pub strength: f32,  //>1.0 saturates the core to pure white
}

pub struct Scene {
    pub ambient_light: Light,
    pub scene_lights: Vec<Light>,
    pub scene_objects: Vec<Box<dyn Shape>>,  //Box allows us to allocate a ?-sized object
    pub sky_color: Color,
    pub cameras: Vec<Camera>,
    pub preview_cam: Camera,
    pub film: Film,
    pub textures: TextureStore,
    pub glows: Vec<Glow>,
}

#[derive(Clone)]
pub struct SceneSnapshot {
    ambient_light: Light,
    scene_lights: Vec<Light>,
    scene_objects: Vec<Box<dyn Shape>>,
    sky_color: Color,
    cameras: Vec<Camera>,
    preview_cam: Camera,
    render_width: u32,
    render_height: u32,
    textures: TextureStore,
    glows: Vec<Glow>,
}

impl SceneSnapshot {
    pub fn into_scene(self) -> Scene {
        Scene {
            ambient_light: self.ambient_light,
            scene_lights: self.scene_lights,
            scene_objects: self.scene_objects,
            sky_color: self.sky_color,
            cameras: self.cameras,
            preview_cam: self.preview_cam,
            film: Film::new(self.render_width, self.render_height),
            textures: self.textures,
            glows: self.glows,
        }
    }
}

impl Clone for Scene {
    fn clone(&self) -> Self {
        Self {
            ambient_light: self.ambient_light,
            scene_lights: self.scene_lights.clone(),
            scene_objects: self.scene_objects.clone(),
            sky_color: self.sky_color,
            cameras: self.cameras.clone(),
            preview_cam: self.preview_cam,
            // Film pixels are derived output. Snapshots retain only render dimensions.
            film: Film::new(self.film.get_width(), self.film.get_height()),
            textures: self.textures.clone(),
            glows: self.glows.clone(),
        }
    }
}

impl Scene {

    pub fn snapshot(&self) -> SceneSnapshot {
        SceneSnapshot {
            ambient_light: self.ambient_light,
            scene_lights: self.scene_lights.clone(),
            scene_objects: self.scene_objects.clone(),
            sky_color: self.sky_color,
            cameras: self.cameras.clone(),
            preview_cam: self.preview_cam,
            render_width: self.film.get_width(),
            render_height: self.film.get_height(),
            textures: self.textures.clone(),
            glows: self.glows.clone(),
        }
    }

    pub fn restore(&mut self, snapshot: SceneSnapshot) {
        self.ambient_light = snapshot.ambient_light;
        self.scene_lights = snapshot.scene_lights;
        self.scene_objects = snapshot.scene_objects;
        self.sky_color = snapshot.sky_color;
        self.cameras = snapshot.cameras;
        self.preview_cam = snapshot.preview_cam;
        self.film = Film::new(snapshot.render_width, snapshot.render_height);
        self.textures = snapshot.textures;
        self.glows = snapshot.glows;
    }

    pub fn new(ambient_light: Light, scene_lights: Vec<Light>, scene_objects: Vec<Box<dyn Shape>>,
        sky_color: Color, cameras: Vec<Camera>, preview_cam: Camera, film: Film) -> Self {
        Scene {
            ambient_light,
            scene_lights,
            scene_objects,
            sky_color,
            cameras,
            preview_cam,
            film,
            textures: TextureStore::default(),
            glows: Vec::default(),
        }
    }

    pub fn new_no_ambient(scene_lights: Vec<Light>, scene_objects: Vec<Box<dyn Shape>>, 
        sky_color: Color, cameras: Vec<Camera>, preview_cam: Camera, film: Film) -> Self {
        Scene {
            ambient_light: Light::new_global(0.0, Color::black()),
            scene_lights,
            scene_objects,
            sky_color,
            cameras,
            preview_cam,
            film,
            textures: TextureStore::default(),
            glows: Vec::default(),
        }
    }

    pub fn new_main1() -> Self {

        //object population
        let mat1 = Material::new(Color::from_255_to_rgb8(255, 192, 103), 1.0, 1.0, 30.0); //orange
        let mat2 = Material::new(Color::from_255_to_rgb8(130, 200, 229), 1.0, 1.0, 10.0); //blue in true origin
        let mat3 = Material::new(Color::from_255_to_rgb8(232, 114, 199), 1.0, 1.0, 60.0); //pink
        let mat4 = Material::new(Color::from_255_to_rgb8(100, 255, 0), 1.0, 1.0, 30.0); //green
        let floor_mat = Material::new(Color::from_255_to_rgb8(41, 69, 41), 1.0, 1.0, 10.0); //dark_green

        let sphere1 = Sphere::new(Vec3::new(1.0, 1.0, 1.0), 1.0, mat1); //orange
        let sphere2 = Sphere::new(Vec3::new(0.0, 0.0, 0.0), 1.2, mat2); //blue in true origin
        let sphere3 = Sphere::new(Vec3::new(0.0, 2.0, -1.0), 1.0, mat3); //pink
        let sphere4 = Sphere::new(Vec3::new(-5.0, -0.5, 0.0), 1.5, mat4); //green
        let floor = Plane::new(Vec3::new(0.0, -3.0, 0.0), Vec3::Y, floor_mat); //dark grayish
        let scene_objects: Vec<Box<dyn Shape>> = vec![
            Box::new(sphere1),
            Box::new(sphere2),
            Box::new(sphere3),
            Box::new(sphere4),
            Box::new(floor),
        ];

        //light population
        let ambient_light = Light::new_global(1.0, Color::white());   //everything gets full ambient lighting
        let scene_lights: Vec<Light> = vec![
            Light::new(Vec3::Y * 5.0, 0.5, Color::white()),
            Light::new(Vec3::new(5.0, 5.0, 0.0), 0.5, Color::white())
        ]; 

        //camera population 
        let film = Film::new(WIDTH, HEIGHT); //let's just reuse film

        let cam1 = Camera::new(Vec3::new(4.0, 5.0, 1.0),Vec3::ZERO, film.aspect(), 60.0, 1.0);
        let cam2 = Camera::new(Vec3::new(-8.0, 2.0, -5.0),Vec3::ZERO, film.aspect(), 50.0, 2.0); 
        let cam3 = Camera::new(Vec3::new(10.0, 0.0, 5.0),Vec3::ZERO, film.aspect(), 40.0, 2.1);
        let cam4 = Camera::new(Vec3::new(-3.0, -2.0, 5.0), Vec3::new(-2.0, -1.0, 1.0), film.aspect(), 90.0, 1.0);
        let cameras = vec![cam1, cam2, cam3, cam4];
        
        let mut preview_cam = cam3;
        preview_cam.set_aspect(4.0 / 3.0);

        //return
        Scene {
            ambient_light,
            scene_lights,
            scene_objects,
            sky_color: Color::from_255_to_rgb8(171, 218, 235),
            cameras,
            preview_cam,
            film,
            textures: TextureStore::default(),
            glows: Vec::default(),
        }
    }

    pub fn corner(corner_point: Option<Vec3>) -> Self {

        // ---- object population ---- //
        //define a 3D corner with 3 planes (cool browns)
        let corner_point = corner_point.unwrap_or(Vec3::ZERO);

        let x_mat = Material::new(Color::from_255_to_rgb8(112, 69, 41), 1.0, 1.0, 10.0); // facing x
        let y_mat = Material::new(Color::from_255_to_rgb8(102, 81, 67), 1.0, 1.0, 10.0); // facing y
        let z_mat = Material::new(Color::from_255_to_rgb8(92, 83, 72), 1.0, 1.0, 10.0);  // facing z

        let xy_plane = Plane::new(corner_point, Vec3::Z, z_mat);
        let yz_plane = Plane::new(corner_point, Vec3::X, x_mat);
        let xz_plane = Plane::new(corner_point, Vec3::Y, y_mat);

        //spheres
        let mat1 = Material::new(Color::from_255_to_rgb8(210, 180, 140), 1.0, 1.0, 30.0); //tan
        let mat2 = Material::new(Color::from_255_to_rgb8(141, 110, 99), 1.0, 1.0, 10.0);  //chocolate
        let mat3 = Material::new(Color::from_255_to_rgb8(112, 128, 144), 1.0, 1.0, 60.0); //gray
        let mat4 = Material::new(Color::from_255_to_rgb8(245, 245, 220), 1.0, 1.0, 30.0); //beige

        let sphere1 = Sphere::new(Vec3::new(1.0, 1.0, 1.0), 1.0, mat1); //orange
        let sphere2 = Sphere::new(Vec3::new(0.0, 0.0, 0.0), 1.2, mat2); //blue in true origin
        let sphere3 = Sphere::new(Vec3::new(0.0, 2.0, -1.0), 1.0, mat3); //pink
        let sphere4 = Sphere::new(Vec3::new(-5.0, -0.5, 0.0), 1.5, mat4); //green

        let scene_objects: Vec<Box<dyn Shape>> = vec![
            Box::new(sphere1),
            Box::new(sphere2),
            Box::new(sphere3),
            Box::new(sphere4),
            Box::new(xy_plane),
            Box::new(yz_plane),
            Box::new(xz_plane)
        ];

        // ---- light population ---- //
        let ambient_light = Light::new_global(0.4, Color::white());    //soft lighting
        let scene_lights: Vec<Light> = vec![
            Light::new(Vec3::new(1.0, 5.0, 5.0), 0.5, Color::white()),
            Light::new(Vec3::new(5.0, 5.0, 1.0), 0.6, Color::white())
        ];  

        // ---- cam population ---- // dependent on is_preview
        let film = Film::new(WIDTH, HEIGHT); //let's just reuse film

        let cam1 = Camera::new(Vec3::new(4.0, 5.0, 1.0),Vec3::ZERO, film.aspect(), 60.0, 1.0);
        let cam2 = Camera::new(Vec3::new(-6.5, -1.5, -3.5),Vec3::new(0.0,0.0,1.0), film.aspect(), 50.0, 2.0); 
        let cam3 = Camera::new(Vec3::new(10.0, 0.0, 5.0),Vec3::ZERO, film.aspect(), 40.0, 2.1);
        let cam4 = Camera::new(Vec3::new(-3.0, -1.5, 5.0), Vec3::new(-2.0, -1.0, 1.0), film.aspect(), 70.0, 1.0);
        let cameras = vec![cam1, cam2, cam3, cam4];
        
        let mut preview_cam = cam3;
        preview_cam.set_aspect(4.0 / 3.0);  //aspect of preview: 320x240

        //return
        Scene {
            ambient_light,
            scene_lights,
            scene_objects,
            sky_color: Color::from_255_to_rgb8(171, 218, 235),
            cameras,
            preview_cam,
            film,
            textures: TextureStore::default(),
            glows: Vec::default(),
        }
    }

    pub fn comparison() -> Self {
        
        // ---- object population ---- //
        let mat1 = Material::new(Color::from_255_to_rgb8(87, 14, 4), 1.0, 1.0, 50.0); // all dark red
        let mat2 = Material::new(Color::from_255_to_rgb8(87, 14, 4), 1.0, 0.3, 50.0); 
        let mat3 = Material::new(Color::from_255_to_rgb8(87, 14, 4), 0.3, 1.0, 50.0); 
        let mat4 = Material::new(Color::from_255_to_rgb8(87, 14, 4), 0.3, 0.3, 50.0);
        let floor_mat = Material::new(Color::from_255_to_rgb8(240, 240, 240), 1.0, 1.0, 10.0); //almost white

        let sphere1 = Sphere::new(Vec3::new(-4.5, 0.0, 0.0), 1.0, mat1); 
        let sphere2 = Sphere::new(Vec3::new(-1.5, 0.0, 0.0), 1.0, mat2); 
        let sphere3 = Sphere::new(Vec3::new(1.5, 0.0, 0.0), 1.0, mat3); 
        let sphere4 = Sphere::new(Vec3::new(4.5, 0.0, 0.0), 1.0, mat4);
        let floor = Plane::new(Vec3::new(0.0, -1.0, 0.0), Vec3::Y, floor_mat); //dark grayish
        let scene_objects: Vec<Box<dyn Shape>> = vec![
            Box::new(sphere1),
            Box::new(sphere2),
            Box::new(sphere3),
            Box::new(sphere4),
            Box::new(floor),
        ];

        // ---- light population ---- //
        let ambient_light = Light::new_global(0.1, Color::white());   //everything gets full ambient lighting
        let scene_lights: Vec<Light> = vec![
            Light::new(Vec3::new(-2.0, 5.0, -2.0), 0.5, Color::white()),
            Light::new(Vec3::new(2.0, 5.0, -2.0), 0.5, Color::white())
        ]; 

        // ---- camera population ---- //
        let film = Film::new(WIDTH, HEIGHT); //let's just reuse film

        let cam1 = Camera::new(Vec3::new(-7.0, 4.0, 0.0),Vec3::ZERO, film.aspect(), 60.0, 1.0);
        let cam2 = Camera::new(Vec3::new(7.0, 4.0, 0.0),Vec3::ZERO, film.aspect(), 60.0, 1.0); 
        let cam3 = Camera::new(Vec3::new(0.0, 2.0, -7.0),Vec3::ZERO, film.aspect(), 60.0, 1.0);
        let cam4 = Camera::new(Vec3::new(0.0, 2.0, 7.0), Vec3::ZERO, film.aspect(), 60.0, 1.0);
        let cameras = vec![cam1, cam2, cam3, cam4];
        
        let mut preview_cam = cam3;
        preview_cam.set_aspect(4.0 / 3.0);

        //return
        Scene {
            ambient_light,
            scene_lights,
            scene_objects,
            sky_color: Color::from_255_to_rgb8(171, 218, 235),
            cameras,
            preview_cam,
            film,
            textures: TextureStore::default(),
            glows: Vec::default(),
        }
    }

    pub fn pyramid() -> Self {
        let pyramid_material =
            Material::new(Color::from_255_to_rgb8(196, 132, 58), 1.0, 0.25, 24.0);
        let ground_material =
            Material::new(Color::from_255_to_rgb8(34, 139, 34), 1.0, 0.0, 1.0);

        let pyramid_lift = 0.5;
        let vertices = vec![
            Vec3::new(-1.5, pyramid_lift, -1.5),
            Vec3::new(1.5, pyramid_lift, -1.5),
            Vec3::new(1.5, pyramid_lift, 1.5),
            Vec3::new(-1.5, pyramid_lift, 1.5),
            Vec3::new(0.0, 3.0 + pyramid_lift, 0.0),
        ];
        let vertices1 = vec![
            Vec3::new(-1.5 + 3.0, pyramid_lift, -1.5),
            Vec3::new(1.5 + 3.0, pyramid_lift, -1.5),
            Vec3::new(1.5 + 3.0, pyramid_lift, 1.5),
            Vec3::new(-1.5 + 3.0, pyramid_lift, 1.5),
            Vec3::new(0.0 + 3.0, 3.0 + pyramid_lift, 0.0),
        ];
        let vertices2 = vec![
            Vec3::new(-1.5, pyramid_lift, -1.5 + 3.0),
            Vec3::new(1.5, pyramid_lift, -1.5 + 3.0),
            Vec3::new(1.5, pyramid_lift, 1.5 + 3.0),
            Vec3::new(-1.5, pyramid_lift, 1.5 + 3.0),
            Vec3::new(0.0, 3.0 + pyramid_lift, 0.0 + 3.0),
        ];
        let vertices3 = vec![
            Vec3::new(-1.5 + 3.0, pyramid_lift, -1.5 + 3.0),
            Vec3::new(1.5 + 3.0, pyramid_lift, -1.5 + 3.0),
            Vec3::new(1.5 + 3.0, pyramid_lift, 1.5 + 3.0),
            Vec3::new(-1.5 + 3.0, pyramid_lift, 1.5 + 3.0),
            Vec3::new(0.0 + 3.0, 3.0 + pyramid_lift, 0.0 + 3.0),
        ];
        let vertices4 = vec![
            Vec3::new(-1.5 + 1.5, pyramid_lift + 3.0, -1.5 + 1.5),
            Vec3::new(1.5 + 1.5, pyramid_lift + 3.0, -1.5 + 1.5),
            Vec3::new(1.5 + 1.5, pyramid_lift + 3.0, 1.5 + 1.5),
            Vec3::new(-1.5 + 1.5, pyramid_lift + 3.0, 1.5 + 1.5),
            Vec3::new(0.0 + 1.5, 3.0 + pyramid_lift + 3.0, 0.0 + 1.5),
        ];
        let triangle_indices = vec![
            [0, 4, 1],
            [1, 4, 2],
            [2, 4, 3],
            [3, 4, 0],
            [0, 1, 2],
            [0, 2, 3],
        ];
        let pyramid = crate::poly_mesh::PolyMesh::new_with_triangles(
            crate::shape::Transform::new(Vec3::ZERO),
            pyramid_material,
            vertices,
            triangle_indices.clone(),
        );
        let pyramid1 = crate::poly_mesh::PolyMesh::new_with_triangles(
            crate::shape::Transform::new(Vec3::ZERO),
            pyramid_material,
            vertices1,
            triangle_indices.clone(),
        );
        let pyramid2 = crate::poly_mesh::PolyMesh::new_with_triangles(
            crate::shape::Transform::new(Vec3::ZERO),
            pyramid_material,
            vertices2,
            triangle_indices.clone(),
        );
        let pyramid3= crate::poly_mesh::PolyMesh::new_with_triangles(
            crate::shape::Transform::new(Vec3::ZERO),
            pyramid_material,
            vertices3,
            triangle_indices.clone(),
        );
        let pyramid4= crate::poly_mesh::PolyMesh::new_with_triangles(
            crate::shape::Transform::new(Vec3::ZERO),
            pyramid_material,
            vertices4,
            triangle_indices.clone(),
        );
        let ground = Plane::new(Vec3::ZERO, Vec3::Y, ground_material);
        let scene_objects: Vec<Box<dyn Shape>> =
            vec![
                Box::new(pyramid),
                Box::new(pyramid1),
                Box::new(pyramid2),
                Box::new(pyramid3),
                Box::new(pyramid4),
                Box::new(ground)
            ];

        let ambient_light = Light::new_global(0.25, Color::white());
        let scene_lights = vec![
            Light::new(Vec3::new(-3.0, 7.0, -4.0), 0.8, Color::white()),
            Light::new(Vec3::new(4.0, 5.0, 3.0), 0.35, Color::white()),
        ];

        let film = Film::new(WIDTH, HEIGHT);
        let target = Vec3::new(0.0, 1.5, 0.0);
        let cam1 = Camera::new(Vec3::new(10.5, 4.5, 10.0), target, film.aspect(), 45.0, 1.0);
        let cam2 = Camera::new(Vec3::new(-10.0, 3.5, 5.5), target, film.aspect(), 45.0, 1.0);
        let cam3 = Camera::new(Vec3::new(4.0, 1.0, 15.0), target, film.aspect(), 45.0, 1.0);
        let off_center_target = Vec3::new(1.0, 1.2, 0.0);
        let cam4 = Camera::new(
            Vec3::new(5.5, 14.5, 7.0),
            off_center_target,
            film.aspect(),
            45.0,
            1.0,
        );
        let cameras = vec![cam1, cam2, cam3, cam4];
        let preview_cam = Camera::new(
            Vec3::new(5.5, 4.5, 7.0),
            target,
            PREVIEW_WIDTH as f32 / PREVIEW_HEIGHT as f32,
            45.0,
            1.0,
        );

        Scene {
            ambient_light,
            scene_lights,
            scene_objects,
            sky_color: Color::from_255_to_rgb8(135, 206, 235),
            cameras,
            preview_cam,
            film,
            textures: TextureStore::default(),
            glows: Vec::default(),
        }
    }

    pub fn mesh_test() -> Self {
        let mut suzanne = ObjLoader::load_model(
            std::path::Path::new("models/suzanne.obj"),
        )
        .expect("failed to load models/suzanne.obj");
        suzanne.set_mat(Material::new(
            Color::from_255_to_rgb8(190, 155, 125),
            1.0,
            0.3,
            32.0,
        ));

        let floor_material =
            Material::new(Color::from_255_to_rgb8(255, 253, 245), 1.0, 0.0, 1.0);
        let floor = Plane::new(Vec3::new(0.0, -1.0, 0.0), Vec3::Y, floor_material);
        let scene_objects: Vec<Box<dyn Shape>> =
            vec![Box::new(suzanne), Box::new(floor)];

        let ambient_light = Light::new_global(0.25, Color::white());
        let scene_lights = vec![Light::new(
            Vec3::new(-3.0, 5.0, 4.0),
            0.8,
            Color::white(),
        )];

        let film = Film::new(WIDTH, HEIGHT);
        let target = Vec3::new(0.0, 0.0, 0.0);
        let cameras = vec![
            Camera::new(Vec3::new(3.5, 2.5, 5.5), target, film.aspect(), 45.0, 1.0),
            Camera::new(Vec3::new(-3.5, 2.5, 5.5), target, film.aspect(), 45.0, 1.0),
            Camera::new(Vec3::new(0.0, 2.5, -6.0), target, film.aspect(), 45.0, 1.0),
            Camera::new(Vec3::new(0.0, 6.0, 5.5), target, film.aspect(), 45.0, 1.0),
        ];
        let preview_cam = Camera::new(
            Vec3::new(3.5, 2.5, 5.5),
            target,
            PREVIEW_WIDTH as f32 / PREVIEW_HEIGHT as f32,
            45.0,
            1.0,
        );

        Scene {
            ambient_light,
            scene_lights,
            scene_objects,
            sky_color: Color::from_255_to_rgb8(135, 206, 235),
            cameras,
            preview_cam,
            film,
            textures: TextureStore::default(),
            glows: Vec::default(),
        }
    }

    pub fn mesh_vase() -> Self {
        //loading different meshes
        let mut backdrop = ObjLoader::load_model(
            std::path::Path::new("models/corner_backdrop.obj"),
        )
        .expect("failed to load models/corner_backdrop.obj");
        let mut table = ObjLoader::load_model(
            std::path::Path::new("models/table.obj"),
        )
        .expect("failed to load models/table.obj");
        let mut vase = ObjLoader::load_model(
            std::path::Path::new("models/vase.obj"),
        )
        .expect("failed to load models/vase.obj");
        //setting their mats
        backdrop.set_mat(Material::new(
            Color::from_255_to_rgb8(240, 238, 233),  //off-white
            0.9,
            0.05,
            2.0,
        ));
        table.set_mat(Material::new(
            Color::from_255_to_rgb8(115, 79, 54), //brownish
            0.7,
            0.3,
            15.0,
        ));
        vase.set_mat(Material::new(
            Color::from_255_to_rgb8(235, 94, 85),   //ceramic
            0.6,
            0.7,
            40.0,
        ));

        //skipping floor since that's what the backdrop's for
        let scene_objects: Vec<Box<dyn Shape>> = vec![
            Box::new(backdrop),
            Box::new(table),
            Box::new(vase),
        ];

        let ambient_light = Light::new_global(0.75, Color::white());
        let scene_lights = vec![
            Light::new(
                Vec3::new(3.0, 5.0, 4.0),
                0.65,
                Color::from_255_to_rgb8(84, 188, 123),
            ),
            Light::new(
                Vec3::new(0.0, 0.0, 5.0),
                0.8,
                Color::white(),
            )
        ];

        let film = Film::new(WIDTH, HEIGHT);
        let target = Vec3::new(0.0, 0.0, 0.0);
        let cameras = vec![
            Camera::new(Vec3::new(12.0, 5.0, 4.0), target, film.aspect(), 45.0, 1.0),
            Camera::new(Vec3::new(0.0, 5.0, 15.5), target, film.aspect(), 45.0, 1.0),
            Camera::new(Vec3::new(-12.5, 5.0, 4.0), target, film.aspect(), 45.0, 1.0),
        ];
        let preview_cam = Camera::new(
            Vec3::new(3.5, 2.5, 5.5),
            target,
            PREVIEW_WIDTH as f32 / PREVIEW_HEIGHT as f32,
            45.0,
            1.0,
        );

        Scene {
            ambient_light,
            scene_lights,
            scene_objects,
            sky_color: Color::from_255_to_rgb8(135, 206, 235),
            cameras,
            preview_cam,
            film,
            textures: TextureStore::default(),
            glows: Vec::default(),
        }
    }

    pub fn earth() -> Self {
        
        // ---- object population ---- //
        //Note: methodology is now (optional)texture --> material --> shape
        let mut textures = TextureStore::default();
        let earth_tex = textures.add(Texture::load(Path::new("textures/earth-map.jpg")).expect("earth-map.jpg"));
        let sun_tex = textures.add(Texture::load(Path::new("textures/sun-map.jpg")).expect("sun-map.jpg"));
        let earth_mat = Material::with_texture(Color::white(), 1.0, 0.2, 20.0, earth_tex);
        let star_mat = Material::new(Color::white(), 1.0, 0.1, 5.0).emissive();
        let sun_mat = Material::with_texture(Color::white(), 1.0, 1.0, 1.0, sun_tex).emissive();

        //for positions, I imagine a curtain at depth around = n, where stars are randomly populated along the other axis
        let globe = Sphere::new(Vec3::ZERO, 1.5, earth_mat); 
        let sun = Sphere::new(Vec3::new(5.0, 30.0, -50.0), 8.0, sun_mat);
        // Keep the built-in preset reproducible so its checked-in scene file can
        // be regenerated without producing unrelated diffs.
        let mut rng = StdRng::seed_from_u64(0xEA47_5CE1);
        let mut scene_objects: Vec<Box<dyn Shape>> = Vec::with_capacity(201);
        scene_objects.push(Box::new(globe));
        scene_objects.push(Box::new(sun));

        //camera 2 stars
        for _ in 0..200 {
            
            let x_offset = rng.random_range(-30.0..=-20.0); //depth
            let y_offset = rng.random_range(-50.0..=26.0);
            let z_offset = rng.random_range(-60.0..=40.0);
            let radius = rng.random_range(0.1..=0.25);

            let curr_star = Sphere::new(Vec3::new(x_offset, y_offset, z_offset), radius, star_mat);
            scene_objects.push(Box::new(curr_star));
        }
        //camera 4 stars
        for _ in 0..200 {
            let x_offset = rng.random_range(-50.0..=50.0);
            let y_offset = rng.random_range(-10.0..=90.0);
            let z_offset = rng.random_range(-80.0..=-70.0); //depth
            let radius = rng.random_range(0.1..=0.25);

            let curr_star = Sphere::new(Vec3::new(x_offset, y_offset, z_offset), radius, star_mat);
            scene_objects.push(Box::new(curr_star));
        }

        // ---- light population ---- //
        let ambient_light = Light::new_global(0.1, Color::white());   //everything gets full ambient lighting
        let scene_lights: Vec<Light> = vec![
            Light::new(Vec3::new(5.0, 30.0, -50.0), 0.9, Color::white()), //positioned away from stars
        ]; 

        // ---- camera population ---- //
        let film = Film::new(WIDTH, HEIGHT); //let's just reuse film

        let cam1 = Camera::new(Vec3::new(-7.0, 4.0, 0.0),Vec3::ZERO, film.aspect(), 60.0, 1.0);
        //original pos = 7, 4, 0 target = 0,0,0, fov = 60
        let cam2 = Camera::new(Vec3::new(6.0, 3.0, 0.0),Vec3::new(0.0, 0.0, -2.0), film.aspect(), 60.0, 1.0); //render worthy
        let cam3 = Camera::new(Vec3::new(0.0, 2.0, -7.0),Vec3::ZERO, film.aspect(), 60.0, 1.0);
        //original pos = 0, 2, 7 target = 0,0,0 fov = 60
        let cam4 = Camera::new(Vec3::new(1.0, -1.5, 6.0), Vec3::new(0.5, 1.0, 0.0), film.aspect(), 50.0, 1.0); //render worthy
        let cameras = vec![cam1, cam2, cam3, cam4];
        
        let mut preview_cam = cam3;
        preview_cam.set_aspect(4.0 / 3.0);

        let glows = vec![
            Glow {
                center: Vec3::new(5.0, 30.0, -50.0),
                radius: 11.0,
                color: Color::from_255_to_rgb8(252, 229, 112),
                strength: 1.0,
            },
            Glow {
                center: Vec3::new(0.5, 0.5, -0.3),
                radius: 1.2,
                color: Color::white(),
                strength: 1.2,
            }
        ];

        //return
        Scene {
            ambient_light,
            scene_lights,
            scene_objects,
            sky_color: Color::black(),
            cameras,
            preview_cam,
            film,
            textures,
            glows
        }
    }

    //render helper to call in main
    pub fn render(&self, path: &str) {     
        //run through each camera in the scene normally
        for (index, cam) in self.cameras.iter().enumerate() {
            let final_path =  format!("{}{}.png", path, index);
            let mut render = Render::new(*cam, self.film.clone(), self); 
            render.capture_image(&final_path);
        }
    }

    pub fn render_preview(&self, camera_index: usize) -> Film {
        let camera = self.cameras.get(camera_index).copied().unwrap_or(self.preview_cam);
        self.render_preview_with_camera(camera)
    }

    pub fn render_preview_with_camera(&self, camera: Camera) -> Film {
        let film = Film::new(PREVIEW_WIDTH, PREVIEW_HEIGHT);
        let mut render = Render::new(camera, film, self);
        render.render_to_film();
        render.into_film()
    }

    pub fn render_with_camera_and_film(&self, camera: Camera, film: Film) -> Film {
        let mut render = Render::new(camera, film, self);
        render.render_to_film();
        render.into_film()
    }

    //getters
    pub fn get_ambient_light(&self) -> Light                 { self.ambient_light }
    pub fn get_scene_lights(&self)  -> &Vec<Light>           { &self.scene_lights }
    pub fn get_scene_objects(&self) -> Vec<Box<dyn Shape>>  { self.scene_objects.clone() }  //Box allows us to allocate a ?-sized object
    pub fn get_sky_color(&self)     -> Color                 { self.sky_color  }
    pub fn get_cameras(&self)       -> &Vec<Camera>          { &self.cameras  }
    pub fn get_film(&self)          -> &Film                 { &self.film }
}
