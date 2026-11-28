mod orbit;

use std::sync::Arc;

use glam::{Vec2, Vec3};
use log::info;
use web_time::Instant;
use wgpu::util::DeviceExt;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalPosition,
    event::*,
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::Window,
};

use orbit::{OrbitCamera, OrbitDrag};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
use winit::platform::web::EventLoopExtWebSys;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
const SHADOW_MAP_SIZE: u32 = 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
enum PointerId {
    Mouse,
    Touch(u64),
}

pub struct State {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    depth_view: Option<wgpu::TextureView>,
    shadow_view: wgpu::TextureView,
    shadow_pipeline: wgpu::RenderPipeline,
    shadow_bind_group: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
    camera: OrbitCamera,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    pointer: Option<(PointerId, OrbitDrag)>,
    cursor: Option<PhysicalPosition<f64>>,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    index_count: u32,
}

impl State {
    pub async fn new(window: Arc<Window>) -> anyhow::Result<Self> {
        let asset = gltf::Gltf::from_slice(include_bytes!("../../../CAD/RANA16.glb"))?;
        let blob = asset
            .blob
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("Missing embedded GLB data"))?;

        let mesh = asset
            .meshes()
            .find(|mesh| mesh.name() == Some("RANA-16 v5"))
            .ok_or_else(|| anyhow::anyhow!("Mesh not found"))?;

        let mut vertices = Vec::<[f32; 10]>::new();
        let mut indices = Vec::<u32>::new();
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);

        for primitive in mesh.primitives() {
            if primitive.mode() != gltf::mesh::Mode::Triangles {
                anyhow::bail!("Expected a triangle list for each device mesh primitive");
            }

            let material = primitive.material();
            let base_color = material.pbr_metallic_roughness().base_color_factor();
            info!(
                "Primitive {} material {} base RGBA: {:?}",
                primitive.index(),
                material.name().unwrap_or("unnamed"),
                base_color
            );

            let reader = primitive.reader(|_| Some(blob));
            let base_vertex = u32::try_from(vertices.len())?;
            let primitive_positions = reader
                .read_positions()
                .ok_or_else(|| anyhow::anyhow!("Primitive has no positions"))?;
            let primitive_normals = reader
                .read_normals()
                .ok_or_else(|| anyhow::anyhow!("Primitive has no normals"))?;
            if primitive_positions.len() != primitive_normals.len() {
                anyhow::bail!(
                    "Primitive {} position and normal counts differ",
                    primitive.index()
                );
            }

            let primitive_indices = reader
                .read_indices()
                .ok_or_else(|| anyhow::anyhow!("Primitive has no indices"))?
                .into_u32();

            let [r, g, b, a] = base_color;
            for ([x, y, z], [nx, ny, nz]) in primitive_positions.zip(primitive_normals) {
                let position = Vec3::new(x, y, z);
                min = min.min(position);
                max = max.max(position);
                vertices.push([x, y, z, r, g, b, a, nx, ny, nz]);
            }
            for index in primitive_indices {
                let combined_index = base_vertex
                    .checked_add(index)
                    .ok_or_else(|| anyhow::anyhow!("Combined vertex index exceeds u32"))?;
                indices.push(combined_index);
            }
        }

        if indices.is_empty() {
            anyhow::bail!("Device mesh has no indexed triangles");
        }

        let index_count = u32::try_from(indices.len())?;
        let camera = OrbitCamera::new(min, max);

        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(Arc::clone(&window))?;
        let options = wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        };
        let adapter = instance.request_adapter(&options).await?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await?;

        let source = include_str!("triangle.wgsl");

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("RANA-16 device shader"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let config = surface
            .get_default_config(
                &adapter,
                window.inner_size().width,
                window.inner_size().height,
            )
            .ok_or_else(|| anyhow::anyhow!("The selected adapter does not support this surface"))?;

        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("RANA-16 vertices"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        info!("Vertex buffer size: {} bytes", vertex_buffer.size());

        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("RANA-16 indices"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        let attributes = [
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 0,
                shader_location: 0,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: std::mem::size_of::<[f32; 3]>() as wgpu::BufferAddress,
                shader_location: 1,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: std::mem::size_of::<[f32; 7]>() as wgpu::BufferAddress,
                shader_location: 2,
            },
        ];

        let buffer_layouts = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<[f32; 10]>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attributes,
        })];

        let vertex = wgpu::VertexState {
            module: &shader,
            entry_point: Some("project_front"),
            buffers: &buffer_layouts,
            compilation_options: Default::default(),
        };

        let targets = [Some(wgpu::ColorTargetState {
            format: config.format,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        })];

        let encode_srgb = if config.format.is_srgb() { 0.0 } else { 1.0 };
        let fragment_constants = [("encode_srgb", encode_srgb)];
        let fragment = wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fragment_main"),
            targets: &targets,
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &fragment_constants,
                ..Default::default()
            },
        };

        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Camera layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(64),
                },
                count: None,
            }],
        });
        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Camera view projection"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Camera bindings"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Shadow map layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let mesh_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Device mesh layout"),
            bind_group_layouts: &[Some(&camera_layout), Some(&shadow_layout)],
            ..Default::default()
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("RANA-16 mesh pipeline"),
            layout: Some(&mesh_layout),
            vertex,
            fragment: Some(fragment),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });

        let shadow_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("RANA-16 shadow map"),
            size: wgpu::Extent3d {
                width: SHADOW_MAP_SIZE,
                height: SHADOW_MAP_SIZE,
                depth_or_array_layers: 1,
            },
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            mip_level_count: 1,
            sample_count: 1,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_view = shadow_texture.create_view(&Default::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("RANA-16 shadow comparison sampler"),
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let shadow_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("RANA-16 shadow map bindings"),
            layout: &shadow_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });
        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("RANA-16 shadow depth pipeline"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("shadow_vertex"),
                buffers: &buffer_layouts,
                compilation_options: Default::default(),
            },
            fragment: None,
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: 1,
                    slope_scale: 1.0,
                    clamp: 0.0,
                },
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });

        let size = window.inner_size();
        let mut state = Self {
            window,
            surface,
            device,
            queue,
            config,
            depth_view: None,
            shadow_view,
            shadow_pipeline,
            shadow_bind_group,
            pipeline,
            camera,
            camera_buffer,
            camera_bind_group,
            pointer: None,
            cursor: None,
            vertex_buffer,
            index_buffer,
            index_count,
        };
        info!("Shadow map size: {:?}", state.shadow_view.texture().size());
        state.resize(size.width, size.height);

        log::info!("adapter: {:?}", adapter);
        Ok(state)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width != self.config.width || height != self.config.height {
            self.cancel_pointer();
            self.cursor = None;
        }
        if width > 0 && height > 0 {
            log::info!("width: {:?}, height: {:?}", width, height);
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);

            let depth_texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Frame depth"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                mip_level_count: 1,
                sample_count: 1,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            info!("Depth texture size: {:?}", depth_texture.size());
            self.depth_view = Some(depth_texture.create_view(&Default::default()));

            self.window.request_redraw();
        } else {
            self.depth_view = None;
        }
    }

    fn viewport(&self) -> Vec2 {
        Vec2::new(self.config.width as f32, self.config.height as f32)
    }

    fn logical_position(&self, position: PhysicalPosition<f64>) -> Vec2 {
        let position = position.to_logical::<f32>(self.window.scale_factor());
        Vec2::new(position.x, position.y)
    }

    fn begin_pointer(&mut self, pointer: PointerId, position: PhysicalPosition<f64>) {
        if self.pointer.is_some() || self.depth_view.is_none() {
            return;
        }

        self.camera.interrupt_return();
        self.pointer = Some((pointer, OrbitDrag::new(self.logical_position(position))));
    }

    fn move_pointer(&mut self, pointer: PointerId, position: PhysicalPosition<f64>) {
        let position = self.logical_position(position);
        let Some((active, drag)) = &mut self.pointer else {
            return;
        };
        if *active == pointer
            && let Some(delta) = drag.moved_to(position)
        {
            let logical_viewport = self.viewport() / self.window.scale_factor() as f32;
            self.camera.orbit(delta, logical_viewport);
            self.window.request_redraw();
        }
    }

    fn end_pointer(&mut self, pointer: PointerId, position: PhysicalPosition<f64>) {
        if self
            .pointer
            .as_ref()
            .is_some_and(|(active, _)| *active == pointer)
        {
            self.move_pointer(pointer, position);
            self.cancel_pointer();
        }
    }

    fn cancel_pointer(&mut self) {
        if self.pointer.take().is_some() {
            self.camera.return_to_front(Instant::now());
            self.window.request_redraw();
        }
    }

    pub fn render(&mut self) {
        let Some(depth_view) = self.depth_view.as_ref() else {
            return;
        };

        if self.camera.advance(Instant::now()) {
            self.window.request_redraw();
        }
        let view_projection = self.camera.view_projection(self.viewport()).to_cols_array();
        self.queue.write_buffer(
            &self.camera_buffer,
            0,
            bytemuck::cast_slice(&view_projection),
        );

        let clear_color = wgpu::Color::GREEN;
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            status => {
                log::warn!("Skipping redraw: {status:?}");
                return;
            }
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let descriptor = wgpu::CommandEncoderDescriptor {
            label: Some("RANA-16 frame"),
        };

        let mut encoder = self.device.create_command_encoder(&descriptor);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Shadow depth pass"),
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });

            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.index_count, 0, 0..1);
        }

        let color_attachment = wgpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(clear_color),
                store: wgpu::StoreOp::Store,
            },
        };

        {
            let attachments = [Some(color_attachment)];

            let descriptor = wgpu::RenderPassDescriptor {
                label: Some("Camera pass"),
                color_attachments: &attachments,
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            };

            let mut pass = encoder.begin_render_pass(&descriptor);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.camera_bind_group, &[]);
            pass.set_bind_group(1, &self.shadow_bind_group, &[]);
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.index_count, 0, 0..1);
        }

        let commands = encoder.finish();
        self.queue.submit([commands]);
        self.queue.present(frame);
    }
}

pub struct App {
    #[cfg(target_arch = "wasm32")]
    proxy: Option<winit::event_loop::EventLoopProxy<State>>,
    state: Option<State>,
}

impl App {
    pub fn new(#[cfg(target_arch = "wasm32")] event_loop: &EventLoop<State>) -> Self {
        #[cfg(target_arch = "wasm32")]
        let proxy = Some(event_loop.create_proxy());
        Self {
            state: None,
            #[cfg(target_arch = "wasm32")]
            proxy,
        }
    }
}

impl ApplicationHandler<State> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        #[allow(unused_mut)]
        let mut window_attributes = Window::default_attributes();

        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen::JsCast;
            use winit::platform::web::WindowAttributesExtWebSys;

            const CANVAS_ID: &str = "canvas";

            let window = wgpu::web_sys::window().unwrap_throw();
            let document = window.document().unwrap_throw();
            let canvas = document.get_element_by_id(CANVAS_ID).unwrap_throw();
            let html_canvas_element = canvas.unchecked_into();
            window_attributes = window_attributes
                .with_canvas(Some(html_canvas_element))
                .with_prevent_default(false);
        }

        let window = Arc::new(event_loop.create_window(window_attributes).unwrap());

        #[cfg(not(target_arch = "wasm32"))]
        {
            // If we are not on web we can use pollster to
            // await the
            self.state = Some(pollster::block_on(State::new(window)).unwrap());
        }

        #[cfg(target_arch = "wasm32")]
        {
            // Run the future asynchronously and use the
            // proxy to send the results to the event loop
            if let Some(proxy) = self.proxy.take() {
                wasm_bindgen_futures::spawn_local(async move {
                    assert!(
                        proxy
                            .send_event(
                                State::new(window)
                                    .await
                                    .expect("Unable to create canvas!!!")
                            )
                            .is_ok()
                    )
                });
            }
        }
    }

    #[allow(unused_mut)]
    fn user_event(&mut self, _event_loop: &ActiveEventLoop, mut event: State) {
        #[cfg(target_arch = "wasm32")]
        {
            event.window.request_redraw();
            event.resize(
                event.window.inner_size().width,
                event.window.inner_size().height,
            );
        }
        self.state = Some(event);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        let state = match &mut self.state {
            Some(canvas) => canvas,
            None => return,
        };

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => state.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                state.render();
            }
            WindowEvent::CursorMoved { position, .. } => {
                state.cursor = Some(position);
                state.move_pointer(PointerId::Mouse, position);
            }
            WindowEvent::CursorLeft { .. } => {
                state.cursor = None;
                if matches!(state.pointer, Some((PointerId::Mouse, _))) {
                    state.cancel_pointer();
                }
            }
            WindowEvent::MouseInput {
                state: button_state,
                button: MouseButton::Left,
                ..
            } => {
                if let Some(position) = state.cursor {
                    if button_state.is_pressed() {
                        state.begin_pointer(PointerId::Mouse, position);
                    } else {
                        state.end_pointer(PointerId::Mouse, position);
                    }
                }
            }
            WindowEvent::Touch(touch) => {
                let pointer = PointerId::Touch(touch.id);
                match touch.phase {
                    TouchPhase::Started => state.begin_pointer(pointer, touch.location),
                    TouchPhase::Moved => state.move_pointer(pointer, touch.location),
                    TouchPhase::Ended => state.end_pointer(pointer, touch.location),
                    TouchPhase::Cancelled => {
                        if state
                            .pointer
                            .as_ref()
                            .is_some_and(|(active, _)| *active == pointer)
                        {
                            state.cancel_pointer();
                        }
                    }
                }
            }
            WindowEvent::Focused(false) => state.cancel_pointer(),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state,
                        ..
                    },
                ..
            } => match (code, state.is_pressed()) {
                (KeyCode::Escape, true) => event_loop.exit(),
                _ => {}
            },
            _ => {}
        }
    }
}

pub fn run() -> anyhow::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        env_logger::init();
    }
    #[cfg(target_arch = "wasm32")]
    {
        console_log::init_with_level(log::Level::Info).unwrap_throw();
    }

    let event_loop = EventLoop::with_user_event().build()?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut app = App::new();
        event_loop.run_app(&mut app)?;
    }
    #[cfg(target_arch = "wasm32")]
    {
        let app = App::new(&event_loop);
        event_loop.spawn_app(app);
    }

    Ok(())
}

/// Starts the renderer after the React host has mounted its canvas.
///
/// The web build intentionally does not use `#[wasm_bindgen(start)]`: React
/// controls when the component is mounted, so the JavaScript host calls this
/// function once its `<canvas id="canvas">` is present in the document.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn start() -> Result<(), wasm_bindgen::JsValue> {
    console_error_panic_hook::set_once();
    run().unwrap_throw();

    Ok(())
}
