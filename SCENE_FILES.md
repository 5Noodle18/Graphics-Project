# Scene files

Scenes are stored as versioned, human-readable JSON files with the extension
`.scene.json`. The checked-in presets live in `scenes/default/`; the application
loads that catalog at startup and whenever the user switches scenes.

## Saved state

A file contains render dimensions and sky color, textures, ambient and point
lights, cameras, objects, materials, and glow effects. Film pixels, BVHs,
decoded images, inverse matrices, and normal matrices are runtime caches and
are rebuilt when loading.

Every object has one geometry description, one material, and one final TRS
transform:

```json
{
  "id": "object-1",
  "geometry": {
    "type": "sphere"
  },
  "transform": {
    "translation": [1.0, 2.0, -3.0],
    "rotation_xyzw": [0.0, 0.0, 0.0, 1.0],
    "scale": [2.0, 1.0, 2.0]
  },
  "material": {
    "base_color": [1.0, 0.2, 0.1, 1.0],
    "diffuse": 1.0,
    "specular": 0.4,
    "blinn_phong": 32.0,
    "emissive": false
  }
}
```

The editor does not serialize a history of translate, rotate, and scale
commands. Undo history is session state; the scene file records the final
combined translation, quaternion rotation, and scale.

Primitive geometry is identified by its type. OBJ meshes reference an external
file, while procedural meshes embed vertices, normals, and triangle indices.
External asset paths are written relative to the scene file so a project folder
can be moved without rewriting absolute paths.

## User and developer workflows

Use **Save Scene File** in the Properties panel to save the edited scene under
`scenes/`.

Regenerate the checked-in preset files from the original Rust fixtures with:

```sh
cargo run -- --write-default-scenes
```

Preset generation is deterministic. Regenerating without changing a fixture or
the format should leave every default file byte-for-byte unchanged.

The persistence API is split between `SceneSaver`, `SceneLoader`, and
`SceneCatalog` in `src/scene_file.rs` and `src/scene_catalog.rs`.
