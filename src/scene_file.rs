//! Versioned scene-file persistence.
//!
//! The file model deliberately differs from the renderer's runtime model:
//! cached matrices, BVHs, decoded texture pixels, and film pixels are rebuilt
//! when a scene is loaded rather than serialized.

use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fmt, fs,
    io::Write,
    path::{Path, PathBuf},
};

use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::{
    camera::Camera,
    color::Color,
    film::Film,
    light::Light,
    material::Material,
    obj_loader::ObjLoader,
    plane::Plane,
    poly_mesh::PolyMesh,
    scene::{Glow, Scene},
    shape::{Shape, Transform},
    sphere::Sphere,
    texture::{Texture, TextureId, TextureStore},
};

pub const SCENE_FILE_FORMAT: &str = "graphics-project-scene";
pub const SCENE_FILE_VERSION: u32 = 1;

#[derive(Debug)]
pub enum SceneFileError {
    Io(std::io::Error),
    Json(serde_json::Error),
    Invalid(String),
    AlreadyExists(PathBuf),
    Asset { path: PathBuf, message: String },
    UnsupportedShape,
}

impl fmt::Display for SceneFileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "scene file I/O failed: {error}"),
            Self::Json(error) => write!(formatter, "invalid scene JSON: {error}"),
            Self::Invalid(message) => write!(formatter, "invalid scene: {message}"),
            Self::AlreadyExists(path) => write!(
                formatter,
                "scene file '{}' already exists; confirm overwrite to replace it",
                path.display()
            ),
            Self::Asset { path, message } => {
                write!(
                    formatter,
                    "failed to load asset '{}': {message}",
                    path.display()
                )
            }
            Self::UnsupportedShape => write!(formatter, "scene contains an unsupported shape type"),
        }
    }
}

impl Error for SceneFileError {}

impl From<std::io::Error> for SceneFileError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for SceneFileError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneFile {
    pub format: String,
    pub version: u32,
    pub name: String,
    pub render: RenderFile,
    #[serde(default)]
    pub textures: Vec<TextureFile>,
    pub ambient_light: AmbientLightFile,
    #[serde(default)]
    pub lights: Vec<PointLightFile>,
    #[serde(default)]
    pub cameras: Vec<CameraFile>,
    pub preview_camera: CameraFile,
    #[serde(default)]
    pub objects: Vec<ObjectFile>,
    #[serde(default)]
    pub glows: Vec<GlowFile>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RenderFile {
    pub width: u32,
    pub height: u32,
    pub sky_color: [f32; 4],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextureFile {
    pub id: String,
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AmbientLightFile {
    pub color: [f32; 4],
    pub intensity: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PointLightFile {
    pub id: String,
    pub position: [f32; 3],
    pub color: [f32; 4],
    pub intensity: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraFile {
    pub id: String,
    pub position: [f32; 3],
    pub target: [f32; 3],
    pub aspect_ratio: f32,
    pub vertical_fov_degrees: f32,
    pub viewplane_distance: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectFile {
    pub id: String,
    pub geometry: GeometryFile,
    pub transform: TransformFile,
    pub material: MaterialFile,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GeometryFile {
    Sphere,
    Plane,
    Mesh { source: MeshSourceFile },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum MeshSourceFile {
    External {
        path: PathBuf,
    },
    Embedded {
        vertices: Vec<[f32; 3]>,
        normals: Vec<[f32; 3]>,
        triangles: Vec<[usize; 3]>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TransformFile {
    pub translation: [f32; 3],
    /// Quaternion component order is x, y, z, w.
    pub rotation_xyzw: [f32; 4],
    pub scale: [f32; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialFile {
    pub base_color: [f32; 4],
    pub diffuse: f32,
    pub specular: f32,
    pub blinn_phong: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<String>,
    #[serde(default)]
    pub emissive: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GlowFile {
    pub center: [f32; 3],
    pub radius: f32,
    pub color: [f32; 4],
    pub strength: f32,
}

pub struct SceneSaver;

impl SceneSaver {
    pub fn save_new(
        scene: &Scene,
        name: impl Into<String>,
        path: impl AsRef<Path>,
    ) -> Result<(), SceneFileError> {
        let path = path.as_ref();
        if path.exists() {
            return Err(SceneFileError::AlreadyExists(path.to_path_buf()));
        }
        Self::save(scene, name, path)
    }

    pub fn save(
        scene: &Scene,
        name: impl Into<String>,
        path: impl AsRef<Path>,
    ) -> Result<(), SceneFileError> {
        let path = path.as_ref();
        let mut file = Self::to_file(scene, name)?;
        let scene_directory = path.parent().unwrap_or_else(|| Path::new("."));
        if !scene_directory.as_os_str().is_empty() {
            fs::create_dir_all(scene_directory)?;
        }
        file.package_assets(scene_directory)?;
        file.validate()?;
        let json = serde_json::to_string_pretty(&file)?;
        let mut temporary = tempfile::NamedTempFile::new_in(scene_directory)?;
        temporary.write_all(format!("{json}\n").as_bytes())?;
        temporary.as_file_mut().sync_all()?;
        temporary
            .persist(path)
            .map_err(|error| SceneFileError::Io(error.error))?;
        Ok(())
    }

    pub fn to_file(scene: &Scene, name: impl Into<String>) -> Result<SceneFile, SceneFileError> {
        let textures = scene
            .textures
            .iter()
            .map(|(id, texture)| {
                let path = texture.get_source_path().ok_or_else(|| {
                    SceneFileError::Invalid(format!("texture {} has no source path", id.index()))
                })?;
                Ok(TextureFile {
                    id: texture_id(id),
                    path: path.to_path_buf(),
                })
            })
            .collect::<Result<Vec<_>, SceneFileError>>()?;

        let objects = scene
            .scene_objects
            .iter()
            .enumerate()
            .map(|(index, shape)| Self::object_to_file(index, shape.as_ref()))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(SceneFile {
            format: SCENE_FILE_FORMAT.to_string(),
            version: SCENE_FILE_VERSION,
            name: name.into(),
            render: RenderFile {
                width: scene.film.get_width(),
                height: scene.film.get_height(),
                sky_color: color_to_array(scene.sky_color),
            },
            textures,
            ambient_light: AmbientLightFile {
                color: color_to_array(scene.ambient_light.get_base_color()),
                intensity: scene.ambient_light.get_intensity(),
            },
            lights: scene
                .scene_lights
                .iter()
                .enumerate()
                .map(|(index, light)| PointLightFile {
                    id: format!("light-{}", index + 1),
                    position: light.get_position().to_array(),
                    color: color_to_array(light.get_base_color()),
                    intensity: light.get_intensity(),
                })
                .collect(),
            cameras: scene
                .cameras
                .iter()
                .enumerate()
                .map(|(index, camera)| camera_to_file(camera, format!("camera-{}", index + 1)))
                .collect(),
            preview_camera: camera_to_file(&scene.preview_cam, "preview-camera".to_string()),
            objects,
            glows: scene
                .glows
                .iter()
                .map(|glow| GlowFile {
                    center: glow.center.to_array(),
                    radius: glow.radius,
                    color: color_to_array(glow.color),
                    strength: glow.strength,
                })
                .collect(),
        })
    }

    fn object_to_file(index: usize, shape: &dyn Shape) -> Result<ObjectFile, SceneFileError> {
        let geometry = if shape.as_any().is::<Sphere>() {
            GeometryFile::Sphere
        } else if shape.as_any().is::<Plane>() {
            GeometryFile::Plane
        } else if let Some(mesh) = shape.as_any().downcast_ref::<PolyMesh>() {
            let source = match mesh.get_source_path() {
                Some(path) => MeshSourceFile::External {
                    path: path.to_path_buf(),
                },
                None => MeshSourceFile::Embedded {
                    vertices: mesh
                        .get_vertices()
                        .iter()
                        .map(|value| value.to_array())
                        .collect(),
                    normals: mesh
                        .get_vertex_normals()
                        .iter()
                        .map(|value| value.to_array())
                        .collect(),
                    triangles: mesh.get_triangle_indices().to_vec(),
                },
            };
            GeometryFile::Mesh { source }
        } else {
            return Err(SceneFileError::UnsupportedShape);
        };

        let transform = shape.get_transform();
        let material = shape.get_mat();

        let translation = match shape.as_any().downcast_ref::<PolyMesh>() {
            Some(mesh) if mesh.get_source_path().is_some() => mesh.source_frame_translation(),
            _ => transform.get_translation(),
        };

        Ok(ObjectFile {
            id: format!("object-{}", index + 1),
            geometry,
            transform: TransformFile {
                translation: translation.to_array(),
                rotation_xyzw: transform.get_rotation().to_array(),
                scale: transform.get_scale().to_array(),
            },
            material: MaterialFile {
                base_color: color_to_array(material.get_color()),
                diffuse: material.get_diffuse(),
                specular: material.get_specular(),
                blinn_phong: material.get_phong(),
                texture: material.get_texture().map(texture_id),
                emissive: material.is_emissive(),
            },
        })
    }
}

pub struct SceneLoader;

impl SceneLoader {
    pub fn load(path: impl AsRef<Path>) -> Result<Scene, SceneFileError> {
        let path = path.as_ref();
        let json = fs::read_to_string(path)?;
        let file: SceneFile = serde_json::from_str(&json)?;
        Self::from_file(file, path.parent().unwrap_or_else(|| Path::new(".")))
    }

    pub fn read_file(path: impl AsRef<Path>) -> Result<SceneFile, SceneFileError> {
        let json = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&json)?)
    }

    pub fn from_file(
        file: SceneFile,
        asset_base: impl AsRef<Path>,
    ) -> Result<Scene, SceneFileError> {
        file.validate()?;
        let asset_base = asset_base.as_ref();

        let mut textures = TextureStore::default();
        let mut texture_ids = HashMap::new();
        for texture in &file.textures {
            let path = resolve_asset(asset_base, &texture.path);
            let loaded = Texture::load(&path).map_err(|error| SceneFileError::Asset {
                path: path.clone(),
                message: error.to_string(),
            })?;
            texture_ids.insert(texture.id.clone(), textures.add(loaded));
        }

        let mut objects: Vec<Box<dyn Shape>> = Vec::with_capacity(file.objects.len());
        for object in &file.objects {
            let transform = object.transform.to_runtime(); //get the object's actual transform (file --> runtime)
            //make sure to set each transform's position, meshes get special treatment because of offset
            let mut shape: Box<dyn Shape> = match &object.geometry {
                GeometryFile::Sphere => {
                    let mut sphere = Sphere::new_default();
                    sphere.set_transform(transform);
                    Box::new(sphere) 
                }
                GeometryFile::Plane => {
                    let mut plane = Plane::new_default();
                    plane.set_transform(transform);
                    Box::new(plane)
                }
                GeometryFile::Mesh { source } => match source {
                    //if mesh comes from path
                    MeshSourceFile::External { path } => {
                        let path = resolve_asset(asset_base, path);
                        let mut mesh = ObjLoader::load_model(&path).map_err(|error| 
                            SceneFileError::Asset {
                            path: path.clone(),
                            message: error.to_string(),
                        })?;
                        mesh.set_source_frame_transform(transform);
                        Box::new(mesh)
                    }
                    //if mesh comes internally
                    MeshSourceFile::Embedded {
                        vertices,
                        normals,
                        triangles,
                    } => {
                        let mut mesh = PolyMesh::new_with_normals(
                            Transform::new(Vec3::ZERO),
                            Material::new_default(),
                            vertices.iter().copied().map(Vec3::from_array).collect(),
                            triangles.clone(),
                            normals.iter().copied().map(Vec3::from_array).collect(),
                        );
                        mesh.set_source_frame_transform(transform);
                        Box::new(mesh)
                    }
                },
            };

            //shape.set_transform(object.transform.to_runtime()); //manual set here caused bug with mesh positions
            shape.set_mat(object.material.to_runtime(&texture_ids)?);
            objects.push(shape);
        }

        let cameras = file.cameras.iter().map(CameraFile::to_runtime).collect();
        Ok(Scene {
            ambient_light: Light::new_global(
                file.ambient_light.intensity,
                color_from_array(file.ambient_light.color),
            ),
            scene_lights: file
                .lights
                .iter()
                .map(|light| {
                    Light::new(
                        Vec3::from_array(light.position),
                        light.intensity,
                        color_from_array(light.color),
                    )
                })
                .collect(),
            scene_objects: objects,
            sky_color: color_from_array(file.render.sky_color),
            cameras,
            preview_cam: file.preview_camera.to_runtime(),
            film: Film::new(file.render.width, file.render.height),
            textures,
            glows: file
                .glows
                .iter()
                .map(|glow| Glow {
                    center: Vec3::from_array(glow.center),
                    radius: glow.radius,
                    color: color_from_array(glow.color),
                    strength: glow.strength,
                })
                .collect(),
        })
    }
}

impl SceneFile {
    pub fn validate(&self) -> Result<(), SceneFileError> {
        if self.format != SCENE_FILE_FORMAT {
            return Err(SceneFileError::Invalid(format!(
                "expected format '{SCENE_FILE_FORMAT}', found '{}'",
                self.format
            )));
        }
        if self.version != SCENE_FILE_VERSION {
            return Err(SceneFileError::Invalid(format!(
                "unsupported version {}; expected {SCENE_FILE_VERSION}",
                self.version
            )));
        }
        if self.render.width == 0 || self.render.height == 0 {
            return Err(SceneFileError::Invalid(
                "render dimensions must be non-zero".into(),
            ));
        }
        validate_color("render.sky_color", self.render.sky_color)?;
        validate_light(
            "ambient_light",
            self.ambient_light.intensity,
            self.ambient_light.color,
        )?;

        let mut texture_ids = HashSet::new();
        for texture in &self.textures {
            if texture.id.trim().is_empty() || !texture_ids.insert(texture.id.as_str()) {
                return Err(SceneFileError::Invalid(format!(
                    "texture ID '{}' is empty or duplicated",
                    texture.id
                )));
            }
            if texture.path.as_os_str().is_empty() {
                return Err(SceneFileError::Invalid(format!(
                    "texture '{}' has an empty path",
                    texture.id
                )));
            }
        }

        validate_unique_ids(
            "camera",
            self.cameras.iter().map(|camera| camera.id.as_str()),
        )?;
        if self.cameras.is_empty() {
            return Err(SceneFileError::Invalid(
                "scene must contain at least one camera".into(),
            ));
        }
        for camera in &self.cameras {
            camera.validate()?;
        }
        self.preview_camera.validate()?;

        validate_unique_ids("light", self.lights.iter().map(|light| light.id.as_str()))?;
        for light in &self.lights {
            validate_vec3("light.position", light.position)?;
            validate_light("light", light.intensity, light.color)?;
        }

        validate_unique_ids(
            "object",
            self.objects.iter().map(|object| object.id.as_str()),
        )?;
        for object in &self.objects {
            object.transform.validate()?;
            object.material.validate(&texture_ids)?;
            if let GeometryFile::Mesh {
                source:
                    MeshSourceFile::Embedded {
                        vertices,
                        normals,
                        triangles,
                    },
            } = &object.geometry
            {
                if vertices.len() != normals.len() {
                    return Err(SceneFileError::Invalid(format!(
                        "object '{}' has {} vertices but {} normals",
                        object.id,
                        vertices.len(),
                        normals.len()
                    )));
                }
                for triangle in triangles {
                    if triangle.iter().any(|&index| index >= vertices.len()) {
                        return Err(SceneFileError::Invalid(format!(
                            "object '{}' contains an out-of-range triangle index",
                            object.id
                        )));
                    }
                }
            }
        }

        for glow in &self.glows {
            validate_vec3("glow.center", glow.center)?;
            validate_color("glow.color", glow.color)?;
            if !glow.radius.is_finite() || glow.radius < 0.0 || !glow.strength.is_finite() {
                return Err(SceneFileError::Invalid(
                    "glow radius and strength must be finite, and radius cannot be negative".into(),
                ));
            }
        }
        Ok(())
    }

    fn package_assets(&mut self, scene_directory: &Path) -> Result<(), SceneFileError> {
        for texture in &mut self.textures {
            texture.path =
                copy_packaged_asset(&texture.path, scene_directory, "textures", &texture.id)?;
        }
        for object in &mut self.objects {
            if let GeometryFile::Mesh {
                source: MeshSourceFile::External { path },
            } = &mut object.geometry
            {
                *path = copy_packaged_mesh(path, scene_directory, &object.id)?;
            }
        }
        Ok(())
    }
}

impl TransformFile {
    fn validate(&self) -> Result<(), SceneFileError> {
        validate_vec3("transform.translation", self.translation)?;
        validate_vec3("transform.scale", self.scale)?;
        if self.scale.iter().any(|value| *value <= 0.0) {
            return Err(SceneFileError::Invalid(
                "transform scale components must be greater than zero".into(),
            ));
        }
        if self.rotation_xyzw.iter().any(|value| !value.is_finite()) {
            return Err(SceneFileError::Invalid(
                "transform rotation must be finite".into(),
            ));
        }
        let rotation = Quat::from_array(self.rotation_xyzw);
        if rotation.length_squared() <= f32::EPSILON {
            return Err(SceneFileError::Invalid(
                "transform rotation quaternion cannot be zero".into(),
            ));
        }
        Ok(())
    }

    fn to_runtime(&self) -> Transform {
        Transform::with_all_transform(
            Vec3::from_array(self.translation),
            Vec3::from_array(self.scale),
            Quat::from_array(self.rotation_xyzw).normalize(),
        )
    }
}

impl MaterialFile {
    fn validate(&self, texture_ids: &HashSet<&str>) -> Result<(), SceneFileError> {
        validate_color("material.base_color", self.base_color)?;
        if !self.diffuse.is_finite()
            || !(0.0..=1.0).contains(&self.diffuse)
            || !self.specular.is_finite()
            || !(0.0..=1.0).contains(&self.specular)
            || !self.blinn_phong.is_finite()
            || self.blinn_phong < 0.0
        {
            return Err(SceneFileError::Invalid(
                "material coefficients are outside their supported ranges".into(),
            ));
        }
        if let Some(texture) = &self.texture {
            if !texture_ids.contains(texture.as_str()) {
                return Err(SceneFileError::Invalid(format!(
                    "material references unknown texture '{texture}'"
                )));
            }
        }
        Ok(())
    }

    fn to_runtime(
        &self,
        textures: &HashMap<String, TextureId>,
    ) -> Result<Material, SceneFileError> {
        let base = color_from_array(self.base_color);
        let mut material = match &self.texture {
            Some(texture) => Material::with_texture(
                base,
                self.diffuse,
                self.specular,
                self.blinn_phong,
                *textures.get(texture).ok_or_else(|| {
                    SceneFileError::Invalid(format!("unknown texture '{texture}'"))
                })?,
            ),
            None => Material::new(base, self.diffuse, self.specular, self.blinn_phong),
        };
        if self.emissive {
            material = material.emissive();
        }
        Ok(material)
    }
}

impl CameraFile {
    fn validate(&self) -> Result<(), SceneFileError> {
        validate_vec3("camera.position", self.position)?;
        validate_vec3("camera.target", self.target)?;
        if Vec3::from_array(self.position).abs_diff_eq(Vec3::from_array(self.target), 1e-8) {
            return Err(SceneFileError::Invalid(format!(
                "camera '{}' position and target cannot be equal",
                self.id
            )));
        }
        if !self.aspect_ratio.is_finite()
            || self.aspect_ratio <= 0.0
            || !self.vertical_fov_degrees.is_finite()
            || !(0.0..180.0).contains(&self.vertical_fov_degrees)
            || !self.viewplane_distance.is_finite()
            || self.viewplane_distance <= 0.0
        {
            return Err(SceneFileError::Invalid(format!(
                "camera '{}' has invalid projection values",
                self.id
            )));
        }
        Ok(())
    }

    fn to_runtime(&self) -> Camera {
        Camera::new(
            Vec3::from_array(self.position),
            Vec3::from_array(self.target),
            self.aspect_ratio,
            self.vertical_fov_degrees,
            self.viewplane_distance,
        )
    }
}

fn camera_to_file(camera: &Camera, id: String) -> CameraFile {
    CameraFile {
        id,
        position: camera.get_position().to_array(),
        target: camera.get_target_position().to_array(),
        aspect_ratio: camera.get_aspect(),
        vertical_fov_degrees: camera.get_fov(),
        viewplane_distance: camera.get_viewplane_distance(),
    }
}

fn validate_unique_ids<'a>(
    kind: &str,
    ids: impl Iterator<Item = &'a str>,
) -> Result<(), SceneFileError> {
    let mut seen = HashSet::new();
    for id in ids {
        if id.trim().is_empty() || !seen.insert(id) {
            return Err(SceneFileError::Invalid(format!(
                "{kind} ID '{id}' is empty or duplicated"
            )));
        }
    }
    Ok(())
}

fn validate_light(name: &str, intensity: f32, color: [f32; 4]) -> Result<(), SceneFileError> {
    validate_color(name, color)?;
    if !intensity.is_finite() || intensity < 0.0 {
        return Err(SceneFileError::Invalid(format!(
            "{name} intensity must be finite and non-negative"
        )));
    }
    Ok(())
}

fn validate_vec3(name: &str, values: [f32; 3]) -> Result<(), SceneFileError> {
    if values.iter().any(|value| !value.is_finite()) {
        return Err(SceneFileError::Invalid(format!("{name} must be finite")));
    }
    Ok(())
}

fn validate_color(name: &str, values: [f32; 4]) -> Result<(), SceneFileError> {
    if values.iter().any(|value| !value.is_finite()) {
        return Err(SceneFileError::Invalid(format!("{name} must be finite")));
    }
    Ok(())
}

fn texture_id(id: TextureId) -> String {
    format!("texture-{}", id.index() + 1)
}

fn color_to_array(color: Color) -> [f32; 4] {
    [color.r, color.g, color.b, color.opacity]
}

fn color_from_array(color: [f32; 4]) -> Color {
    Color::new_with_opacity(color[0], color[1], color[2], color[3])
}

fn resolve_asset(base: &Path, path: &Path) -> PathBuf {
    let resolved = if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    };
    resolved.canonicalize().unwrap_or(resolved)
}

fn copy_packaged_asset(
    path: &Path,
    scene_directory: &Path,
    category: &str,
    owner_id: &str,
) -> Result<PathBuf, SceneFileError> {
    let current_directory = std::env::current_dir()?;
    let source = if path.is_absolute() {
        path.to_path_buf()
    } else {
        current_directory.join(path)
    };
    let bytes = fs::read(&source).map_err(|error| SceneFileError::Asset {
        path: source.clone(),
        message: error.to_string(),
    })?;
    let filename = source.file_name().ok_or_else(|| {
        SceneFileError::Invalid(format!(
            "asset path '{}' has no file name",
            source.display()
        ))
    })?;
    let hash = fnv1a64(&bytes);
    let packaged_filename = format!(
        "{}-{hash:016x}-{}",
        sanitize_filename_component(owner_id),
        filename.to_string_lossy()
    );
    let relative = PathBuf::from("assets")
        .join(category)
        .join(packaged_filename);
    let destination = scene_directory.join(&relative);

    let destination_is_source = destination
        .canonicalize()
        .ok()
        .zip(source.canonicalize().ok())
        .is_some_and(|(destination, source)| destination == source);
    if !destination_is_source {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        if fs::read(&destination).ok().as_deref() != Some(bytes.as_slice()) {
            fs::write(&destination, bytes)?;
        }
    }
    Ok(relative)
}

fn copy_packaged_mesh(
    path: &Path,
    scene_directory: &Path,
    owner_id: &str,
) -> Result<PathBuf, SceneFileError> {
    let source = absolute_source_path(path)?;
    let source_bytes = read_required_asset(&source)?;
    let source_text = String::from_utf8(source_bytes.clone()).map_err(|error| {
        SceneFileError::Invalid(format!(
            "OBJ asset '{}' is not UTF-8 text: {error}",
            source.display()
        ))
    })?;
    let filename = source.file_name().ok_or_else(|| {
        SceneFileError::Invalid(format!("asset path '{}' has no file name", source.display()))
    })?;
    let package_directory = PathBuf::from("assets").join("models").join(format!(
        "{}-{:016x}",
        sanitize_filename_component(owner_id),
        fnv1a64(&source_bytes)
    ));
    let destination_directory = scene_directory.join(&package_directory);
    fs::create_dir_all(&destination_directory)?;

    let source_parent = source.parent().unwrap_or_else(|| Path::new("."));
    let mut rewritten_obj = String::with_capacity(source_text.len());
    for line in source_text.lines() {
        let trimmed = line.trim_start();
        if let Some(references) = trimmed.strip_prefix("mtllib ") {
            let mut packaged_names = Vec::new();
            for reference in resolve_reference_list(source_parent, references) {
                let source_mtl = source_parent.join(&reference);
                packaged_names.push(package_mtl(&source_mtl, &destination_directory)?);
            }
            rewritten_obj.push_str("mtllib ");
            rewritten_obj.push_str(&packaged_names.join(" "));
        } else {
            rewritten_obj.push_str(line);
        }
        rewritten_obj.push('\n');
    }

    let destination = destination_directory.join(filename);
    write_if_changed(&destination, rewritten_obj.as_bytes())?;
    Ok(package_directory.join(filename))
}

fn package_mtl(source: &Path, destination_directory: &Path) -> Result<String, SceneFileError> {
    let source_bytes = read_required_asset(source)?;
    let source_text = String::from_utf8(source_bytes.clone()).map_err(|error| {
        SceneFileError::Invalid(format!(
            "MTL asset '{}' is not UTF-8 text: {error}",
            source.display()
        ))
    })?;
    let filename = source.file_name().ok_or_else(|| {
        SceneFileError::Invalid(format!("asset path '{}' has no file name", source.display()))
    })?;
    let packaged_name = format!(
        "mtl-{:016x}-{}",
        fnv1a64(&source_bytes),
        filename.to_string_lossy()
    );
    let source_parent = source.parent().unwrap_or_else(|| Path::new("."));
    let texture_directory = destination_directory.join("textures");
    let mut rewritten_mtl = String::with_capacity(source_text.len());

    for line in source_text.lines() {
        let trimmed = line.trim_start();
        let keyword = trimmed.split_whitespace().next().unwrap_or_default();
        if is_mtl_texture_keyword(keyword) {
            let reference = trimmed
                .split_whitespace()
                .last()
                .ok_or_else(|| SceneFileError::Invalid(format!("empty {keyword} entry")))?;
            let source_texture = source_parent.join(reference.trim_matches('"'));
            let texture_bytes = read_required_asset(&source_texture)?;
            let texture_name = source_texture.file_name().ok_or_else(|| {
                SceneFileError::Invalid(format!(
                    "texture path '{}' has no file name",
                    source_texture.display()
                ))
            })?;
            let packaged_texture = format!(
                "{:016x}-{}",
                fnv1a64(&texture_bytes),
                texture_name.to_string_lossy()
            );
            fs::create_dir_all(&texture_directory)?;
            write_if_changed(&texture_directory.join(&packaged_texture), &texture_bytes)?;

            let prefix_length = line.rfind(reference).unwrap_or(line.len());
            rewritten_mtl.push_str(&line[..prefix_length]);
            rewritten_mtl.push_str("textures/");
            rewritten_mtl.push_str(&packaged_texture);
            rewritten_mtl.push_str(&line[prefix_length.saturating_add(reference.len())..]);
        } else {
            rewritten_mtl.push_str(line);
        }
        rewritten_mtl.push('\n');
    }

    write_if_changed(
        &destination_directory.join(&packaged_name),
        rewritten_mtl.as_bytes(),
    )?;
    Ok(packaged_name)
}

fn resolve_reference_list(source_directory: &Path, references: &str) -> Vec<String> {
    let references = references.trim();
    if source_directory.join(references.trim_matches('"')).is_file() {
        vec![references.trim_matches('"').to_string()]
    } else {
        references
            .split_whitespace()
            .map(|reference| reference.trim_matches('"').to_string())
            .collect()
    }
}

fn is_mtl_texture_keyword(keyword: &str) -> bool {
    matches!(
        keyword.to_ascii_lowercase().as_str(),
        "map_ka"
            | "map_kd"
            | "map_ks"
            | "map_ke"
            | "map_ns"
            | "map_d"
            | "map_bump"
            | "bump"
            | "disp"
            | "decal"
            | "refl"
    )
}

fn absolute_source_path(path: &Path) -> Result<PathBuf, SceneFileError> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        Ok(std::env::current_dir()?.join(path))
    }
}

fn read_required_asset(path: &Path) -> Result<Vec<u8>, SceneFileError> {
    fs::read(path).map_err(|error| SceneFileError::Asset {
        path: path.to_path_buf(),
        message: error.to_string(),
    })
}

fn write_if_changed(path: &Path, bytes: &[u8]) -> Result<(), SceneFileError> {
    if fs::read(path).ok().as_deref() != Some(bytes) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, bytes)?;
    }
    Ok(())
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn sanitize_filename_component(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn assert_vec3_close(actual: Vec3, expected: Vec3) {
        assert!(
            actual.abs_diff_eq(expected, 1e-5),
            "expected {expected:?}, got {actual:?}"
        );
    }

    #[test]
    fn round_trip_preserves_transforms_materials_cameras_and_lights() {
        let mut sphere = Sphere::new(
            Vec3::ZERO,
            1.0,
            Material::new(Color::white(), 0.4, 0.7, 32.0),
        );
        sphere.set_transform(Transform::with_all_transform(
            Vec3::new(3.0, -2.0, 8.0),
            Vec3::new(2.0, 1.5, 0.5),
            Quat::from_rotation_y(0.75),
        ));
        let film = Film::new(640, 360);
        let camera = Camera::new(
            Vec3::new(1.0, 2.0, 6.0),
            Vec3::ZERO,
            film.aspect(),
            55.0,
            1.5,
        );
        let scene = Scene::new(
            Light::new_global(0.2, Color::white()),
            vec![Light::new(
                Vec3::new(4.0, 5.0, 6.0),
                0.8,
                Color::new(1.0, 0.8, 0.6),
            )],
            vec![Box::new(sphere)],
            Color::new(0.1, 0.2, 0.3),
            vec![camera],
            camera,
            film,
        );

        let directory = tempdir().unwrap();
        let path = directory.path().join("round-trip.scene.json");
        SceneSaver::save(&scene, "Round Trip", &path).unwrap();
        let loaded = SceneLoader::load(&path).unwrap();

        assert_eq!(loaded.film.get_width(), 640);
        assert_eq!(loaded.film.get_height(), 360);
        assert_eq!(loaded.scene_objects.len(), 1);
        let transform = loaded.scene_objects[0].get_transform();
        assert_vec3_close(transform.get_translation(), Vec3::new(3.0, -2.0, 8.0));
        assert_vec3_close(transform.get_scale(), Vec3::new(2.0, 1.5, 0.5));
        assert!(
            transform
                .get_rotation()
                .abs_diff_eq(Quat::from_rotation_y(0.75), 1e-5)
        );
        assert_eq!(loaded.scene_objects[0].get_mat().get_phong(), 32.0);
        assert_eq!(loaded.scene_lights[0].get_intensity(), 0.8);
        assert_eq!(loaded.cameras[0].get_fov(), 55.0);
    }

    #[test]
    fn multiple_transform_edits_save_as_one_final_trs_value() {
        let mut sphere = Sphere::new_default();
        sphere.translate(Vec3::new(1.0, 0.0, 0.0));
        sphere.translate(Vec3::new(0.0, 2.0, -3.0));
        sphere.rotate(Quat::from_rotation_x(0.25));
        sphere.rotate(Quat::from_rotation_y(0.5));
        sphere.scale(Vec3::new(2.0, 3.0, 4.0));
        sphere.scale(Vec3::new(0.5, 2.0, 0.25));

        let film = Film::new(16, 9);
        let camera = Camera::new(
            Vec3::new(0.0, 0.0, 5.0),
            Vec3::ZERO,
            film.aspect(),
            60.0,
            1.0,
        );
        let scene = Scene::new_no_ambient(
            vec![],
            vec![Box::new(sphere)],
            Color::black(),
            vec![camera],
            camera,
            film,
        );

        let file = SceneSaver::to_file(&scene, "Final TRS").unwrap();
        assert_eq!(file.objects[0].transform.translation, [1.0, 2.0, -3.0]);
        assert_eq!(file.objects[0].transform.scale, [1.0, 6.0, 1.0]);
        assert!(
            serde_json::to_value(&file.objects[0])
                .unwrap()
                .get("operations")
                .is_none()
        );

        let loaded = SceneLoader::from_file(file, ".").unwrap();
        let actual = loaded.scene_objects[0].get_transform();
        let expected = scene.scene_objects[0].get_transform();
        assert!(
            actual
                .get_matrix()
                .abs_diff_eq(*expected.get_matrix(), 1e-5)
        );
    }

    #[test]
    fn procedural_mesh_round_trip_embeds_geometry() {
        let mesh = PolyMesh::new_with_triangles(
            Transform::new(Vec3::new(2.0, 0.0, 0.0)),
            Material::new(Color::white(), 1.0, 0.0, 1.0),
            vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            vec![[0, 1, 2]],
        );
        let film = Film::new(16, 9);
        let camera = Camera::new(
            Vec3::new(0.0, 0.0, 5.0),
            Vec3::ZERO,
            film.aspect(),
            60.0,
            1.0,
        );
        let scene = Scene::new_no_ambient(
            vec![],
            vec![Box::new(mesh)],
            Color::black(),
            vec![camera],
            camera,
            film,
        );

        let file = SceneSaver::to_file(&scene, "Embedded").unwrap();
        let GeometryFile::Mesh {
            source:
                MeshSourceFile::Embedded {
                    vertices,
                    triangles,
                    ..
                },
        } = &file.objects[0].geometry
        else {
            panic!("expected embedded mesh");
        };
        assert_eq!(vertices.len(), 3);
        assert_eq!(triangles, &vec![[0, 1, 2]]);
        let loaded = SceneLoader::from_file(file, ".").unwrap();
        assert!(loaded.scene_objects[0].as_any().is::<PolyMesh>());
    }

    #[test]
    fn rejects_unknown_texture_reference() {
        let scene = Scene::new_main1();
        let mut file = SceneSaver::to_file(&scene, "Invalid").unwrap();
        file.objects[0].material.texture = Some("missing".into());
        let error = SceneLoader::from_file(file, ".")
            .err()
            .expect("scene should be rejected");
        assert!(error.to_string().contains("unknown texture"));
    }

    #[test]
    fn rejects_zero_scale() {
        let scene = Scene::new_main1();
        let mut file = SceneSaver::to_file(&scene, "Invalid").unwrap();
        file.objects[0].transform.scale[0] = 0.0;
        let error = SceneLoader::from_file(file, ".")
            .err()
            .expect("scene should be rejected");
        assert!(error.to_string().contains("scale components"));
    }

    #[test]
    fn reports_missing_external_asset() {
        let scene = Scene::mesh_test();
        let mut file = SceneSaver::to_file(&scene, "Missing").unwrap();
        let GeometryFile::Mesh {
            source: MeshSourceFile::External { path },
        } = &mut file.objects[0].geometry
        else {
            panic!("expected external mesh");
        };
        *path = PathBuf::from("does-not-exist.obj");
        let error = SceneLoader::from_file(file, ".")
            .err()
            .expect("asset should be missing");
        assert!(error.to_string().contains("does-not-exist.obj"));
    }

    #[test]
    fn malformed_json_is_reported() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("broken.scene.json");
        fs::write(&path, "{ this is not json }").unwrap();
        let error = SceneLoader::load(path)
            .err()
            .expect("JSON should be rejected");
        assert!(matches!(error, SceneFileError::Json(_)));
    }

    #[test]
    fn portable_package_still_loads_after_moving_the_folder() {
        let directory = tempdir().unwrap();
        let package_directory = directory.path().join("original-package");
        let path = package_directory.join("portable.scene.json");
        let scene = Scene::mesh_vase();
        SceneSaver::save(&scene, "External", &path).unwrap();

        let file = SceneLoader::read_file(&path).unwrap();
        let GeometryFile::Mesh {
            source: MeshSourceFile::External { path: mesh_path },
        } = &file.objects[0].geometry
        else {
            panic!("expected external mesh");
        };
        assert!(mesh_path.is_relative());
        assert!(mesh_path.starts_with("assets/models"));
        assert!(package_directory.join(mesh_path).is_file());
        let mesh_directory = package_directory
            .join(mesh_path)
            .parent()
            .unwrap()
            .to_path_buf();
        assert!(fs::read_dir(mesh_directory)
            .unwrap()
            .filter_map(Result::ok)
            .any(|entry| entry.path().extension().is_some_and(|extension| extension == "mtl")));

        let moved_directory = directory.path().join("moved-package");
        fs::rename(package_directory, &moved_directory).unwrap();
        let loaded = SceneLoader::load(moved_directory.join("portable.scene.json")).unwrap();
        assert!(loaded.scene_objects[0].as_any().is::<PolyMesh>());
    }

    #[test]
    fn save_fails_when_an_obj_material_library_is_missing() {
        let directory = tempdir().unwrap();
        let obj = directory.path().join("missing-sidecar.obj");
        fs::write(
            &obj,
            "mtllib missing.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n",
        )
        .unwrap();
        let scene = scene_from_obj(&obj);

        let error = SceneSaver::save(
            &scene,
            "Missing sidecar",
            directory.path().join("package/scene.scene.json"),
        )
        .err()
        .expect("save should reject a missing MTL");
        assert!(error.to_string().contains("missing.mtl"));
    }

    #[test]
    fn save_fails_when_an_mtl_texture_is_missing() {
        let directory = tempdir().unwrap();
        let obj = directory.path().join("missing-texture.obj");
        let mtl = directory.path().join("material.mtl");
        fs::write(
            &obj,
            "mtllib material.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n",
        )
        .unwrap();
        fs::write(&mtl, "newmtl Material\nmap_Kd missing.png\n").unwrap();
        let scene = scene_from_obj(&obj);

        let error = SceneSaver::save(
            &scene,
            "Missing texture",
            directory.path().join("package/scene.scene.json"),
        )
        .err()
        .expect("save should reject a missing texture");
        assert!(error.to_string().contains("missing.png"));
    }

    #[test]
    fn save_new_refuses_to_overwrite_an_existing_scene() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("existing.scene.json");
        let scene = Scene::new_main1();
        SceneSaver::save(&scene, "Original", &path).unwrap();
        let original = fs::read(&path).unwrap();

        let error = SceneSaver::save_new(&scene, "Replacement", &path)
            .err()
            .expect("save_new should require overwrite confirmation");
        assert!(matches!(error, SceneFileError::AlreadyExists(_)));
        assert_eq!(fs::read(path).unwrap(), original);
    }

    fn scene_from_obj(path: &Path) -> Scene {
        let mesh = ObjLoader::load_model(path).unwrap();
        let film = Film::new(16, 9);
        let camera = Camera::new(
            Vec3::new(0.0, 0.0, 5.0),
            Vec3::ZERO,
            film.aspect(),
            60.0,
            1.0,
        );
        Scene::new_no_ambient(
            vec![],
            vec![Box::new(mesh)],
            Color::black(),
            vec![camera],
            camera,
            film,
        )
    }
}
