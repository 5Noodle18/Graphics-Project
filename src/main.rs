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
pub mod scene_catalog;

fn main() {
    if std::env::args().any(|arg| arg == "--write-default-scenes") {
        scene_catalog::SceneCatalog::write_defaults()
            .expect("failed to write default scene files");
        return;
    }

    //create the scenes pre-defined in scene.rs if --render flag is provided in terminal
    //     > cargo run -- --render
    if std::env::args().any(|arg| arg == "--render") {
        let scene1 = scene_catalog::SceneCatalog::load(scene_catalog::SCENE_MAIN)
            .expect("failed to load the default Main scene");
        let scene2 = scene_catalog::SceneCatalog::load(scene_catalog::SCENE_CORNER)
            .expect("failed to load the default Corner scene");
        scene1.render("render/main");
        scene2.render("render/coffee");
        return;
    }

    //Deprecated, uses old preview.rs.
    //TODO: Maybe turn into argument command?
    //preview::run(SceneCatalog::load(SCENE_MAIN).unwrap()).expect("Failed to open scene preview");

    //run the UI app
    let scene = scene_catalog::SceneCatalog::load(scene_catalog::SCENE_EARTH)
        .expect("failed to load the default Earth scene");
    ui::run(scene).expect("failed to open the editor");
}
