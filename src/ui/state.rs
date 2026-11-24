//Shared state every view reads and writes. Views never talk to each other directly - they go through this.

use glam::Vec3;
use crate::scene::Scene;
use super::camera_controller::CameraController;

pub const SCENE_COUNT: usize = 7;
pub const SCENE_EARTH: usize = 6;

//indexes
pub fn scene_name(index: usize) -> &'static str {
    match index {
        0 => "Main Scene",
        1 => "Corner Scene",
        2 => "Comparison Scene",
        3 => "Pyramid Scene",
        4 => "Suzanne Scene",
        5 => "Vase Scene",
        _ => "Earth Scene",
    }
}

//returns a pre-built Scene 
pub fn make_scene(index: usize) -> Scene {
    match index {
        0 => Scene::new_main1(),
        1 => Scene::corner(Some(Vec3::new(-7.0, -2.0, -4.0))),
        2 => Scene::comparison(),
        3 => Scene::pyramid(),
        4 => Scene::mesh_test(),
        5 => Scene::mesh_vase(),
        _ => Scene::earth(),
    }
}

//struct to keep track of selections in editor
pub struct EditorState {
    pub scene: Scene,
    pub selected_scene: usize,
    pub selected_camera: usize,          //for the PRESET cameras
    pub editor_camera: CameraController, //the scene view's camera
    pub selected_object: Option<usize>, //TODO: swap for a stable ID once objects can be deleted
    pub selected_light: usize,
    pub needs_preview_render: bool,     //any view sets this; SceneView re-renders once per frame
    pub object_dirty: bool,             //if the object in ObjectView has changed
    pub filename: String,
}

impl EditorState {
    pub fn new(scene: Scene) -> Self {
        // The last camera is the default preview camera in the current scene presets.
        let selected_camera = scene.cameras.len().saturating_sub(2);
        // The editor camera starts here from the preview cam.
        let editor_camera = CameraController::from_camera(&scene.cameras[selected_camera]);
        Self {
            scene,
            selected_scene: SCENE_EARTH,
            selected_camera,
            editor_camera,
            selected_object: None,
            selected_light: 0,
            needs_preview_render: false,
            object_dirty: false,
            filename: "final_image".to_string(),
        }
    }

    pub fn load_scene(&mut self, index: usize) {
        self.selected_scene = index;
        self.scene = make_scene(index);
        self.selected_camera = self.scene.cameras.len().saturating_sub(2);
        self.editor_camera = CameraController::from_camera(&self.scene.cameras[self.selected_camera]);
        self.selected_object = None;
        self.selected_light = 0;
        self.needs_preview_render = true;
        self.object_dirty = true;
    }

    pub fn select_camera(&mut self, index: usize) {
        self.selected_camera = index;   //change in scene selection
        self.editor_camera = CameraController::from_camera(&self.scene.cameras[index]); //snap the editor cam
        self.needs_preview_render = true;   //re-render flag
    }

    //selected object index, guaranteed in range
    pub fn selected_object_index(&self) -> Option<usize> {
        self.selected_object
            .filter(|&index| index < self.scene.scene_objects.len())
    }
}