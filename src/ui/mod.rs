//Editor front-end. Owns the window layout (Scene : Object : Properties = 2 : 1 : 1) and nothing else.

pub mod camera_controller;
pub mod history;
pub mod object_view;
pub mod object_import;
pub mod properties_view;
pub mod progressive_renderer;
pub mod render_view;
pub mod scene_view;
pub mod state;
pub mod selection;
pub mod hierarchy_view;
pub mod light_markers;
pub mod gizmo;

use crate::scene::Scene;
use crate::scene_catalog::SceneEntry;
use eframe::egui;
use object_view::ObjectView;
use properties_view::PropertiesView;
use render_view::RenderView;
use scene_view::SceneView;
use hierarchy_view::HierarchyView;
use state::EditorState;

pub fn run(
    scene: Scene,
    scene_catalog: Vec<SceneEntry>,
    selected_scene: usize,
) -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Ray Tracer Editor",
        options,
        Box::new(move |creation_context| {
            Ok(Box::new(EditorApp::new(
                creation_context,
                scene,
                scene_catalog,
                selected_scene,
            )))
        }),
    )
}

struct EditorApp {
    state: EditorState,
    scene_view: SceneView,
    object_view: ObjectView,
    hierarchy_view: HierarchyView,
    properties_view: PropertiesView,
    render_view: RenderView,
    main_view: MainView,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MainView {
    Scene,
    Render,
}

impl EditorApp {
    fn new(
        creation_context: &eframe::CreationContext<'_>,
        scene: Scene,
        scene_catalog: Vec<SceneEntry>,
        selected_scene: usize,
    ) -> Self {
        let state = EditorState::new(scene, scene_catalog, selected_scene);
        let scene_view = SceneView::new(&creation_context.egui_ctx, &state);
        let object_view = ObjectView::new(&creation_context.egui_ctx);
        let render_view = RenderView::new(&creation_context.egui_ctx);
        Self {
            state,
            scene_view,
            object_view,
            hierarchy_view: HierarchyView::new(),
            properties_view: PropertiesView::new(),
            render_view,
            main_view: MainView::Scene,
        }
    }

    fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let mut next_scene = self.state.selected_scene;
                egui::ComboBox::from_label("Scene")
                    .selected_text(self.state.current_scene_name())
                    .show_ui(ui, |ui| {
                        for (index, entry) in self.state.scene_catalog.iter().enumerate() {
                            ui.selectable_value(&mut next_scene, index, &entry.name);
                        }
                    });
                if next_scene != self.state.selected_scene {
                    self.state.load_scene(next_scene);
                }
                if ui.button("Refresh Scenes").clicked() {
                    self.state.refresh_scene_catalog();
                }

                ui.separator();
                if ui
                    .add_enabled(self.state.can_undo(), egui::Button::new("Undo"))
                    .clicked()
                {
                    self.state.undo();
                }
                if ui
                    .add_enabled(self.state.can_redo(), egui::Button::new("Redo"))
                    .clicked()
                {
                    self.state.redo();
                }

                ui.separator();
                ui.selectable_value(&mut self.main_view, MainView::Scene, "Scene View");
                ui.selectable_value(&mut self.main_view, MainView::Render, "Render View");
                let mut wireframe_mode = self.state.wireframe_mode;
                if ui
                    .toggle_value(&mut wireframe_mode, "Wireframe (M)")
                    .changed()
                {
                    self.state.set_wireframe_mode(wireframe_mode);
                }

                let mut next_camera = self.state.selected_camera;
                egui::ComboBox::from_label("Snap to camera")
                    .selected_text(format!("Camera {}", next_camera + 1))
                    .show_ui(ui, |ui| {
                        for index in 0..self.state.scene.cameras.len() {
                            ui.selectable_value(
                                &mut next_camera,
                                index,
                                format!("Camera {}", index + 1),
                            );
                        }
                    });
                if next_camera != self.state.selected_camera {
                    self.state.select_camera(next_camera);
                }
            });
        });
    }
}

impl eframe::App for EditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !ctx.wants_keyboard_input() {
            let undo = ctx.input(|input| {
                input.modifiers.command
                    && !input.modifiers.shift
                    && input.key_pressed(egui::Key::Z)
            });
            let redo = ctx.input(|input| {
                input.modifiers.command
                    && ((input.modifiers.shift && input.key_pressed(egui::Key::Z))
                        || input.key_pressed(egui::Key::Y))
            });
            if undo {
                self.state.undo();
            } else if redo {
                self.state.redo();
            }
            if ctx.input(|input| input.key_pressed(egui::Key::R)) {
                self.main_view = match self.main_view {
                    MainView::Scene => MainView::Render,
                    MainView::Render => MainView::Scene,
                };
            }
            if ctx.input(|input| input.key_pressed(egui::Key::M)) {
                self.state.toggle_wireframe_mode();
            }
        }

        self.toolbar(ctx);

        //Left half: SceneView
        let total_width = ctx.available_rect().width();
        egui::SidePanel::left("scene_view_panel")
            .resizable(false)
            .exact_width(total_width * 0.5)
            .show(ctx, |ui| match self.main_view {
                MainView::Scene => self.scene_view.show(ui, &mut self.state),
                MainView::Render => self.render_view.show(ui, &mut self.state),
            });

        //Right half, top: ObjectView (panels shrink the available rect, so this is half of what remains)
        let right_height = ctx.available_rect().height();
        egui::TopBottomPanel::top("object_view_panel")
            .resizable(false)
            .exact_height(right_height * 0.5)
            .show(ctx, |ui| {
                //split right half into two columns
                ui.columns(2, |columns| {
                    self.object_view.show(&mut columns[0], &mut self.state);
                    self.hierarchy_view.show(&mut columns[1], &mut self.state);
                });
            });

        //Right half, bottom: PropertiesView takes whatever is left
        egui::CentralPanel::default()
            .show(ctx, |ui| self.properties_view.show(ui, &mut self.state));

        //Re-render AFTER every view has had its chance to flag a change this frame (no one-frame lag)
        self.object_view.refresh(&mut self.state);
        if self.main_view == MainView::Scene {
            self.scene_view.refresh(&mut self.state);
        }
        self.render_view.update(ctx, &self.state);

        if !ctx.input(|input| input.pointer.any_down()) {
            self.state.finish_scene_edit();
        }
    }
}
