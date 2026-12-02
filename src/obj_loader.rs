use std::{
    collections::HashMap,
    error::Error,
    fmt,
    fs,
    path::{Path, PathBuf},
};

use glam::Vec3;

use crate::{material::Material, poly_mesh::PolyMesh, shape::Transform};

#[derive(Debug)]
pub enum ObjLoadError {
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    Parse {
        path: PathBuf,
        line: usize,
        message: String,
    },
}

impl ObjLoadError {
    fn parse(path: &Path, line: usize, message: impl Into<String>) -> Self {
        Self::Parse {
            path: path.to_path_buf(),
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for ObjLoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(formatter, "failed to read OBJ '{}': {source}", path.display())
            }
            Self::Parse {
                path,
                line,
                message,
            } => write!(
                formatter,
                "invalid OBJ '{}' at line {line}: {message}",
                path.display()
            ),
        }
    }
}

impl Error for ObjLoadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Parse { .. } => None,
        }
    }
}

pub struct ObjLoader;

impl ObjLoader {
    pub fn load_model(path: &Path) -> Result<PolyMesh, ObjLoadError> {
        let contents = fs::read_to_string(path).map_err(|source| ObjLoadError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::parse(path, &contents)
    }

    fn parse(path: &Path, contents: &str) -> Result<PolyMesh, ObjLoadError> {
        let mut positions = Vec::new();
        let mut source_normals = Vec::new();
        let mut mesh_vertices = Vec::new();
        let mut mesh_normals = Vec::new();
        let mut generated_normal = Vec::new();
        let mut indices = Vec::new();
        let mut unique: HashMap<(usize, Option<usize>), usize> = HashMap::new();

        for (line_index, source_line) in contents.lines().enumerate() {
            let line_number = line_index + 1;
            let line = source_line.split('#').next().unwrap_or_default().trim();
            if line.is_empty() {
                continue;
            }
            let mut fields = line.split_whitespace();
            match fields.next() {
                Some("v") => positions.push(parse_vec3(path, line_number, fields)?),
                Some("vn") => source_normals.push(parse_vec3(path, line_number, fields)?),
                Some("f") => {
                    let tokens = fields.collect::<Vec<_>>();
                    if tokens.len() < 3 {
                        return Err(ObjLoadError::parse(
                            path,
                            line_number,
                            "a face must contain at least three vertices",
                        ));
                    }

                    let mut corners = Vec::with_capacity(tokens.len());
                    for token in tokens {
                        corners.push(parse_face_vertex(
                            path,
                            line_number,
                            token,
                            positions.len(),
                            source_normals.len(),
                        )?);
                    }

                    let mut corner_ids = Vec::with_capacity(corners.len());
                    for (position_index, normal_index) in corners {
                        let key = (position_index, normal_index);
                        let id = if let Some(&existing) = unique.get(&key) {
                            existing
                        } else {
                            let position = positions[position_index];
                            let normal = normal_index
                                .map(|index| source_normals[index])
                                .unwrap_or(Vec3::ZERO);
                            mesh_vertices.push(position);
                            mesh_normals.push(normal);
                            generated_normal.push(normal_index.is_none());
                            let id = mesh_vertices.len() - 1;
                            unique.insert(key, id);
                            id
                        };
                        corner_ids.push(id);
                    }

                    for index in 1..corner_ids.len() - 1 {
                        indices.push([corner_ids[0], corner_ids[index], corner_ids[index + 1]]);
                    }
                }
                _ => {}
            }
        }

        if positions.is_empty() {
            return Err(ObjLoadError::parse(path, 0, "the file contains no vertices"));
        }
        if indices.is_empty() {
            return Err(ObjLoadError::parse(
                path,
                0,
                "the file contains no renderable faces",
            ));
        }

        for &[a, b, c] in &indices {
            let face_normal =
                (mesh_vertices[b] - mesh_vertices[a]).cross(mesh_vertices[c] - mesh_vertices[a]);
            for vertex_index in [a, b, c] {
                if generated_normal[vertex_index] {
                    mesh_normals[vertex_index] += face_normal;
                }
            }
        }
        for normal in &mut mesh_normals {
            *normal = normal.normalize_or_zero();
        }

        let mut mesh = PolyMesh::new_with_normals(
            Transform::new(Vec3::ZERO),
            Material::new_default(),
            mesh_vertices,
            indices,
            mesh_normals,
        );
        mesh.set_source_path(path.to_path_buf());
        Ok(mesh)
    }
}

fn parse_vec3<'a>(
    path: &Path,
    line: usize,
    mut fields: impl Iterator<Item = &'a str>,
) -> Result<Vec3, ObjLoadError> {
    let mut component = |name: &str| -> Result<f32, ObjLoadError> {
        let value = fields
            .next()
            .ok_or_else(|| ObjLoadError::parse(path, line, format!("missing {name} component")))?
            .parse::<f32>()
            .map_err(|_| ObjLoadError::parse(path, line, format!("invalid {name} component")))?;
        if !value.is_finite() {
            return Err(ObjLoadError::parse(
                path,
                line,
                format!("{name} component must be finite"),
            ));
        }
        Ok(value)
    };
    Ok(Vec3::new(component("x")?, component("y")?, component("z")?))
}

fn parse_face_vertex(
    path: &Path,
    line: usize,
    token: &str,
    position_count: usize,
    normal_count: usize,
) -> Result<(usize, Option<usize>), ObjLoadError> {
    let mut parts = token.split('/');
    let position = resolve_index(
        path,
        line,
        parts.next().unwrap_or_default(),
        position_count,
        "vertex",
    )?;
    let _texture = parts.next();
    let normal = match parts.next() {
        Some(value) if !value.is_empty() => Some(resolve_index(
            path,
            line,
            value,
            normal_count,
            "normal",
        )?),
        _ => None,
    };
    if parts.next().is_some() {
        return Err(ObjLoadError::parse(
            path,
            line,
            format!("face entry '{token}' has too many index fields"),
        ));
    }
    Ok((position, normal))
}

fn resolve_index(
    path: &Path,
    line: usize,
    value: &str,
    count: usize,
    kind: &str,
) -> Result<usize, ObjLoadError> {
    let raw = value.parse::<i64>().map_err(|_| {
        ObjLoadError::parse(path, line, format!("invalid {kind} index '{value}'"))
    })?;
    let resolved = match raw.cmp(&0) {
        std::cmp::Ordering::Greater => raw - 1,
        std::cmp::Ordering::Less => count as i64 + raw,
        std::cmp::Ordering::Equal => {
            return Err(ObjLoadError::parse(
                path,
                line,
                format!("{kind} index 0 is invalid"),
            ));
        }
    };
    if resolved < 0 || resolved >= count as i64 {
        return Err(ObjLoadError::parse(
            path,
            line,
            format!("{kind} index {raw} is out of range for {count} entries"),
        ));
    }
    Ok(resolved as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_ngon_and_negative_indices() {
        let source = "\
v -1 0 -1
v 1 0 -1
v 1 0 1
v -1 0 1
f -4 -3 -2 -1
";
        let mesh = ObjLoader::parse(Path::new("quad.obj"), source).unwrap();
        assert_eq!(mesh.get_vertices().len(), 4);
        assert_eq!(mesh.get_triangle_indices().len(), 2);
        assert_eq!(mesh.get_source_path(), Some(Path::new("quad.obj")));
    }

    #[test]
    fn reports_line_for_malformed_vertex() {
        let error = ObjLoader::parse(Path::new("bad.obj"), "v 1 nope 3\n")
            .expect_err("invalid coordinates should fail");
        assert!(error.to_string().contains("line 1"));
        assert!(error.to_string().contains("invalid y"));
    }

    #[test]
    fn rejects_face_with_too_few_vertices() {
        let error = ObjLoader::parse(Path::new("bad.obj"), "v 0 0 0\nf 1 1\n")
            .expect_err("short faces should fail");
        assert!(error.to_string().contains("at least three"));
    }
}
