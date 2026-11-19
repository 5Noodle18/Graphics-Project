use std::path::{Path, PathBuf};

use glam::Vec3;

use crate::{
    scene::Scene,
    scene_file::{SceneFileError, SceneLoader, SceneSaver},
};

pub const SCENE_MAIN: usize = 0;
pub const SCENE_CORNER: usize = 1;
pub const SCENE_COMPARE: usize = 2;
pub const SCENE_PYRAMID: usize = 3;
pub const SCENE_SUZANNE: usize = 4;
pub const SCENE_VASE: usize = 5;
pub const SCENE_EARTH: usize = 6;
pub const SCENE_COUNT: usize = DEFAULT_SCENES.len();

#[derive(Clone, Copy, Debug)]
pub struct SceneDescriptor {
    pub name: &'static str,
    pub filename: &'static str,
}

pub const DEFAULT_SCENES: [SceneDescriptor; 7] = [
    SceneDescriptor {
        name: "Main Scene",
        filename: "main.scene.json",
    },
    SceneDescriptor {
        name: "Corner Scene",
        filename: "corner.scene.json",
    },
    SceneDescriptor {
        name: "Comparison Scene",
        filename: "comparison.scene.json",
    },
    SceneDescriptor {
        name: "Pyramid Scene",
        filename: "pyramid.scene.json",
    },
    SceneDescriptor {
        name: "Suzanne Scene",
        filename: "suzanne.scene.json",
    },
    SceneDescriptor {
        name: "Vase Scene",
        filename: "vase.scene.json",
    },
    SceneDescriptor {
        name: "Earth Scene",
        filename: "earth.scene.json",
    },
];

pub struct SceneCatalog;

impl SceneCatalog {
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

    /// Regenerates the checked-in presets from their original Rust fixtures.
    /// This is intentionally explicit so normal application startup never
    /// overwrites scene files.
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("scenes/default")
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
        assert_eq!(names.len(), SCENE_COUNT);

        let mut filenames: Vec<_> = DEFAULT_SCENES.iter().map(|scene| scene.filename).collect();
        filenames.sort_unstable();
        filenames.dedup();
        assert_eq!(filenames.len(), SCENE_COUNT);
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
    fn every_default_scene_survives_a_semantic_round_trip() {
        let directory = tempdir().unwrap();
        for index in 0..SCENE_COUNT {
            let name = SceneCatalog::name(index);
            let scene = SceneCatalog::load(index).unwrap();
            let before = SceneSaver::to_file(&scene, name).unwrap();
            let path = directory
                .path()
                .join(format!("round-trip-{index}.scene.json"));

            SceneSaver::save(&scene, name, &path).unwrap();
            let reloaded = SceneLoader::load(path).unwrap();
            let after = SceneSaver::to_file(&reloaded, name).unwrap();

            assert_eq!(before, after, "{name} changed during round trip");
        }
    }
}
