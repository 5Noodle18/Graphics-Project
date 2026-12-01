# Scene files

Scenes are stored as portable folders containing a versioned, human-readable
`.scene.json` file and an `assets/` directory. The checked-in presets live in
`scenes/default/`. User-created packages live beside it under `scenes/<name>/`.
At startup the application discovers only the shipped presets under
`scenes/default/`. User scene packages under `scenes/<name>/` are loaded only
when selected through **Load Scene File**; loading one adds it to the selector
for the current session without making it an automatic startup scene.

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
External OBJ and texture files are copied into `assets/models/` and
`assets/textures/`. Paths in the JSON are relative to the scene file, so the
entire package folder can be moved to another checkout or sent to another user.
OBJ-referenced material libraries and texture maps are copied into that mesh's
asset directory as well. Saving fails with the missing asset's path instead of
writing a scene package that cannot be reconstructed.

## User and developer workflows

Use **Save Scene File** in the Properties panel to create a package such as
`scenes/my_scene/my_scene.scene.json`. It is immediately added to the scene
selector for the current session, but it is not auto-loaded on the next
startup. Send or move the whole `my_scene/` folder. Use **Load Scene File**
with either the JSON path or a package folder containing exactly one
`.scene.json` file. The toolbar's **Refresh Scenes** button rescans only
`scenes/default/` without restarting.

If the chosen scene file already exists, the normal save action leaves it
unchanged and displays separate **Overwrite Existing Scene** and cancel actions.

Regenerate the checked-in preset files from the original Rust fixtures with:

```sh
cargo run -- --write-default-scenes
```

Preset generation is deterministic. Regenerating without changing a fixture or
the format should leave every default file byte-for-byte unchanged.

The persistence API is split between `SceneSaver`, `SceneLoader`, and
`SceneCatalog` in `src/scene_file.rs` and `src/scene_catalog.rs`.
