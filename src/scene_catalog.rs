use std::{
    fs,
    path::{Path, PathBuf},
};

use glam::Vec3;

use crate::{
    scene::Scene,
    scene_file::{SceneFileError, SceneLoader, SceneSaver},
};

#[cfg(test)]
use crate::scene_file::{GeometryFile, MeshSourceFile, SceneFile};

pub const SCENE_MAIN: usize = 0;
pub const SCENE_CORNER: usize = 1;
pub const SCENE_COMPARE: usize = 2;
pub const SCENE_PYRAMID: usize = 3;
pub const SCENE_SUZANNE: usize = 4;
pub const SCENE_VASE: usize = 5;
pub const SCENE_EARTH: usize = 6;

#[derive(Clone, Copy, Debug)]
pub struct DefaultSceneDescriptor {
    pub name: &'static str,
    pub filename: &'static str,
}

pub const DEFAULT_SCENES: [DefaultSceneDescriptor; 7] = [
    DefaultSceneDescriptor {
        name: "Main Scene",
        filename: "main.scene.json",
    },
    DefaultSceneDescriptor {
        name: "Corner Scene",
        filename: "corner.scene.json",
    },
    DefaultSceneDescriptor {
        name: "Comparison Scene",
        filename: "comparison.scene.json",
    },
    DefaultSceneDescriptor {
        name: "Pyramid Scene",
        filename: "pyramid.scene.json",
    },
    DefaultSceneDescriptor {
        name: "Suzanne Scene",
        filename: "suzanne.scene.json",
    },
    DefaultSceneDescriptor {
        name: "Vase Scene",
        filename: "vase.scene.json",
    },
    DefaultSceneDescriptor {
        name: "Earth Scene",
        filename: "earth.scene.json",
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneEntry {
    pub name: String,
    pub path: PathBuf,
}

impl SceneEntry {
    pub fn load(&self) -> Result<Scene, SceneFileError> {
        SceneLoader::load(&self.path)
    }
}

pub struct SceneCatalog;

impl SceneCatalog {
    /// Compatibility helpers for the original generated fixtures.
    pub fn name(index: usize) -> &'static str {
        DEFAULT_SCENES
            .get(index)
            .unwrap_or(&DEFAULT_SCENES[SCENE_MAIN])
            .name
    }

    pub fn path(index: usize) -> PathBuf {
        default_scene_directory().join(
            DEFAULT_SCENES
                .get(index)
                .unwrap_or(&DEFAULT_SCENES[SCENE_MAIN])
                .filename,
        )
    }

    pub fn load(index: usize) -> Result<Scene, SceneFileError> {
        let descriptor = DEFAULT_SCENES.get(index).ok_or_else(|| {
            SceneFileError::Invalid(format!("default scene index {index} is out of range"))
        })?;
        SceneLoader::load(default_scene_directory().join(descriptor.filename))
    }

    /// Finds every valid `*.scene.json` inside a folder or its subfolders.
    pub fn discover_default() -> Result<Vec<SceneEntry>, SceneFileError> {
        Self::discover_in(default_scene_directory())
    }

    pub fn discover_library() -> Result<Vec<SceneEntry>, SceneFileError> {
        Self::discover_in(scene_library_directory())
    }

    pub fn discover_in(directory: impl AsRef<Path>) -> Result<Vec<SceneEntry>, SceneFileError> {
        let directory = directory.as_ref();
        fs::create_dir_all(directory)?;
        let mut scene_paths = Vec::new();
        collect_scene_paths(directory, &mut scene_paths)?;
        let mut entries = Vec::new();
        for path in scene_paths {

            // Malformed files are not selectable. A valid file with a missing
            // asset remains visible and reports the useful error on selection.
            let Ok(file) = SceneLoader::read_file(&path) else {
                continue;
            };
            if file.validate().is_err() {
                continue;
            }
            entries.push(SceneEntry {
                name: file.name,
                path: path.canonicalize().unwrap_or(path),
            });
        }

        entries.sort_by(|left, right| {
            let left_rank = default_rank(&left.path).unwrap_or(usize::MAX);
            let right_rank = default_rank(&right.path).unwrap_or(usize::MAX);
            left_rank
                .cmp(&right_rank)
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
                .then_with(|| left.path.cmp(&right.path))
        });
        Ok(entries)
    }

    pub fn load_initial(
        preferred_name: &str,
    ) -> Result<(Scene, Vec<SceneEntry>, usize), SceneFileError> {
        let entries = Self::discover_library()?;
        if entries.is_empty() {
            return Err(SceneFileError::Invalid(format!(
                "no valid .scene.json files were found in '{}'",
                default_scene_directory().display()
            )));
        }

        let preferred = entries
            .iter()
            .position(|entry| entry.name == preferred_name)
            .unwrap_or(0);
        let mut failures = Vec::new();
        let candidates = std::iter::once(preferred)
            .chain((0..entries.len()).filter(|index| *index != preferred));
        for index in candidates {
            match entries[index].load() {
                Ok(scene) => return Ok((scene, entries, index)),
                Err(error) => failures.push(format!("{}: {error}", entries[index].name)),
            }
        }
        Err(SceneFileError::Invalid(format!(
            "none of the discovered scenes could be loaded: {}",
            failures.join("; ")
        )))
    }

    /// Regenerates the checked-in presets from their original Rust fixtures.
    pub fn write_defaults() -> Result<(), SceneFileError> {
        let scenes = vec![
            (DEFAULT_SCENES[SCENE_MAIN], Scene::new_main1()),
            (
                DEFAULT_SCENES[SCENE_CORNER],
                Scene::corner(Some(Vec3::new(-7.0, -2.0, -4.0))),
            ),
            (DEFAULT_SCENES[SCENE_COMPARE], Scene::comparison()),
            (DEFAULT_SCENES[SCENE_PYRAMID], Scene::pyramid()),
            (DEFAULT_SCENES[SCENE_SUZANNE], Scene::mesh_test()),
            (DEFAULT_SCENES[SCENE_VASE], Scene::mesh_vase()),
            (DEFAULT_SCENES[SCENE_EARTH], Scene::earth()),
        ];

        for (descriptor, scene) in scenes {
            SceneSaver::save(
                &scene,
                descriptor.name,
                default_scene_directory().join(descriptor.filename),
            )?;
        }
        Ok(())
    }
}

pub fn default_scene_directory() -> PathBuf {
    scene_library_directory().join("default")
}

pub fn scene_library_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("scenes")
}

fn default_rank(path: &Path) -> Option<usize> {
    let filename = path.file_name()?.to_str()?;
    DEFAULT_SCENES
        .iter()
        .position(|descriptor| descriptor.filename == filename)
}

fn collect_scene_paths(directory: &Path, paths: &mut Vec<PathBuf>) -> Result<(), SceneFileError> {
    for directory_entry in fs::read_dir(directory)? {
        let directory_entry = directory_entry?;
        let file_type = directory_entry.file_type()?;
        let path = directory_entry.path();
        if file_type.is_dir() {
            collect_scene_paths(&path, paths)?;
        } else if file_type.is_file()
            && path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".scene.json"))
        {
            paths.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn catalog_descriptors_are_unique() {
        let mut names: Vec<_> = DEFAULT_SCENES.iter().map(|scene| scene.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), DEFAULT_SCENES.len());

        let mut filenames: Vec<_> = DEFAULT_SCENES.iter().map(|scene| scene.filename).collect();
        filenames.sort_unstable();
        filenames.dedup();
        assert_eq!(filenames.len(), DEFAULT_SCENES.len());
    }

    #[test]
    fn discovery_includes_additional_scene_files() {
        let directory = tempdir().unwrap();
        let scene = Scene::new_main1();
        SceneSaver::save(
            &scene,
            "Zulu",
            directory.path().join("nested/zulu.scene.json"),
        )
        .unwrap();
        SceneSaver::save(&scene, "Alpha", directory.path().join("alpha.scene.json")).unwrap();

        let entries = SceneCatalog::discover_in(directory.path()).unwrap();
        assert_eq!(
            entries
                .iter()
                .map(|entry| entry.name.as_str())
                .collect::<Vec<_>>(),
            ["Alpha", "Zulu"]
        );
    }

    #[test]
    fn every_checked_in_default_scene_loads() {
        let expected_object_counts = [5, 7, 5, 6, 2, 3, 402];
        for (index, expected_objects) in expected_object_counts.into_iter().enumerate() {
            let scene = SceneCatalog::load(index).unwrap_or_else(|error| {
                panic!("failed to load {}: {error}", SceneCatalog::name(index))
            });
            assert_eq!(
                scene.scene_objects.len(),
                expected_objects,
                "{}",
                SceneCatalog::name(index)
            );
            assert!(
                !scene.cameras.is_empty(),
                "{} has no cameras",
                SceneCatalog::name(index)
            );
        }
    }

    #[test]
    fn checked_in_defaults_only_reference_bundled_assets() {
        for descriptor in DEFAULT_SCENES {
            let path = default_scene_directory().join(descriptor.filename);
            let file = SceneLoader::read_file(&path).unwrap();
            for texture in &file.textures {
                assert!(texture.path.starts_with("assets/textures"));
                assert!(default_scene_directory().join(&texture.path).is_file());
            }
            for object in &file.objects {
                if let GeometryFile::Mesh {
                    source: MeshSourceFile::External { path: asset },
                } = &object.geometry
                {
                    assert!(asset.starts_with("assets/models"));
                    let obj_path = default_scene_directory().join(asset);
                    assert!(obj_path.is_file());
                    let obj_text = fs::read_to_string(&obj_path).unwrap();
                    for line in obj_text.lines() {
                        if let Some(mtl) = line.trim_start().strip_prefix("mtllib ") {
                            assert!(obj_path.parent().unwrap().join(mtl.trim()).is_file());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_default_scene_survives_a_semantic_round_trip() {
        let directory = tempdir().unwrap();
        for index in 0..DEFAULT_SCENES.len() {
            let name = SceneCatalog::name(index);
            let scene = SceneCatalog::load(index).unwrap();
            let mut before = SceneSaver::to_file(&scene, name).unwrap();
            let path = directory
                .path()
                .join(format!("round-trip-{index}.scene.json"));

            SceneSaver::save(&scene, name, &path).unwrap();
            let reloaded = SceneLoader::load(path).unwrap();
            let mut after = SceneSaver::to_file(&reloaded, name).unwrap();
            erase_asset_locations(&mut before);
            erase_asset_locations(&mut after);

            assert_eq!(before, after, "{name} changed during round trip");
        }
    }

    fn erase_asset_locations(file: &mut SceneFile) {
        for texture in &mut file.textures {
            texture.path = PathBuf::from("texture");
        }
        for object in &mut file.objects {
            if let GeometryFile::Mesh {
                source: MeshSourceFile::External { path },
            } = &mut object.geometry
            {
                *path = PathBuf::from("mesh");
            }
        }
    }
}
