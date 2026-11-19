/*
Create a routine that parses data from .obj files into the polyMesh struct.
Wikipedia provides ready-enough documentation about Wavefront: https://en.wikipedia.org/wiki/Wavefront_.obj_file
Essentially, we want to:

    Read this value                   From this format                  Note:
    vertices                           v   x       y       z
    vertex normals                    vn   x       y       z            May need to normalize as they are not guaranteed unit vectors
    triangle indices                   f  v1      v2      v3            This only specifies the vertex index
    triangle indices + vertex normal   f  v1//vn1 v2//vn2 v3//vn3       This specifcies vertex index + vertex normal index

Wavefront provides more values such as ka, ks, and kd for shading but for now the triangles are just fine.
*/

use std::{collections::HashMap, error::Error, fs, path::Path};
use glam::Vec3;
use crate::{material::Material, poly_mesh::PolyMesh, shape::Transform};

pub struct ObjLoader {

}

impl ObjLoader {

    pub fn load_model(path: &Path) -> Result<PolyMesh, Box<dyn Error>> { //needs to be Result as path is likely to cause runtime error
        //Goal: call polyMesh.new_with_normals() which requires transform, material, vertices, indices, and vertices_normals
        // The latter 3 must be parsed from the .obj
        // .obj files will be called from a folder /models/example.obj which sits at root along with /src, /render, etc.
            //Default 2 arguments
        let transform = Transform::new(Vec3::ZERO);
        let material = Material::new_default();

            //TODO: parse last 3
        //vertices and vertices_normals hold the RAW lists exactly as they appear in the file
        let mut vertices: Vec<Vec3> = vec![];
        let mut indices: Vec<[usize; 3]> = [].to_vec(); //these index into mesh_vertices / mesh_normals below, not the raw lists
        let mut vertices_normals: Vec<Vec3> = vec![];

        //the file's v list and vn list are NOT guaranteed to line up (a cube has 8 v but 6 vn), so we rebuild
        //a pair of lists that are in sync: every unique (v, vn) combo used by a face becomes its own vertex
        let mut mesh_vertices: Vec<Vec3> = vec![];
        let mut mesh_normals: Vec<Vec3> = vec![];
        let mut unique: HashMap<(usize, Option<usize>), usize> = HashMap::new(); //(v, vn) -> index in mesh lists
        let mut generated: Vec<bool> = vec![]; //true if this mesh vertex had no vn in the file, so we generate one later

        //read the literal file itself
        let file_contents = fs::read_to_string(path)?; //this is why Result was needed

        //split by header: v, vn, f     and retrieve fields x y z
        for line in file_contents.lines() {
            let mut fields = line.split_whitespace();

            match fields.next() { //which header is this current line
                Some("v") => {  //fields are f32, f32, f32
                    let mut x: f32 = 0.0;
                    let mut y: f32 = 0.0;
                    let mut z: f32 = 0.0;
                    //retrieve the literal strings from the line, and then parse each
                    if let (Some(x_str), Some(y_str), Some(z_str)) = (fields.next(), fields.next(), fields.next()) {
                        x = x_str.parse().unwrap_or(0.0);
                        y = y_str.parse().unwrap_or(0.0);
                        z = z_str.parse().unwrap_or(0.0);
                    }
                    //create the vec3
                    let vertex: Vec3 = Vec3 {
                        x,
                        y,
                        z
                    };
                    //add to vertex list
                    vertices.push(vertex); 
                }
                Some("vn") => { //fields are f32, f32, f32
                    let mut x: f32 = 0.0;
                    let mut y: f32 = 0.0;
                    let mut z: f32 = 0.0;
                    //retrieve the literal strings from the line, and then parse each
                    if let (Some(x_str), Some(y_str), Some(z_str)) = (fields.next(), fields.next(), fields.next()) {
                        x = x_str.parse().unwrap_or(0.0);
                        y = y_str.parse().unwrap_or(0.0);
                        z = z_str.parse().unwrap_or(0.0);
                    }
                    //create the vec3
                    let vertex: Vec3 = Vec3 {
                        x,
                        y,
                        z
                    };
                    //add to vertex list
                    vertices_normals.push(vertex); 
                }
                Some("f") => { //fields can be v1, v1/vt1, v1//vn1, or v1/vt1/vn1 ==> we only care about v and vn (no texture mapping yet)
                    //retrieve every corner on the line: 3 for a triangle, 4+ for quads/ngons
                    let mut face: Vec<(usize, Option<usize>)> = vec![];
                    for token in fields {
                        match Self::parse_face_vertex(token) {
                            Some(corner) => face.push(corner),  //if helper actually returns
                            None => return Err(format!("bad face entry '{}'", token).into()),
                        }
                    }

                    //turn each corner into an index into the mesh lists, creating a new mesh vertex if this (v, vn) combo is new
                    let mut corner_ids: Vec<usize> = vec![];
                    for (v, vn) in face {
                        let id = match unique.get(&(v, vn)) {
                            Some(&existing) => existing, //already built this exact corner, reuse it
                            None => {
                                let position = *vertices.get(v).ok_or("face references a vertex that does not exist")?;
                                let normal = match vn {
                                    Some(n) => *vertices_normals.get(n).ok_or("face references a normal that does not exist")?,
                                    None => Vec3::ZERO, //placeholder, generated after the loop
                                };
                                mesh_vertices.push(position);
                                mesh_normals.push(normal);
                                generated.push(vn.is_none());
                                let new_id = mesh_vertices.len() - 1;
                                unique.insert((v, vn), new_id);
                                new_id
                            }
                        };
                        corner_ids.push(id);
                    }

                    //fan triangulation: (0,1,2), (0,2,3), (0,3,4), ... a triangle just produces (0,1,2)
                    for i in 1..corner_ids.len().saturating_sub(1) {
                        indices.push([corner_ids[0], corner_ids[i], corner_ids[i + 1]]);
                    }
                }
                _ => {} //default cause is ignored
            }
        }

        //some corners had no vn in the file, so build smooth normals for them by summing the normals of every face touching that vertex
        for tri in &indices {
            let [a, b, c] = *tri;
            //cross product length scales with triangle area, so bigger faces naturally count for more
            let face_normal = (mesh_vertices[b] - mesh_vertices[a]).cross(mesh_vertices[c] - mesh_vertices[a]);
            for &i in tri {
                if generated[i] {
                    mesh_normals[i] += face_normal;
                }
            }
        }

        //vn values are not guaranteed to be unit vectors, so normalize everything (also finishes the generated ones)
        for normal in mesh_normals.iter_mut() {
            *normal = normal.normalize_or_zero();
        }

        //we need to wrap with Ok(...) to let Rust know the read was succesful
        let mut mesh = PolyMesh::new_with_normals(transform, material, mesh_vertices, indices, mesh_normals);
        mesh.set_source_path(path.to_path_buf());
        Ok(mesh)
    }

    //parses one face entry: "v", "v/vt", "v//vn", or "v/vt/vn"
    //returns (vertex index, optional normal index), both converted from the file's 1-based to 0-based
    fn parse_face_vertex(token: &str) -> Option<(usize, Option<usize>)> {
        let mut parts = token.split('/');

        //first piece is always the vertex index
        let v: usize = parts.next()?.parse().ok()?;
        let v = v.checked_sub(1)?; //1-based -> 0-based (also rejects 0)

        //second piece is vt, which we skip (it is empty in the v//vn case)
        let _vt = parts.next();

        //third piece, if it exists and isn't empty, is vn
        let vn = match parts.next() {
            Some(s) if !s.is_empty() => Some(s.parse::<usize>().ok()?.checked_sub(1)?),
            _ => None,
        };

        Some((v, vn))
    }
}
