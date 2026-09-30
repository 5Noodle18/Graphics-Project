# Live Scene Preview

## Run it

From the project folder, run:

```powershell
cargo run
```

The preview window starts with the `Main scene`. Use the left panel to switch between the main and corner presets, choose one camera, edit an object's material color, adjust ambient or direct-light intensity and color, or change the sky color. A changed setting rerenders the image at 320 x 240. PNG batch rendering remains available:

```powershell
cargo run -- --render
```

That command renders all cameras from both scene presets into the `render` folder.

## How the pieces fit together

`preview.rs` is the desktop UI. `eframe` starts a native application window, and `egui` draws the controls and image. The `PreviewApp` struct owns the active `Scene`, its latest `Film`, and a GPU texture containing those pixels. In Rust, putting the scene and preview data on this struct lets them persist between UI updates rather than being recreated every frame.

`PreviewApp::update` is called when the UI needs drawing. Its controls set a `should_render` flag only when an input changes. After the controls run, the app calls `Scene::render_preview` for the selected camera, converts that `Film` into RGBA bytes, and replaces the displayed texture. This is an immediate-mode UI: the controls are described each update, while the application state in `PreviewApp` remembers their values.

The rendering and display path is:

```text
control changed
  -> Scene::render_preview(camera index)
  -> Render::render_to_film()
  -> Film (RGBA pixels)
  -> egui texture
  -> window
```

`Render::capture_image` uses the same `render_to_film` method and then saves the `Film` as a PNG. That keeps window rendering and file rendering on the same ray-tracing code path.

## Where to customize it

- Change the preview dimensions in `scene.rs` with `PREVIEW_WIDTH` and `PREVIEW_HEIGHT`.
- Change the initial compositions in `Scene::new_main1` and `Scene::corner`.
- Add/remove a scene preset in `preview.rs` by updating `make_scene` and the scene selector.
- Add more controls in `PreviewApp::controls`. If a control changes a scene value, set `should_render` to `true` so the window refreshes.
- Add another shape type by implementing `Shape`, including `set_mat`, so the material color control can update it.

Rendering currently happens synchronously on the UI thread. The 320 x 240 preview is intentionally small to keep this first version simple; increasing resolution or adding expensive effects can briefly freeze the window during a render. A worker thread and a loading/progress state would be a good next improvement if that becomes noticeable.
