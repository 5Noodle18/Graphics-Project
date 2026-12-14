# Interactive Ray-Tracing Editor

An interactive Rust desktop app for building, inspecting, and rendering 3D scenes. The editor connects scene editing directly to a ray-tracing pipeline, so changes to geometry, materials, cameras, and lights appear in the preview as you work.

## Demo

The app includes a live Scene View, object hierarchy, transform and material controls, shaded and wireframe inspection, progressive rendering, OBJ import, undo/redo, and portable scene-file saving.

### Scene editor

![Interactive scene editor](final_pics/app-base.png)

### Render view

![Progressive render view](final_pics/app-render-mode-notice-sharp-renderimg.png)

### Wireframe inspection

![Wireframe object inspection](final_pics/app-wireframe-mode.png)

### Rendered result

![Rendered scene](final_pics/final_image3.png)

## Run it

Install Rust, then run the interactive editor from the project directory:

```sh
cargo run
```

For a batch render of the available cameras and scene presets:

```sh
cargo run -- --render
```

## Highlights

- Edit scene objects, transforms, materials, cameras, and lights in one window.
- Switch between ready-made scene presets, including comparison, Suzanne, vase, earth, pyramid, and corner scenes.
- Toggle between shaded and wireframe views while inspecting geometry.
- Use progressive rendering to see the image refine as samples accumulate.
- Import OBJ meshes and treat them like any other scene object.
- Save and load portable scene packages containing scene data and assets.

More details are available in [LIVE_PREVIEW.md](LIVE_PREVIEW.md), [SCENE_FILES.md](SCENE_FILES.md), the [5-minute demo script](DEMO_SCRIPT.md), and [Who Did What](WHO_DID_WHAT.md).
