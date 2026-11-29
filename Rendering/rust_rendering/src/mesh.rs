use glam::Vec3;
use log::info;

use crate::screen::ScreenSurface;

pub(crate) type MeshVertex = [f32; 14];

// The dark glass material also covers the separate indicator windows below the bezel.
const BEZEL_GLASS_MIN_Y: f32 = -15.0;

pub(crate) const CONTROL_NAMES: [&str; 17] = [
    "up", "left", "down", "right", "enter", "button-1", "button-2", "button-3", "button-4", "back",
    "toggle", "slider", "l1", "l2", "r1", "r2", "top",
];

pub(crate) struct ControlMesh {
    pub(crate) vertices: Vec<MeshVertex>,
    pub(crate) offset: u64,
}

pub(crate) struct DeviceMesh {
    pub(crate) controls: Vec<ControlMesh>,
    pub(crate) hit_triangles: Vec<([Vec3; 3], Option<usize>)>,
    pub(crate) vertices: Vec<MeshVertex>,
    pub(crate) indices: Vec<u32>,
    pub(crate) body_index_count: u32,
    pub(crate) bounds: (Vec3, Vec3),
    pub(crate) screen: ScreenSurface,
}

impl DeviceMesh {
    pub(crate) fn load() -> anyhow::Result<Self> {
        let asset = gltf::Gltf::from_slice(include_bytes!("../../../CAD/RANA16.glb"))?;
        let blob = asset
            .blob
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("Missing embedded GLB data"))?;
        let mesh = asset
            .meshes()
            .find(|mesh| mesh.name() == Some("RANA-16 v5"))
            .ok_or_else(|| anyhow::anyhow!("Device mesh not found"))?;

        let mut vertices = Vec::new();
        let mut body_indices = Vec::new();
        let mut screen_indices = Vec::new();
        let mut control_vertices = vec![Vec::new(); CONTROL_NAMES.len()];
        let mut hit_triangles = Vec::new();
        let control_map = include_bytes!("control_triangles.bin");
        let mut triangle_index = 0;
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);

        for primitive in mesh.primitives() {
            anyhow::ensure!(
                primitive.mode() == gltf::mesh::Mode::Triangles,
                "Expected a triangle list for each device mesh primitive"
            );
            let material = primitive.material();
            let name = material.name().unwrap_or("unnamed");
            let pbr = material.pbr_metallic_roughness();
            let [r, g, b, a] = pbr.base_color_factor();
            let [metallic, roughness, grain, gloss] = match name {
                "Aluminum_-_Satin" => [1.0, 0.39, 1.0, 0.0],
                "Steel_-_Satin" => [1.0, 0.44, 0.0, 0.0],
                "Gold_-_Polished" => [1.0, 0.24, 0.0, 0.0],
                "Glass_Dark" => [0.0, 0.10, 0.0, 1.0],
                "Glass_Clear" => [0.0, 0.23, 0.0, 0.0],
                "ABS_(White)" => [0.0, 0.66, 0.0, 0.0],
                _ => [pbr.metallic_factor(), pbr.roughness_factor(), 0.0, 0.0],
            };
            info!(
                "Primitive {} material {name} base RGBA: {r}, {g}, {b}, {a}",
                primitive.index()
            );

            let reader = primitive.reader(|_| Some(blob));
            let base_vertex = u32::try_from(vertices.len())?;
            let positions = reader
                .read_positions()
                .ok_or_else(|| anyhow::anyhow!("Primitive has no positions"))?;
            let normals = reader
                .read_normals()
                .ok_or_else(|| anyhow::anyhow!("Primitive has no normals"))?;
            let vertex_count = positions.len();
            anyhow::ensure!(
                vertex_count == normals.len(),
                "Primitive {} position and normal counts differ",
                primitive.index()
            );
            for ([x, y, z], [nx, ny, nz]) in positions.zip(normals) {
                let position = Vec3::new(x, y, z);
                min = min.min(position);
                max = max.max(position);
                let gloss = if y >= BEZEL_GLASS_MIN_Y { gloss } else { 0.0 };
                vertices.push([
                    x, y, z, r, g, b, a, nx, ny, nz, metallic, roughness, grain, gloss,
                ]);
            }

            let indices: Vec<_> = reader
                .read_indices()
                .ok_or_else(|| anyhow::anyhow!("Primitive has no indices"))?
                .into_u32()
                .collect();
            let (triangles, remainder) = indices.as_chunks::<3>();
            anyhow::ensure!(remainder.is_empty(), "Incomplete device triangle");
            for &triangle in triangles {
                anyhow::ensure!(
                    triangle
                        .iter()
                        .all(|&index| (index as usize) < vertex_count),
                    "Device index is out of bounds"
                );
                let [a, b, c] = triangle.map(|index| base_vertex.checked_add(index));
                let [Some(a), Some(b), Some(c)] = [a, b, c] else {
                    anyhow::bail!("Combined vertex index exceeds u32");
                };
                let mut triangle = [a, b, c];
                let control = *control_map
                    .get(triangle_index)
                    .ok_or_else(|| anyhow::anyhow!("Control map does not match mesh"))?;
                triangle_index += 1;
                let points = triangle.map(|index| {
                    let [x, y, z, ..] = vertices[index as usize];
                    Vec3::new(x, y, z)
                });
                hit_triangles.push((
                    points,
                    (control != 0).then_some(control.saturating_sub(1) as usize),
                ));
                if control != 0 {
                    let group = &mut control_vertices[(control - 1) as usize];
                    // Temporary indices are resolved after all original vertices are loaded.
                    for (slot, index) in triangle.iter_mut().zip([a, b, c]) {
                        *slot = group.len() as u32;
                        group.push(vertices[index as usize]);
                    }
                    // Mark control indices with a high bit and control number.
                    triangle =
                        triangle.map(|index| 0x8000_0000 | ((control as u32 - 1) << 24) | index);
                }
                if name == "Glass_Clear"
                    && triangle
                        .iter()
                        .all(|&index| vertices[index as usize][9] > 0.999)
                {
                    screen_indices.extend(triangle);
                } else {
                    body_indices.extend(triangle);
                }
            }
        }

        anyhow::ensure!(
            !body_indices.is_empty(),
            "Device mesh has no body triangles"
        );
        anyhow::ensure!(
            triangle_index == control_map.len(),
            "Control map does not match mesh"
        );
        let mut controls = Vec::new();
        let mut bases = Vec::new();
        for group in control_vertices {
            anyhow::ensure!(!group.is_empty(), "Control has no geometry");
            bases.push(vertices.len() as u32);
            controls.push(ControlMesh {
                offset: (vertices.len() * std::mem::size_of::<MeshVertex>()) as u64,
                vertices: group.clone(),
            });
            vertices.extend(group);
        }
        for index in &mut body_indices {
            if *index & 0x8000_0000 != 0 {
                let control = ((*index >> 24) & 0x7f) as usize;
                *index = bases[control] + (*index & 0x00ff_ffff);
            }
        }
        cut_arrow_wells(&mut vertices, &mut body_indices, &controls, bases[0]);
        let screen = ScreenSurface::from_mesh(&vertices, &screen_indices, &body_indices)?;
        let body_index_count = u32::try_from(body_indices.len())?;
        body_indices.extend(screen_indices);
        Ok(Self {
            controls,
            hit_triangles,
            vertices,
            indices: body_indices,
            body_index_count,
            bounds: (min, max),
            screen,
        })
    }
}

// Cut a well around each arrow's convex footprint. The original CAD body has
// an unbroken front face beneath the separate caps, so simply translating the
// caps would hide them at the surface. Clip that face and build real walls and
// a floor, keeping both the camera and shadow geometry consistent.
fn cut_arrow_wells(
    vertices: &mut Vec<MeshVertex>,
    indices: &mut Vec<u32>,
    controls: &[ControlMesh],
    control_base: u32,
) {
    use glam::Vec2;

    fn cross(a: Vec2, b: Vec2) -> f32 {
        a.x * b.y - a.y * b.x
    }
    fn point(v: &MeshVertex) -> Vec2 {
        Vec2::new(v[0], v[1])
    }
    fn side(a: Vec2, b: Vec2, p: Vec2) -> f32 {
        cross(b - a, p - a)
    }
    fn interpolate(a: MeshVertex, b: MeshVertex, t: f32) -> MeshVertex {
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
    }
    fn split(poly: &[MeshVertex], a: Vec2, b: Vec2) -> (Vec<MeshVertex>, Vec<MeshVertex>) {
        let mut inside = Vec::new();
        let mut outside = Vec::new();
        for i in 0..poly.len() {
            let p = poly[i];
            let q = poly[(i + 1) % poly.len()];
            let sp = side(a, b, point(&p));
            let sq = side(a, b, point(&q));
            if sp >= 0.0 {
                inside.push(p);
            } else {
                outside.push(p);
            }
            if (sp < 0.0 && sq > 0.0) || (sp > 0.0 && sq < 0.0) {
                let v = interpolate(p, q, sp / (sp - sq));
                inside.push(v);
                outside.push(v);
            }
        }
        (inside, outside)
    }
    fn triangulate(poly: &[MeshVertex], vertices: &mut Vec<MeshVertex>, indices: &mut Vec<u32>) {
        if poly.len() < 3 {
            return;
        }
        let base = vertices.len() as u32;
        vertices.extend_from_slice(poly);
        for i in 1..poly.len() - 1 {
            indices.extend([base, base + i as u32, base + i as u32 + 1]);
        }
    }
    fn hull(control: &ControlMesh) -> Vec<Vec2> {
        let mut points: Vec<Vec2> = control.vertices.iter().map(point).collect();
        points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
        points.dedup_by(|a, b| a.distance_squared(*b) < 1e-8);
        let mut lower: Vec<Vec2> = Vec::new();
        for p in &points {
            while lower.len() >= 2
                && side(lower[lower.len() - 2], lower[lower.len() - 1], *p) <= 0.00001
            {
                lower.pop();
            }
            lower.push(*p);
        }
        let mut upper: Vec<Vec2> = Vec::new();
        for p in points.iter().rev() {
            while upper.len() >= 2
                && side(upper[upper.len() - 2], upper[upper.len() - 1], *p) <= 0.00001
            {
                upper.pop();
            }
            upper.push(*p);
        }
        lower.pop();
        upper.pop();
        lower.extend(upper);
        let center = lower.iter().copied().sum::<Vec2>() / lower.len() as f32;
        // A narrow reveal leaves clearance without touching adjacent controls.
        lower
            .into_iter()
            .map(|p| p + (p - center).normalize_or_zero() * 0.20)
            .collect()
    }

    let control_end = vertices.len() as u32;
    for control in &controls[..4] {
        let outline = hull(control);
        let min = outline.iter().copied().reduce(Vec2::min).unwrap();
        let max = outline.iter().copied().reduce(Vec2::max).unwrap();
        let mut next = Vec::new();
        for triangle in indices.chunks_exact(3) {
            let [a, b, c] = [triangle[0], triangle[1], triangle[2]];
            let original = [
                vertices[a as usize],
                vertices[b as usize],
                vertices[c as usize],
            ];
            // Only the flat front of the case is cut, never the moving caps.
            let tri_min = original.iter().map(point).reduce(Vec2::min).unwrap();
            let tri_max = original.iter().map(point).reduce(Vec2::max).unwrap();
            if tri_max.cmplt(min).any()
                || tri_min.cmpgt(max).any()
                || triangle
                    .iter()
                    .any(|&i| i >= control_base && i < control_end)
                || original.iter().any(|v| v[2].abs() > 0.001 || v[9] < 0.9)
            {
                next.extend_from_slice(triangle);
                continue;
            }
            let mut remainder = original.to_vec();
            for i in 0..outline.len() {
                if remainder.len() < 3 {
                    break;
                }
                let (inside, outside) =
                    split(&remainder, outline[i], outline[(i + 1) % outline.len()]);
                triangulate(&outside, vertices, &mut next);
                remainder = inside;
            }
        }
        *indices = next;

        // Dark metal walls and floor make the recess legible from oblique views.
        let make = |p: Vec2, z: f32, normal: Vec3| -> MeshVertex {
            [
                p.x, p.y, z, 0.12, 0.12, 0.12, 1.0, normal.x, normal.y, normal.z, 0.4, 0.8, 0.0,
                0.0,
            ]
        };
        for i in 0..outline.len() {
            let a = outline[i];
            let b = outline[(i + 1) % outline.len()];
            let edge = (b - a).normalize_or_zero();
            let normal = Vec3::new(-edge.y, edge.x, 0.0);
            let wall = [
                make(a, 0.0, normal),
                make(b, 0.0, normal),
                make(b, -4.0, normal),
                make(a, -4.0, normal),
            ];
            triangulate(&wall, vertices, indices);
        }
        let floor: Vec<_> = outline.iter().map(|&p| make(p, -4.0, Vec3::Z)).collect();
        triangulate(&floor, vertices, indices);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_wells_have_open_fronts_and_a_floor() {
        let mesh = DeviceMesh::load().unwrap();
        let control_start =
            (mesh.controls[0].offset as usize / std::mem::size_of::<MeshVertex>()) as u32;
        let last = mesh.controls.last().unwrap();
        let control_end =
            (last.offset as usize / std::mem::size_of::<MeshVertex>() + last.vertices.len()) as u32;
        for (x, y) in [
            (-27.5, -24.0),
            (-45.0, -40.0),
            (-27.5, -55.0),
            (-10.0, -40.0),
        ] {
            let distances: Vec<_> = mesh.indices[..mesh.body_index_count as usize]
                .chunks_exact(3)
                .filter(|triangle| {
                    triangle
                        .iter()
                        .all(|&i| i < control_start || i >= control_end)
                })
                .filter_map(|triangle| {
                    let points = [triangle[0], triangle[1], triangle[2]].map(|i| {
                        let v = mesh.vertices[i as usize];
                        Vec3::new(v[0], v[1], v[2])
                    });
                    crate::screen::ray_distance(Vec3::new(x, y, 5.0), Vec3::NEG_Z, points)
                })
                .collect();
            assert!(
                !distances.iter().any(|d| (*d - 5.0).abs() < 0.01),
                "front still covers {x}, {y}"
            );
            assert!(
                distances.iter().any(|d| (*d - 9.0).abs() < 0.01),
                "missing floor at {x}, {y}"
            );
        }
    }

    #[test]
    fn back_button_is_pickable_from_the_front() {
        let mesh = DeviceMesh::load().unwrap();
        let hit = mesh
            .hit_triangles
            .iter()
            .filter_map(|(triangle, id)| {
                crate::screen::ray_distance(Vec3::new(-42.5, -55.0, 100.0), Vec3::NEG_Z, *triangle)
                    .map(|distance| (distance, *id))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(
            hit.and_then(|(_, id)| id),
            Some(9),
            "back button should be pickable"
        );
    }

    #[test]
    fn every_control_has_separate_geometry_and_hit_triangles() {
        let mesh = DeviceMesh::load().unwrap();
        assert_eq!(mesh.controls.len(), CONTROL_NAMES.len());
        for (id, control) in mesh.controls.iter().enumerate() {
            assert!(!control.vertices.is_empty(), "{}", CONTROL_NAMES[id]);
            assert!(
                mesh.hit_triangles.iter().any(|(_, hit)| *hit == Some(id)),
                "{}",
                CONTROL_NAMES[id]
            );
        }
    }
}
