//modules (structure-internal)
pub mod camera;
pub mod color;
pub mod film;
pub mod light;
pub mod material;
pub mod obj_loader;
pub mod plane;
#[path = "polyMesh.rs"]
pub mod poly_mesh;
pub mod preview;
pub mod ray;
pub mod render;
pub mod scene;
pub mod scene_catalog;
pub mod scene_file;
pub mod shape;
pub mod sphere;
pub mod texture;
pub mod texture_mapper;
pub mod ui;

fn main() {
    if std::env::args().any(|arg| arg == "--write-default-scenes") {
        scene_catalog::SceneCatalog::write_defaults().expect("failed to write default scene files");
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
    let (scene, catalog, selected_scene) = scene_catalog::SceneCatalog::load_initial("Comparison Scene")
        .expect("failed to load any scene from scenes/default");
    ui::run(scene, catalog, selected_scene).expect("failed to open the editor");
}
