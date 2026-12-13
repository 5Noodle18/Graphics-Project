/*
Define a structure that can hold many primitive triangle structs.
Purposely, triangles do not implement Shape - polyMesh struct does. This is done for optimization.
NOTE: we should not store triangles themselves (duplicate vertices), we will store a
      list of verticles (mesh points), and each triangle will be built during runtime from a list of indices (mesh triangles)
This file alone has access to Triangle as only the polyMesh needs to know how intersection works

TRANSFORMS: vertices are stored in the local model space, so the mesh's Transform will place them in the world
Shape's get_ray...() passes a converted local ray. 
Triangle intersection logic remains untouched since it doesn't implement Shape.
 */

use std::{path::{Path, PathBuf}, sync::Arc};

use glam::{Vec3};
use crate::{material::Material, color::Color, shape::{Bounds3, Hit, Shape, Transform}};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Aabb {
    min: Vec3,
    max: Vec3,
}

impl Aabb {
    fn from_triangle(a: Vec3, b: Vec3, c: Vec3) -> Self {
        Self {
            min: a.min(b).min(c),
            max: a.max(b).max(c),
        }
    }

    fn union(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    /// Returns the ray's entry distance when the ray overlaps this box.
    fn entry_distance(&self, ray: crate::ray::Ray, t_min: f32, t_max: f32) -> Option<f32> {
        let origin = ray.get_origin();
        let direction = ray.get_direction();
        let mut enter = t_min;
        let mut exit = t_max;

        for axis in 0..3 {
            if direction[axis].abs() <= f32::EPSILON {
                if origin[axis] < self.min[axis] || origin[axis] > self.max[axis] {
                    return None;
                }
                continue;
            }

            let inverse_direction = direction[axis].recip();
            let mut near = (self.min[axis] - origin[axis]) * inverse_direction;
            let mut far = (self.max[axis] - origin[axis]) * inverse_direction;
            if near > far {
                std::mem::swap(&mut near, &mut far);
            }

            enter = enter.max(near);
            exit = exit.min(far);
            if exit < enter {
                return None;
            }
        }

        Some(enter)
    }
}

const BVH_LEAF_SIZE: usize = 8;
const BVH_MAX_DEPTH: usize = 32;

#[derive(Clone, Copy, Debug)]
struct BvhPrimitive {
    triangle_index: usize,
    bounds: Aabb,
    centroid: Vec3,
}

#[derive(Clone, Debug)]
enum BvhNodeKind {
    Leaf(Vec<usize>),
    Branch {
        left: Box<BvhNode>,
        right: Box<BvhNode>,
    },
}

#[derive(Clone, Debug)]
struct BvhNode {
    bounds: Aabb,
    kind: BvhNodeKind,
}

impl BvhNode {
    fn build(vertices: &[Vec3], triangle_indices: &[[usize; 3]]) -> Option<Self> {
        let mut primitives: Vec<_> = triangle_indices
            .iter()
            .enumerate()
            .filter_map(|(triangle_index, indices)| {
                let (&a, &b, &c) = (
                    vertices.get(indices[0])?,
                    vertices.get(indices[1])?,
                    vertices.get(indices[2])?,
                );
                Some(BvhPrimitive {
                    triangle_index,
                    bounds: Aabb::from_triangle(a, b, c),
                    centroid: (a + b + c) / 3.0,
                })
            })
            .collect();

        if primitives.is_empty() {
            None
        } else {
            Some(Self::build_recursive(&mut primitives, 0))
        }
    }

    fn build_recursive(primitives: &mut [BvhPrimitive], depth: usize) -> Self {
        let bounds = primitives[1..]
            .iter()
            .fold(primitives[0].bounds, |bounds, primitive| {
                bounds.union(primitive.bounds)
            });

        if primitives.len() <= BVH_LEAF_SIZE || depth >= BVH_MAX_DEPTH {
            return Self::leaf(bounds, primitives);
        }

        let first_centroid = primitives[0].centroid;
        let centroid_bounds = primitives[1..].iter().fold(
            Aabb {
                min: first_centroid,
                max: first_centroid,
            },
            |bounds, primitive| Aabb {
                min: bounds.min.min(primitive.centroid),
                max: bounds.max.max(primitive.centroid),
            },
        );
        let extent = centroid_bounds.max - centroid_bounds.min;
        let split_axis = if extent.x >= extent.y && extent.x >= extent.z {
            0
        } else if extent.y >= extent.z {
            1
        } else {
            2
        };

        if extent[split_axis] <= f32::EPSILON {
            return Self::leaf(bounds, primitives);
        }

        primitives.sort_unstable_by(|a, b| {
            a.centroid[split_axis].total_cmp(&b.centroid[split_axis])
        });
        let middle = primitives.len() / 2;
        let (left, right) = primitives.split_at_mut(middle);

        Self {
            bounds,
            kind: BvhNodeKind::Branch {
                left: Box::new(Self::build_recursive(left, depth + 1)),
                right: Box::new(Self::build_recursive(right, depth + 1)),
            },
        }
    }

    fn leaf(bounds: Aabb, primitives: &[BvhPrimitive]) -> Self {
        Self {
            bounds,
            kind: BvhNodeKind::Leaf(
                primitives
                    .iter()
                    .map(|primitive| primitive.triangle_index)
                    .collect(),
            ),
        }
    }

    fn closest_hit(
        &self,
        mesh: &PolyMesh,
        ray: crate::ray::Ray,
        closest_t: &mut f32,
        closest_hit: &mut Option<(usize, TriangleHit)>,
    ) {
        if self.bounds.entry_distance(ray, 0.0, *closest_t).is_none() {
            return;
        }

        match &self.kind {
            BvhNodeKind::Leaf(triangle_indices) => {
                for &triangle_index in triangle_indices {
                    let Some(triangle) = mesh.triangle_at(triangle_index) else {
                        continue;
                    };
                    let Some(hit) = triangle.get_ray_intersection_result(ray, true, false) else {
                        continue;
                    };
                    let replaces_tie = hit.t == *closest_t
                        && closest_hit
                            .as_ref()
                            .is_some_and(|(current_index, _)| triangle_index < *current_index);
                    if hit.t < *closest_t || replaces_tie {
                        *closest_t = hit.t;
                        *closest_hit = Some((triangle_index, hit));
                    }
                }
            }
            BvhNodeKind::Branch { left, right } => {
                let left_entry = left.bounds.entry_distance(ray, 0.0, *closest_t);
                let right_entry = right.bounds.entry_distance(ray, 0.0, *closest_t);
                match (left_entry, right_entry) {
                    (Some(left_t), Some(right_t)) if right_t < left_t => {
                        right.closest_hit(mesh, ray, closest_t, closest_hit);
                        left.closest_hit(mesh, ray, closest_t, closest_hit);
                    }
                    (Some(_), Some(_)) => {
                        left.closest_hit(mesh, ray, closest_t, closest_hit);
                        right.closest_hit(mesh, ray, closest_t, closest_hit);
                    }
                    (Some(_), None) => left.closest_hit(mesh, ray, closest_t, closest_hit),
                    (None, Some(_)) => right.closest_hit(mesh, ray, closest_t, closest_hit),
                    (None, None) => {}
                }
            }
        }
    }
}

//main difference from Hit is that we don't return a material (since that belongs to mesh instead)
struct TriangleHit {
    t: f32,
    point: Vec3,
    weighted_normal: Vec3,
    is_outline: bool,
}

#[derive(Clone, Debug)]
struct Triangle {
    vertex_a: Vec3,         //point
    vertex_b: Vec3,         //point
    vertex_c: Vec3,         //point
    vertex_normal_a: Vec3,  //dir
    vertex_normal_b: Vec3,  //dir
    vertex_normal_c: Vec3,  //dir
    face_normal: Vec3,      //direction, unweighted of vertex normals
}
impl Triangle {
    pub fn new(a: Vec3, b: Vec3, c: Vec3) -> Self {
        let face = (b-a).cross(c-a).normalize();
        Triangle {
            vertex_a: a,
            vertex_b: b,
            vertex_c: c,
            vertex_normal_a: face,
            vertex_normal_b: face,
            vertex_normal_c: face,
            face_normal: face,
        }
    }

    fn with_normals(a: Vec3, b: Vec3, c: Vec3, normals: [Vec3; 3]) -> Self {
        let mut triangle = Self::new(a, b, c);
        triangle.vertex_normal_a = normals[0];
        triangle.vertex_normal_b = normals[1];
        triangle.vertex_normal_c = normals[2];
        triangle
    }

    pub fn get_ray_intersection_result(&self, ray: crate::ray::Ray, is_smooth: bool, render_outline: bool) -> Option<TriangleHit> {
        /*we need to use barycentric coord checking to know if hit occurs. Assumptions are that we have:
        vertices a, b, c, edges ab = (b-a) and ac = (c-a). Triangle travels CCW a-->b-->c.
        Greek notation: alpha is for a, beta is for b, gamma is for c

        Supposing beta parameterizes (b-a) and gamma parameterizes (c-a), then:
            p = a + beta(b-a) + gamma(c-a)
        and is only VALID IF beta,gamma > 0 AND beta + gamma <= 1
        Setting o + t*d (ray) = p, then we get the linear system: beta(a-b) + gamma(a-c) + t*d = a-o

        Solving the 3 equation linear system requires Cramer's rule, which we can expand using the Moller-Trumbore algorithm

        We accept a hit when checking in this order:
            1. if t in [tmin, tmax]
            2. if gamma in [0,1]
            3. if beta in [0, 1-gamma]
        */

        let direction = ray.get_direction();
        let edge_ab = self.vertex_b - self.vertex_a;
        let edge_ac = self.vertex_c - self.vertex_a;
        let p = direction.cross(edge_ac);
        let determinant = edge_ab.dot(p);
        if determinant.abs() < f32::EPSILON { // Quick determinant check for early escape
            return None;
        }

        let inverse_determinant = determinant.recip();  // store 1/det locally since we use it a lot
        let from_a = ray.get_origin() - self.vertex_a;
        let beta = from_a.dot(p) * inverse_determinant;
        if !(0.0..=1.0).contains(&beta) {   // parameter beta has to clamp within [0,1] or else the barycentric coords are actually off triangle
            return None;
        }

        let q = from_a.cross(edge_ab);
        let gamma = direction.dot(q) * inverse_determinant;
        if gamma < 0.0 || beta + gamma > 1.0 {  // paramater gamma to clamp within [0, 1-beta] for same reason
            return None;
        }

        let t = edge_ac.dot(q) * inverse_determinant;
        if t <= 0.0 {
            return None;
        }

        let mut weighted_normal = self.face_normal; 
        let alpha = 1.0 - beta - gamma;
        //use parameter weights to calculate a weighted normal for smooth shading. This assumes vertex_normals have been set.
        if is_smooth {
            weighted_normal = (
                alpha * self.vertex_normal_a
                + beta * self.vertex_normal_b
                + gamma * self.vertex_normal_c)
                .normalize();  //basically the sum of all weighted vertex normals, normalized  

            if weighted_normal == Vec3::ZERO {
                weighted_normal = self.face_normal;
            }
        }

    let mut is_outline = render_outline;
    if is_outline {
        let thresh = 0.001;
        is_outline = alpha < thresh || beta < thresh || gamma < thresh;
    }
        //since we're here, might as well check if alpha, beta, or gamma =~ 0.0 <-- means they are an OUTLINE
        Some(TriangleHit {
            t,
            point: ray.evaluate(t),
            weighted_normal,
            is_outline
        })
    }
}

#[derive(Debug)]
struct MeshGeometry {
    vertices: Vec<Vec3>,
    vertex_normals: Vec<Vec3>,
    triangle_indices: Vec<[usize; 3]>,
    bvh: Option<BvhNode>,
    bounds: Option<Bounds3>,
}

impl MeshGeometry {
    fn new(
        vertices: Vec<Vec3>,
        triangle_indices: Vec<[usize; 3]>,
        vertex_normals: Vec<Vec3>,
    ) -> Self {
        let bvh = BvhNode::build(&vertices, &triangle_indices);
        let bounds = Bounds3::from_points(&vertices);
        Self {
            vertices,
            vertex_normals,
            triangle_indices,
            bvh,
            bounds,
        }
    }
}

const PIVOT_EPSILON: f32 = 1.0e-4;

#[derive(Clone, Debug)]
pub struct PolyMesh {
    transform: Transform,
    material: Material,
    geometry: Arc<MeshGeometry>,
    source_path: Option<PathBuf>,
    pivot_offset: Vec3,
}

impl Shape for PolyMesh {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn get_mat(&self) -> Material {
        self.material
    }

    fn set_mat(&mut self, material: Material) {
        self.material = material;
    }

    fn get_transform(&self) -> &Transform {
        &self.transform
    }

    fn get_transform_mut(&mut self) -> &mut Transform {
        &mut self.transform
    }

    fn intersect_local(&self, ray: crate::ray::Ray) -> Option<Hit> {
        let mut min_hit: Option<(usize, TriangleHit)> = None;
        let mut min_t = f32::INFINITY;
        if let Some(bvh) = &self.geometry.bvh {
            bvh.closest_hit(self, ray, &mut min_t, &mut min_hit);
        }

        let (_, t_hit) = min_hit?;

        //outline checking
        let mut hit_mat = self.get_mat();
        if t_hit.is_outline {
            hit_mat.set_color(Color::black());
        }

        //return
        Some(Hit {
            t: t_hit.t,
            point: t_hit.point,
            normal: t_hit.weighted_normal,
            mat: hit_mat,
        })
    }

    fn local_bounds(&self) -> Option<Bounds3> {
        self.geometry.bounds
    }
}

impl PolyMesh {
    pub fn new(transform: Transform, material: Material) -> Self {
        PolyMesh {
            transform,
            material,
            geometry: Arc::new(MeshGeometry::new(Vec::new(), Vec::new(), Vec::new())),
            source_path: None,
            pivot_offset: Vec3::ZERO,
        }
    }

    pub fn new_with_triangles(transform: Transform, material: Material, vertices: Vec<Vec3>, indices: Vec<[usize; 3]>) -> Self {
        let vertices_normals = Self::calculate_vertex_normals(&vertices, &indices);
        Self::build(transform, material, vertices, indices, vertices_normals)
    }

    pub fn new_with_normals(transform: Transform, material: Material, vertices: Vec<Vec3>, indices: Vec<[usize; 3]>, vertices_normals: Vec<Vec3>) -> Self {
        Self::build(transform, material, vertices, indices, vertices_normals)
    }

    fn build(transform: Transform, material: Material, vertices: Vec<Vec3>, indices: Vec<[usize; 3]>, normals: Vec<Vec3>) -> Self {
        let (transform, vertices, pivot_offset) = Self::recenter(transform, vertices);
        PolyMesh {
            transform,
            material,
            geometry: Arc::new(MeshGeometry::new(vertices, indices, normals)),
            source_path: None,
            pivot_offset,
        }
    }

    fn triangle_at(&self, triangle_index: usize) -> Option<Triangle> {
        let index_set = self.geometry.triangle_indices.get(triangle_index)?;
        let (&a, &b, &c) = (
            self.geometry.vertices.get(index_set[0])?,
            self.geometry.vertices.get(index_set[1])?,
            self.geometry.vertices.get(index_set[2])?,
        );
        let (&normal_a, &normal_b, &normal_c) = (
            self.geometry.vertex_normals.get(index_set[0])?,
            self.geometry.vertex_normals.get(index_set[1])?,
            self.geometry.vertex_normals.get(index_set[2])?,
        );

        Some(Triangle::with_normals(
            a,
            b,
            c,
            [normal_a, normal_b, normal_c],
        ))
    }

    pub fn calculate_vertex_normals(vertices: &[Vec3], indices: &[[usize; 3]]) -> Vec<Vec3> {
        let mut normal_sums = vec![Vec3::ZERO; vertices.len()];

        for index_set in indices {
            let Some(&a) = vertices.get(index_set[0]) else {continue;};
            let Some(&b) = vertices.get(index_set[1]) else {continue;};
            let Some(&c) = vertices.get(index_set[2]) else {continue;};
            let face_normal = (b-a).cross(c-a).normalize();
            if face_normal == Vec3::ZERO {
                continue;
            }

            for &vertex_index in index_set {
                normal_sums[vertex_index] += face_normal;
            }
        }

        normal_sums
            .into_iter()
            .map(Vec3::normalize_or_zero)
            .collect()
    }

    //Move the geometry so its bounds centre is the local origin, and move the translation by the same amount
    //so the mesh stays exactly where it was. Idempotent: already-centred geometry is left alone.
    fn recenter(mut transform: Transform, mut vertices: Vec<Vec3>) -> (Transform, Vec<Vec3>, Vec3) {
        let Some(bounds) = Bounds3::from_points(&vertices) else {
            return (transform, vertices, Vec3::ZERO);
        };
        let center = bounds.center();
        if center.length() <= PIVOT_EPSILON {
            return (transform, vertices, Vec3::ZERO);
        }
        for vertex in &mut vertices {
            *vertex -= center;
        }
        //old vertex = new vertex + center, so the new origin must land where the old centre was in the world
        let compensated = transform.get_matrix().transform_point3(center);
        transform.set_translation(compensated);
        (transform, vertices, center)
    }

    pub fn source_frame_translation(&self) -> Vec3 {
        self.transform.get_matrix().transform_point3(-self.pivot_offset)
    }

    //getters
    pub fn get_point(&self) -> Vec3 {
        self.transform.get_translation()
    }
    pub fn get_mat(&self) -> Material {
        self.material
    }
    pub fn get_color(&self) -> Color {
        self.material.get_color()
    }

    pub fn get_vertices(&self) -> &[Vec3] {
        &self.geometry.vertices
    }

    pub fn get_vertex_normals(&self) -> &[Vec3] {
        &self.geometry.vertex_normals
    }

    pub fn get_triangle_indices(&self) -> &[[usize; 3]] {
        &self.geometry.triangle_indices
    }

    pub fn get_source_path(&self) -> Option<&Path> {
        self.source_path.as_deref()
    }

    pub fn get_pivot_offset(&self) -> Vec3 {
        self.pivot_offset
    }

    pub fn set_source_path(&mut self, source_path: PathBuf) {
        self.source_path = Some(source_path);
    }
    
    //Apply a transform authored against the ORIGINAL (un-recentred) geometry, e.g. one read from a scene file.
    pub fn set_source_frame_transform(&mut self, mut transform: Transform) {
        let compensated = transform.get_matrix().transform_point3(self.pivot_offset);
        transform.set_translation(compensated);
        self.transform = transform;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{color::Color, obj_loader::ObjLoader, ray::Ray};
    use glam::Quat;
    use std::{
        hint::black_box,
        path::Path,
        time::{Duration, Instant},
    };

    fn test_material() -> Material {
        Material::new(Color::white(), 1.0, 0.0, 1.0)
    }

    //single triangle in the z = 0 plane, facing +Z
    fn single_triangle(transform: Transform) -> PolyMesh {
        PolyMesh::new_with_triangles(
            transform,
            test_material(),
            vec![
                Vec3::new(-1.0, -1.0, 0.0),
                Vec3::new(1.0, -1.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
            ],
            vec![[0, 1, 2]],
        )
    }

    #[test]
    fn aabb_combines_triangle_bounds() {
        let first = Aabb::from_triangle(Vec3::ZERO, Vec3::X, Vec3::Y);
        let second = Aabb::from_triangle(-Vec3::X, Vec3::Z, Vec3::new(2.0, 3.0, 4.0));

        let bounds = first.union(second);

        assert_eq!(bounds.min, Vec3::new(-1.0, 0.0, 0.0));
        assert_eq!(bounds.max, Vec3::new(2.0, 3.0, 4.0));
    }

    #[test]
    fn aabb_reports_entry_distance_and_rejects_misses() {
        let bounds = Aabb {
            min: Vec3::splat(-1.0),
            max: Vec3::splat(1.0),
        };

        let hit = bounds.entry_distance(
            Ray::new(Vec3::new(0.0, 0.0, -3.0), Vec3::Z),
            0.0,
            f32::INFINITY,
        );
        assert_eq!(hit, Some(2.0));

        let parallel_miss = bounds.entry_distance(
            Ray::new(Vec3::new(2.0, 0.0, -3.0), Vec3::Z),
            0.0,
            f32::INFINITY,
        );
        assert_eq!(parallel_miss, None);
    }

    #[test]
    fn aabb_accepts_rays_that_start_inside() {
        let bounds = Aabb {
            min: Vec3::splat(-1.0),
            max: Vec3::splat(1.0),
        };

        assert_eq!(
            bounds.entry_distance(Ray::new(Vec3::ZERO, Vec3::X), 0.0, f32::INFINITY),
            Some(0.0)
        );
    }

    #[test]
    fn bvh_partitions_all_triangles_into_small_leaves() {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for triangle in 0..19 {
            let x = triangle as f32 * 2.0;
            let start = vertices.len();
            vertices.extend([
                Vec3::new(x, 0.0, 0.0),
                Vec3::new(x + 1.0, 0.0, 0.0),
                Vec3::new(x, 1.0, 0.0),
            ]);
            indices.push([start, start + 1, start + 2]);
        }

        let bvh = BvhNode::build(&vertices, &indices).unwrap();
        let mut leaves = Vec::new();
        collect_bvh_leaves(&bvh, &mut leaves);

        let mut stored_indices: Vec<_> = leaves.iter().flat_map(|leaf| leaf.iter().copied()).collect();
        stored_indices.sort_unstable();
        assert_eq!(stored_indices, (0..indices.len()).collect::<Vec<_>>());
        assert!(leaves.iter().all(|leaf| leaf.len() <= BVH_LEAF_SIZE));
    }

    #[test]
    fn bvh_ignores_triangles_with_invalid_vertex_indices() {
        let vertices = [Vec3::ZERO, Vec3::X, Vec3::Y];
        let indices = [[0, 1, 2], [0, 1, 99]];

        let bvh = BvhNode::build(&vertices, &indices).unwrap();

        match bvh.kind {
            BvhNodeKind::Leaf(triangle_indices) => assert_eq!(triangle_indices, vec![0]),
            BvhNodeKind::Branch { .. } => panic!("one triangle should produce a leaf"),
        }
    }

    fn collect_bvh_leaves<'a>(node: &'a BvhNode, leaves: &mut Vec<&'a Vec<usize>>) {
        match &node.kind {
            BvhNodeKind::Leaf(triangle_indices) => leaves.push(triangle_indices),
            BvhNodeKind::Branch { left, right } => {
                collect_bvh_leaves(left, leaves);
                collect_bvh_leaves(right, leaves);
            }
        }
    }

    #[test]
    fn triangle_intersection_returns_barycentric_hit_and_normal() {
        let triangle =
            Triangle::with_normals(Vec3::ZERO, Vec3::X, Vec3::Y, [Vec3::X, Vec3::Y, Vec3::Z]);
        let ray = Ray::new(Vec3::new(0.25, 0.25, 1.0), -Vec3::Z);

        let hit = triangle.get_ray_intersection_result(ray, true, false).unwrap();

        assert!((hit.t - 1.0).abs() < 1.0e-6);
        assert!((hit.point - Vec3::new(0.25, 0.25, 0.0)).length() < 1.0e-6);
        let expected_normal = (0.5 * Vec3::X + 0.25 * Vec3::Y + 0.25 * Vec3::Z).normalize();
        assert!((hit.weighted_normal - expected_normal).length() < 1.0e-6);
    }

    #[test]
    fn triangle_intersection_rejects_outside_and_behind_ray() {
        let triangle = Triangle::new(Vec3::ZERO, Vec3::X, Vec3::Y);

        assert!(triangle
            .get_ray_intersection_result(Ray::new(Vec3::new(1.0, 1.0, 1.0), -Vec3::Z), true, false)
            .is_none());
        assert!(triangle
            .get_ray_intersection_result(Ray::new(Vec3::new(0.25, 0.25, -1.0), -Vec3::Z), true, false)
            .is_none());
    }

    #[test]
    fn mesh_returns_nearest_triangle_hit() {
        let mesh = PolyMesh::new_with_triangles(
            Transform::new(Vec3::ZERO),
            test_material(),
            vec![
                Vec3::new(-1.0, -1.0, 0.0),
                Vec3::new(1.0, -1.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
                Vec3::new(-1.0, -1.0, -2.0),
                Vec3::new(1.0, -1.0, -2.0),
                Vec3::new(0.0, 1.0, -2.0),
            ],
            vec![[0, 1, 2], [3, 4, 5]],
        );
        let ray = Ray::new(Vec3::new(0.0, 0.0, 1.0), -Vec3::Z);

        let hit = mesh.get_ray_intersection_result(ray).unwrap();

        assert!((hit.t - 1.0).abs() < 1.0e-6);
        assert!((hit.point.z).abs() < 1.0e-6);
    }

    #[test]
    fn mesh_bvh_matches_linear_triangle_scan() {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for triangle in 0..24 {
            let x = triangle as f32 * 2.0;
            let start = vertices.len();
            vertices.extend([
                Vec3::new(x, 0.0, 0.0),
                Vec3::new(x + 1.0, 0.0, 0.0),
                Vec3::new(x, 1.0, 0.0),
            ]);
            indices.push([start, start + 1, start + 2]);
        }
        let mesh = PolyMesh::new_with_triangles(
            Transform::new(Vec3::ZERO),
            test_material(),
            vertices,
            indices,
        );

        let mut rays: Vec<_> = (0..24)
            .map(|triangle| {
                Ray::new(
                    Vec3::new(triangle as f32 * 2.0 + 0.25, 0.25, 2.0),
                    -Vec3::Z,
                )
            })
            .collect();
        rays.push(Ray::new(Vec3::new(-5.0, 0.25, 2.0), -Vec3::Z));

        for ray in rays {
            let accelerated = mesh.get_ray_intersection_result(ray);
            let linear = linear_mesh_hit(&mesh, ray);
            match (accelerated, linear) {
                (Some(accelerated), Some(linear)) => {
                    assert!((accelerated.t - linear.t).abs() < 1.0e-6);
                    assert!((accelerated.point - linear.point).length() < 1.0e-6);
                    assert!((accelerated.normal - linear.weighted_normal).length() < 1.0e-6);
                }
                (None, None) => {}
                _ => panic!("BVH traversal and linear scan disagreed"),
            }
        }
    }

    #[test]
    fn mesh_bvh_breaks_equal_distance_ties_by_triangle_index() {
        let mut vertices = Vec::new();
        let mut normals = Vec::new();
        let mut indices = Vec::new();
        let x_positions = [0.0, -8.0, -6.0, -4.0, -2.0, 2.0, 4.0, 6.0, 8.0, 0.0];
        for (triangle_index, x) in x_positions.into_iter().enumerate() {
            let start = vertices.len();
            vertices.extend([
                Vec3::new(x - 0.5, -0.5, 0.0),
                Vec3::new(x + 0.5, -0.5, 0.0),
                Vec3::new(x, 0.5, 0.0),
            ]);
            let normal = if triangle_index == 0 {
                Vec3::X
            } else if triangle_index == 9 {
                Vec3::Y
            } else {
                Vec3::Z
            };
            normals.extend([normal; 3]);
            indices.push([start, start + 1, start + 2]);
        }
        let mesh = PolyMesh::new_with_normals(
            Transform::new(Vec3::ZERO),
            test_material(),
            vertices,
            indices,
            normals,
        );

        let hit = mesh
            .get_ray_intersection_result(Ray::new(Vec3::Z, -Vec3::Z))
            .unwrap();

        assert_eq!(hit.normal, Vec3::X);
    }

    fn linear_mesh_hit(mesh: &PolyMesh, ray: Ray) -> Option<TriangleHit> {
        let local_ray = ray.transform(mesh.transform.get_inverse());
        let mut closest_t = f32::INFINITY;
        let mut closest_hit = None;
        for triangle_index in 0..mesh.get_triangle_indices().len() {
            let Some(triangle) = mesh.triangle_at(triangle_index) else {
                continue;
            };
            let Some(hit) = triangle.get_ray_intersection_result(local_ray, true, false) else {
                continue;
            };
            if hit.t < closest_t {
                closest_t = hit.t;
                closest_hit = Some(hit);
            }
        }
        closest_hit.map(|mut hit| {
            hit.point = ray.evaluate(hit.t);
            hit.weighted_normal = (mesh.transform.get_normal_matrix() * hit.weighted_normal)
                .normalize_or_zero();
            hit
        })
    }

    #[test]
    #[ignore = "release-mode performance benchmark"]
    fn benchmark_vase_bvh_against_linear_scan() {
        let mesh = ObjLoader::load_model(Path::new("models/vase.obj")).unwrap();
        let bounds = mesh.geometry.bvh.as_ref().unwrap().bounds;
        let extent = bounds.max - bounds.min;
        let ray_origin_z = bounds.min.z - extent.z.max(1.0);
        let mut rays = Vec::with_capacity(256 * 192);
        for y in 0..192 {
            let y_fraction = (y as f32 + 0.5) / 192.0;
            for x in 0..256 {
                let x_fraction = (x as f32 + 0.5) / 256.0;
                rays.push(Ray::new(
                    Vec3::new(
                        bounds.min.x + x_fraction * extent.x,
                        bounds.min.y + y_fraction * extent.y,
                        ray_origin_z,
                    ),
                    Vec3::Z,
                ));
            }
        }

        for &ray in rays.iter().take(100) {
            black_box(mesh.get_ray_intersection_result(black_box(ray)));
            black_box(linear_mesh_hit(&mesh, black_box(ray)));
        }

        let mut bvh_best = Duration::MAX;
        let mut linear_best = Duration::MAX;
        let mut bvh_checksum = 0.0;
        let mut linear_checksum = 0.0;
        for attempt in 0..3 {
            if attempt % 2 == 0 {
                let (duration, checksum) = time_ray_queries(&rays, |ray| {
                    mesh.get_ray_intersection_result(ray).map(|hit| hit.t)
                });
                bvh_best = bvh_best.min(duration);
                bvh_checksum = checksum;

                let (duration, checksum) =
                    time_ray_queries(&rays, |ray| linear_mesh_hit(&mesh, ray).map(|hit| hit.t));
                linear_best = linear_best.min(duration);
                linear_checksum = checksum;
            } else {
                let (duration, checksum) =
                    time_ray_queries(&rays, |ray| linear_mesh_hit(&mesh, ray).map(|hit| hit.t));
                linear_best = linear_best.min(duration);
                linear_checksum = checksum;

                let (duration, checksum) = time_ray_queries(&rays, |ray| {
                    mesh.get_ray_intersection_result(ray).map(|hit| hit.t)
                });
                bvh_best = bvh_best.min(duration);
                bvh_checksum = checksum;
            }
        }

        assert!((bvh_checksum - linear_checksum).abs() < 1.0e-3);
        println!(
            "vase: {} triangles, {} rays, linear {:?}, BVH {:?}, {:.1}x speedup",
            mesh.get_triangle_indices().len(),
            rays.len(),
            linear_best,
            bvh_best,
            linear_best.as_secs_f64() / bvh_best.as_secs_f64(),
        );
    }

    fn time_ray_queries(
        rays: &[Ray],
        mut query: impl FnMut(Ray) -> Option<f32>,
    ) -> (Duration, f64) {
        let start = Instant::now();
        let checksum = rays.iter().fold(0.0_f64, |sum, &ray| {
            sum + black_box(query(black_box(ray))).unwrap_or_default() as f64
        });
        (start.elapsed(), black_box(checksum))
    }

    #[test]
    fn vertex_normals_average_adjacent_face_normals() {
        let vertices = [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z];
        let indices = [[0, 1, 2], [0, 3, 1]];

        let normals = PolyMesh::calculate_vertex_normals(&vertices, &indices);
        let expected = (Vec3::Z + Vec3::Y).normalize();

        assert!((normals[0] - expected).length() < 1.0e-6);
        assert_eq!(normals[2], Vec3::Z);
    }

    // ---------- transform tests ----------

    //Moving the mesh moves where it can be hit; the hit point comes back in WORLD space.
    #[test]
    fn translated_mesh_is_hit_at_its_new_position() {
        let mesh = single_triangle(Transform::new(Vec3::new(5.0, 0.0, 0.0)));

        let hit = mesh
            .get_ray_intersection_result(Ray::new(Vec3::new(5.0, 0.0, 1.0), -Vec3::Z))
            .expect("should hit at the translated position");
        assert!((hit.t - 1.0).abs() < 1.0e-5);
        assert!((hit.point - Vec3::new(5.0, 0.0, 0.0)).length() < 1.0e-5);

        //the original location is now empty
        assert!(mesh
            .get_ray_intersection_result(Ray::new(Vec3::new(0.0, 0.0, 1.0), -Vec3::Z))
            .is_none());
    }

    //Scaling by 2 must NOT change t: the world ray reaches z = 0 after 3 units whether or not we go through local space.
    #[test]
    fn scaled_mesh_reports_world_space_t() {
        let mesh = single_triangle(Transform::with_all_transform(Vec3::ZERO, Vec3::splat(2.0), Quat::IDENTITY));

        let hit = mesh
            .get_ray_intersection_result(Ray::new(Vec3::new(0.0, 0.0, 3.0), -Vec3::Z))
            .expect("should hit");
        assert!((hit.t - 3.0).abs() < 1.0e-5);
        assert!(hit.point.z.abs() < 1.0e-5);

        //triangle now spans x in [-2, 2] at the base, so this point (outside the unscaled one) is a hit
        assert!(mesh
            .get_ray_intersection_result(Ray::new(Vec3::new(1.5, -1.5, 3.0), -Vec3::Z))
            .is_some());
    }

    //Rotating 90 degrees about Y turns the +Z-facing normal into +X.
    #[test]
    fn rotated_mesh_has_rotated_world_normal() {
        let mesh = single_triangle(Transform::with_all_transform(
            Vec3::ZERO,
            Vec3::ONE,
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        ));

        let hit = mesh
            .get_ray_intersection_result(Ray::new(Vec3::new(1.0, 0.0, 0.0), -Vec3::X))
            .expect("rotated triangle faces +X");
        assert!((hit.normal - Vec3::X).length() < 1.0e-5);
    }
}
