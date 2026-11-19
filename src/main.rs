//imports (external)
use glam::{Vec3};
//imports (internal)
use crate::scene::Scene;
//modules (structure-internal)
pub mod camera;
pub mod film;
pub mod sphere;
pub mod color;
pub mod render;
pub mod plane;
pub mod shape;
pub mod light;
pub mod material;
pub mod scene;
pub mod ray;
pub mod preview;
pub mod polyMesh;
pub mod obj_loader;
pub mod texture_mapper;
pub mod texture;
pub mod ui;
pub mod scene_file;

fn main() {
    //create the scenes pre-defined in scene.rs if --render flag is provided in terminal
    //     > cargo run -- --render
    if std::env::args().any(|arg| arg == "--render") {
        let scene1 = Scene::new_main1();
        let scene2 = Scene::corner(Some(Vec3::new(-7.0, -2.0, -4.0)));
        scene1.render("render/main");
        scene2.render("render/coffee");
        return;
    }

    //Deprecated, uses old preview.rs.
    //TODO: Maybe turn into argument command?
    //preview::run(Scene::new_main1()).expect("Failed to open scene preview");

    //run the UI app
    ui::run(Scene::new_main1());
}
