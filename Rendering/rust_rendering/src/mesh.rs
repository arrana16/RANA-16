use glam::Vec3;
use log::info;

use crate::screen::ScreenSurface;

pub(crate) type MeshVertex = [f32; 14];

// The dark glass material also covers the separate indicator windows below the bezel.
const BEZEL_GLASS_MIN_Y: f32 = -15.0;

pub(crate) struct DeviceMesh {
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
                let triangle = [a, b, c];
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
        let screen = ScreenSurface::from_mesh(&vertices, &screen_indices, &body_indices)?;
        let body_index_count = u32::try_from(body_indices.len())?;
        body_indices.extend(screen_indices);
        Ok(Self {
            vertices,
            indices: body_indices,
            body_index_count,
            bounds: (min, max),
            screen,
        })
    }
}
