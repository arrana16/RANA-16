use glam::{Mat4, Vec2, Vec3};
use wgpu::util::DeviceExt;

use crate::{DEPTH_FORMAT, SAMPLE_COUNT, mesh::MeshVertex};

const WIDTH: u32 = 480;
const HEIGHT: u32 = 320;
const TEXTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const BUTTON_MIN: Vec2 = Vec2::new(0.14, 0.25);
const BUTTON_MAX: Vec2 = Vec2::new(0.86, 0.75);
const LABEL_OFF: &[u8] = b"TURN ON";
const LABEL_ON: &[u8] = b"TURN OFF";
const UI_VERTEX_CAPACITY: usize = 6 * (2 + LABEL_ON.len() * 5 * 7);

pub(crate) struct ScreenSurface {
    vertices: Vec<[f32; 5]>,
    min: Vec3,
    max: Vec3,
    occluders: Vec<[Vec3; 3]>,
}

impl ScreenSurface {
    pub(crate) fn bounds(&self) -> (Vec3, Vec3) {
        (self.min, self.max)
    }
    pub(crate) fn from_mesh(
        vertices: &[MeshVertex],
        screen_indices: &[u32],
        body_indices: &[u32],
    ) -> anyhow::Result<Self> {
        anyhow::ensure!(
            screen_indices.len() == 6,
            "Expected two front glass triangles"
        );
        let position = |index| {
            let [x, y, z, ..] = vertices[index as usize];
            Vec3::new(x, y, z)
        };
        let min = screen_indices
            .iter()
            .map(|&index| position(index))
            .reduce(Vec3::min)
            .unwrap();
        let max = screen_indices
            .iter()
            .map(|&index| position(index))
            .reduce(Vec3::max)
            .unwrap();
        anyhow::ensure!(
            max.x > min.x && max.y > min.y && max.z == min.z,
            "Expected a flat rectangular front glass face"
        );
        let size = (max - min).truncate();
        let vertices = screen_indices
            .iter()
            .map(|&index| {
                let p = position(index);
                let uv = (p.truncate() - min.truncate()) / size;
                [p.x, p.y, p.z, uv.x, 1.0 - uv.y]
            })
            .collect();
        // From the front, only geometry at or ahead of the screen plane can cover it.
        let occluders = body_indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|triangle| triangle.map(position))
            .filter(|triangle| triangle.iter().any(|vertex| vertex.z >= min.z))
            .collect();

        Ok(Self {
            vertices,
            min,
            max,
            occluders,
        })
    }

    pub(crate) fn hits_button(
        &self,
        view_projection: Mat4,
        position: Vec2,
        viewport: Vec2,
    ) -> bool {
        self.hit_uv(view_projection, position, viewport)
            .is_some_and(|uv| uv.cmpge(BUTTON_MIN).all() && uv.cmple(BUTTON_MAX).all())
    }

    pub(crate) fn hit_uv(
        &self,
        view_projection: Mat4,
        position: Vec2,
        viewport: Vec2,
    ) -> Option<Vec2> {
        if position.cmplt(Vec2::ZERO).any() || position.cmpge(viewport).any() {
            return None;
        }
        let ndc = position / viewport * Vec2::new(2.0, -2.0) + Vec2::new(-1.0, 1.0);
        let inverse = view_projection.inverse();
        let near = inverse.project_point3(ndc.extend(0.0));
        let far = inverse.project_point3(ndc.extend(1.0));
        let direction = (far - near).normalize();
        if direction.z >= 0.0 {
            return None;
        }
        let distance = (self.min.z - near.z) / direction.z;
        if !(0.0..=(far - near).length()).contains(&distance) {
            return None;
        }
        let point = (near + direction * distance).truncate();
        let uv = (point - self.min.truncate()) / (self.max - self.min).truncate();
        let uv = Vec2::new(uv.x, 1.0 - uv.y);
        if uv.cmplt(Vec2::ZERO).any() || uv.cmpgt(Vec2::ONE).any() {
            return None;
        }

        if self.occluders.iter().any(|&triangle| {
            ray_distance(near, direction, triangle).is_some_and(|hit| hit <= distance + 1e-4)
        }) {
            return None;
        }
        Some(uv)
    }
}

pub(crate) fn ray_distance(origin: Vec3, direction: Vec3, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let ab = b - a;
    let ac = c - a;
    let cross = direction.cross(ac);
    let determinant = ab.dot(cross);
    if determinant.abs() < 1e-6 {
        return None;
    }
    let offset = origin - a;
    let u = offset.dot(cross) / determinant;
    let v = direction.dot(offset.cross(ab)) / determinant;
    let distance = ac.dot(offset.cross(ab)) / determinant;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && distance >= 0.0).then_some(distance)
}

pub(crate) struct DeviceScreen {
    pub(crate) surface: ScreenSurface,
    front_buffer: wgpu::Buffer,
    texture: wgpu::TextureView,
    texture_bind_group: wgpu::BindGroup,
    texture_pipeline: wgpu::RenderPipeline,
    ui_pipeline: wgpu::RenderPipeline,
    ui_buffer: wgpu::Buffer,
    on: bool,
    pressed: bool,
    dirty: bool,
}

impl DeviceScreen {
    pub(crate) fn new(
        surface: ScreenSurface,
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        camera_layout: &wgpu::BindGroupLayout,
        surface_format: wgpu::TextureFormat,
    ) -> Self {
        let front_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Front glass vertices"),
            contents: bytemuck::cast_slice(&surface.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let texture = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("RANA-16 display texture"),
                size: wgpu::Extent3d {
                    width: WIDTH,
                    height: HEIGHT,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: TEXTURE_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Display sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Display texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let texture_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Display texture bindings"),
            layout: &texture_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&texture),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Front glass pipeline layout"),
            bind_group_layouts: &[Some(camera_layout), Some(&texture_layout)],
            ..Default::default()
        });
        let encode_srgb = if surface_format.is_srgb() { 0.0 } else { 1.0 };
        let texture_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Front glass pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("screen_vertex"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<[f32; 5]>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("screen_fragment"),
                targets: &[Some(surface_format.into())],
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &[("encode_srgb", encode_srgb)],
                    ..Default::default()
                },
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLE_COUNT,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        let ui_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Display UI pipeline"),
            layout: None,
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("ui_vertex"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<UiVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x3],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("ui_fragment"),
                targets: &[Some(TEXTURE_FORMAT.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let ui_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Display UI vertices"),
            size: (UI_VERTEX_CAPACITY * size_of::<UiVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            surface,
            front_buffer,
            texture,
            texture_bind_group,
            texture_pipeline,
            ui_pipeline,
            ui_buffer,
            on: false,
            pressed: false,
            dirty: true,
        }
    }

    pub(crate) fn set_pressed(&mut self, pressed: bool) -> bool {
        let changed = pressed != self.pressed;
        self.pressed = pressed;
        self.dirty |= changed;
        changed
    }

    pub(crate) fn is_pressed(&self) -> bool {
        self.pressed
    }

    pub(crate) fn activate(&mut self) {
        self.on = !self.on;
        self.dirty = true;
    }

    pub(crate) fn paint(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder) {
        if !self.dirty {
            return;
        }
        let vertices = button_vertices(self.on, self.pressed);
        queue.write_buffer(&self.ui_buffer, 0, bytemuck::cast_slice(&vertices));
        let attachments = [Some(wgpu::RenderPassColorAttachment {
            view: &self.texture,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color {
                    r: 0.012,
                    g: 0.020,
                    b: 0.034,
                    a: 1.0,
                }),
                store: wgpu::StoreOp::Store,
            },
        })];
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Paint device screen"),
            color_attachments: &attachments,
            ..Default::default()
        });
        pass.set_pipeline(&self.ui_pipeline);
        pass.set_vertex_buffer(0, self.ui_buffer.slice(..));
        pass.draw(0..vertices.len() as u32, 0..1);
        self.dirty = false;
    }

    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, camera: &wgpu::BindGroup) {
        pass.set_pipeline(&self.texture_pipeline);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, &self.texture_bind_group, &[]);
        pass.set_vertex_buffer(0, self.front_buffer.slice(..));
        pass.draw(0..self.surface.vertices.len() as u32, 0..1);
    }
}

type UiVertex = [f32; 5];

fn button_vertices(on: bool, pressed: bool) -> Vec<UiVertex> {
    let mut vertices = Vec::new();
    let size = Vec2::new(WIDTH as f32, HEIGHT as f32);
    let min = BUTTON_MIN * size;
    let max = BUTTON_MAX * size;
    let (label, border, fill) = if on {
        (LABEL_ON, [0.24, 0.60, 0.44], [0.03, 0.20, 0.12])
    } else {
        (LABEL_OFF, [0.29, 0.48, 0.69], [0.09, 0.16, 0.25])
    };
    let fill = if pressed {
        fill.map(|value| value * 0.45)
    } else {
        fill
    };
    let inset = Vec2::splat(4.0);
    add_rect(&mut vertices, min, max, border);
    add_rect(&mut vertices, min + inset, max - inset, fill);

    let scale = 6.0;
    let label_size = Vec2::new((label.len() * 6 - 1) as f32, 7.0) * scale;
    let start = (min + max - label_size) * 0.5;
    for (index, &letter) in label.iter().enumerate() {
        for (row, mask) in glyph(letter).into_iter().enumerate() {
            for column in 0..5 {
                if mask & (1 << (4 - column)) != 0 {
                    let pixel = start + Vec2::new((index * 6 + column) as f32, row as f32) * scale;
                    add_rect(
                        &mut vertices,
                        pixel,
                        pixel + Vec2::splat(scale),
                        [0.91, 0.95, 0.99],
                    );
                }
            }
        }
    }
    vertices
}

fn add_rect(vertices: &mut Vec<UiVertex>, min: Vec2, max: Vec2, [r, g, b]: [f32; 3]) {
    let pixel_to_clip = Vec2::new(2.0 / WIDTH as f32, -2.0 / HEIGHT as f32);
    let corners = [min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)];
    for index in [0, 1, 2, 0, 2, 3] {
        let clip = corners[index] * pixel_to_clip + Vec2::new(-1.0, 1.0);
        vertices.push([clip.x, clip.y, r, g, b]);
    }
}

fn glyph(letter: u8) -> [u8; 7] {
    match letter {
        b'T' => [31, 4, 4, 4, 4, 4, 4],
        b'U' => [17, 17, 17, 17, 17, 17, 14],
        b'R' => [30, 17, 17, 30, 20, 18, 17],
        b'N' => [17, 25, 25, 21, 19, 19, 17],
        b'O' => [14, 17, 17, 17, 17, 17, 14],
        b'F' => [31, 16, 16, 30, 16, 16, 16],
        _ => [0; 7],
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use crate::{mesh::DeviceMesh, orbit::OrbitCamera};

    use super::*;

    fn to_pixel(world: Vec3, view_projection: Mat4, viewport: Vec2) -> Vec2 {
        let clip = view_projection.project_point3(world).truncate();
        (clip * Vec2::new(0.5, -0.5) + Vec2::splat(0.5)) * viewport
    }

    #[test]
    fn picks_the_glass_button_at_an_angle_and_rejects_bezel_and_rear_hits() {
        let mut mesh = DeviceMesh::load().unwrap();
        assert_eq!(mesh.screen.min, Vec3::new(-45.0, 7.5, 0.0));
        assert_eq!(mesh.screen.max, Vec3::new(45.0, 67.5, 0.0));
        let button = (mesh.screen.min + mesh.screen.max) * 0.5;
        let viewport = Vec2::new(800.0, 540.0);
        let mut camera = OrbitCamera::new(
            mesh.bounds.0,
            mesh.bounds.1,
            mesh.screen.min,
            mesh.screen.max,
        );
        camera.orbit(Vec2::new(-viewport.x / 8.0, 60.0), viewport);
        let angled = camera.view_projection(viewport);
        let button_pixel = to_pixel(button, angled, viewport);
        assert!(mesh.screen.hits_button(angled, button_pixel, viewport));
        let bezel = to_pixel(Vec3::new(47.0, button.y, 0.0), angled, viewport);
        assert!(!mesh.screen.hits_button(angled, bezel, viewport));

        mesh.screen.occluders.push([
            Vec3::new(-10.0, 28.0, 1.0),
            Vec3::new(10.0, 28.0, 1.0),
            Vec3::new(0.0, 48.0, 1.0),
        ]);
        assert!(!mesh.screen.hits_button(angled, button_pixel, viewport));

        camera.orbit(Vec2::new(-viewport.x * FRAC_PI_2, 0.0), viewport);
        let rear = camera.view_projection(viewport);
        let button_pixel = to_pixel(button, rear, viewport);
        assert!(!mesh.screen.hits_button(rear, button_pixel, viewport));
    }
}
