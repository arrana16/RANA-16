mod controls;
mod mesh;
mod orbit;
mod screen;

use std::sync::Arc;

use glam::Vec2;
use log::info;
use web_time::Instant;
use wgpu::util::DeviceExt;
use winit::{
    application::ApplicationHandler,
    dpi::{PhysicalPosition, PhysicalSize},
    event::*,
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::Window,
};

use mesh::{CONTROL_NAMES, ControlMesh, DeviceMesh};
use orbit::{OrbitCamera, OrbitDrag};
use screen::DeviceScreen;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
use winit::platform::web::{EventLoopExtWebSys, WindowExtWebSys};

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
const SHADOW_MAP_SIZE: u32 = 2048;
const SAMPLE_COUNT: u32 = 4;

fn surface_size(window: &Window) -> PhysicalSize<u32> {
    #[cfg(target_arch = "wasm32")]
    if let Some(canvas) = window.canvas() {
        // Match the scale factor winit applies to pointer input on the web.
        return winit::dpi::LogicalSize::new(canvas.client_width(), canvas.client_height())
            .to_physical(window.scale_factor());
    }
    window.inner_size()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PointerId {
    Mouse,
    Touch(u64),
}

struct PointerGesture {
    id: PointerId,
    drag: OrbitDrag,
    started_on_button: bool,
    started_on_screen: bool,
    control: Option<usize>,
    slider_grab: f32,
    started_outside: bool,
}

// Only an intentional click changes focus: drags still orbit the device.
fn click_focus_target(
    focused: bool,
    started_on_screen: bool,
    ended_on_screen: bool,
    dragged: bool,
) -> Option<bool> {
    if dragged {
        None
    } else if !focused && started_on_screen && ended_on_screen {
        Some(true)
    } else if focused && !started_on_screen && !ended_on_screen {
        Some(false)
    } else {
        None
    }
}

pub struct State {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    background: wgpu::Color,
    depth_view: Option<wgpu::TextureView>,
    multisample_view: Option<wgpu::TextureView>,
    shadow_view: wgpu::TextureView,
    shadow_pipeline: wgpu::RenderPipeline,
    shadow_bind_group: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
    background_pipeline: wgpu::RenderPipeline,
    camera: OrbitCamera,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    pointer: Option<PointerGesture>,
    cursor: Option<PhysicalPosition<f64>>,
    screen: DeviceScreen,
    screen_key: Option<KeyCode>,
    controls: Vec<ControlMesh>,
    control_animations: Vec<controls::PressAnimation>,
    slider_value: f32,
    slider_animation: Option<(f32, f32, Instant)>,
    control_amounts: Vec<f32>,
    hit_triangles: Vec<([glam::Vec3; 3], Option<usize>)>,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    index_count: u32,
    body_index_count: u32,
    // Opt-in benchmark renders continuously for a bounded interval.
    benchmark_end: Option<Instant>,
    #[cfg(target_arch = "wasm32")]
    inspection_turn_start: Option<Instant>,
    #[cfg(target_arch = "wasm32")]
    benchmark_frames: u32,
}

impl State {
    pub async fn new(window: Arc<Window>) -> anyhow::Result<Self> {
        let mesh = DeviceMesh::load()?;
        let index_count = u32::try_from(mesh.indices.len())?;
        let screen_bounds = mesh.screen.bounds();
        #[allow(unused_mut)]
        let mut camera = OrbitCamera::new(
            mesh.bounds.0,
            mesh.bounds.1,
            screen_bounds.0,
            screen_bounds.1,
        );
        #[cfg(target_arch = "wasm32")]
        let query = web_sys::window()
            .and_then(|window| window.location().search().ok())
            .unwrap_or_default();
        #[cfg(target_arch = "wasm32")]
        if let Some(view) = query
            .trim_start_matches('?')
            .split('&')
            .find_map(|parameter| parameter.strip_prefix("inspection="))
        {
            camera.inspection_view(view);
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(scale) = query
            .trim_start_matches('?')
            .split('&')
            .find_map(|parameter| parameter.strip_prefix("inspection_zoom="))
            .and_then(|value| value.parse::<f32>().ok())
        {
            camera.set_inspection_scale(scale);
        }
        #[cfg(target_arch = "wasm32")]
        let benchmark_end = query
            .trim_start_matches('?')
            .split('&')
            .any(|p| p == "benchmark=1")
            .then(|| Instant::now() + std::time::Duration::from_secs(12));
        #[cfg(not(target_arch = "wasm32"))]
        let benchmark_end = None;

        #[cfg(target_arch = "wasm32")]
        let inspection_turn = query
            .trim_start_matches('?')
            .split('&')
            .any(|p| p == "inspection=orbit");

        #[allow(unused_mut)]
        let mut instance_options = wgpu::InstanceDescriptor::new_without_display_handle();
        // A diagnostic override makes the WebGL fallback reproducible in a
        // browser that also supports WebGPU.
        #[cfg(target_arch = "wasm32")]
        if query
            .trim_start_matches('?')
            .split('&')
            .any(|p| p == "backend=webgl")
        {
            instance_options.backends = wgpu::Backends::GL;
        }
        let instance = wgpu::Instance::new(instance_options);
        let surface = instance.create_surface(Arc::clone(&window))?;
        let options = wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        };
        let adapter = instance.request_adapter(&options).await?;
        let required_limits = if adapter.get_info().backend == wgpu::Backend::Gl {
            // WebGL has no compute support, unlike the default WebGPU limits.
            wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits())
        } else {
            wgpu::Limits::default()
        };
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_limits,
                ..Default::default()
            })
            .await?;

        let source = include_str!("triangle.wgsl");

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("RANA-16 device shader"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let size = surface_size(&window);
        #[allow(unused_mut)]
        let mut config = surface
            .get_default_config(&adapter, size.width, size.height)
            .ok_or_else(|| anyhow::anyhow!("The selected adapter does not support this surface"))?;
        // The web host supplies the backdrop. Premultiplied alpha keeps the
        // rendered device and its translucent cast shadow composited over it.
        #[cfg(target_arch = "wasm32")]
        let transparent_background = {
            if adapter.get_info().backend == wgpu::Backend::BrowserWebGpu {
                // wgpu's web backend accepts this mode even though its capability
                // list currently reports only opaque. WebGL's context is already
                // created with a premultiplied alpha channel.
                config.alpha_mode = wgpu::CompositeAlphaMode::PreMultiplied;
            }
            true
        };
        #[cfg(not(target_arch = "wasm32"))]
        let transparent_background = false;

        // Retain the neutral background if a surface cannot composite alpha.
        let background_channel = |value: u8| {
            let srgb = f64::from(value) / 255.0;
            if config.format.is_srgb() {
                ((srgb + 0.055) / 1.055).powf(2.4)
            } else {
                srgb
            }
        };
        let background = if transparent_background {
            wgpu::Color::TRANSPARENT
        } else {
            wgpu::Color {
                r: background_channel(230),
                g: background_channel(228),
                b: background_channel(222),
                a: 1.0,
            }
        };

        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("RANA-16 vertices"),
            contents: bytemuck::cast_slice(&mesh.vertices),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        info!("Vertex buffer size: {} bytes", vertex_buffer.size());

        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("RANA-16 indices"),
            contents: bytemuck::cast_slice(&mesh.indices),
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
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: std::mem::size_of::<[f32; 10]>() as wgpu::BufferAddress,
                shader_location: 3,
            },
        ];

        let buffer_layouts = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<mesh::MeshVertex>() as wgpu::BufferAddress,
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
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(160),
                },
                count: None,
            }],
        });
        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Camera view projection"),
            size: 160,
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
            multisample: wgpu::MultisampleState {
                count: SAMPLE_COUNT,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        let background_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Background shadow pipeline"),
            layout: Some(&mesh_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("background_vertex"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("background_fragment"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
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
        let screen =
            DeviceScreen::new(mesh.screen, &device, &shader, &camera_layout, config.format);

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
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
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
        let shadow_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Shadow pipeline layout"),
                bind_group_layouts: &[Some(&camera_layout)],
                ..Default::default()
            });
        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("RANA-16 shadow depth pipeline"),
            layout: Some(&shadow_pipeline_layout),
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

        let size = surface_size(&window);
        let mut state = Self {
            window,
            surface,
            device,
            queue,
            config,
            background,
            depth_view: None,
            multisample_view: None,
            shadow_view,
            shadow_pipeline,
            shadow_bind_group,
            pipeline,
            background_pipeline,
            camera,
            camera_buffer,
            camera_bind_group,
            pointer: None,
            cursor: None,
            screen,
            screen_key: None,
            controls: mesh.controls,
            control_animations: (0..CONTROL_NAMES.len())
                .map(|_| controls::PressAnimation::default())
                .collect(),
            slider_value: 1.0,
            slider_animation: None,
            control_amounts: vec![0.0; CONTROL_NAMES.len()],
            hit_triangles: mesh.hit_triangles,
            vertex_buffer,
            index_buffer,
            index_count,
            body_index_count: mesh.body_index_count,
            benchmark_end,
            #[cfg(target_arch = "wasm32")]
            inspection_turn_start: inspection_turn.then(Instant::now),
            #[cfg(target_arch = "wasm32")]
            benchmark_frames: 0,
        };
        info!("Shadow map size: {:?}", state.shadow_view.texture().size());
        state.update_control_geometry(controls::SLIDER, 0.0);
        state.resize(size.width, size.height);

        log::info!("adapter: {:?}", adapter);
        Ok(state)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let logical_width = width as f64 / self.window.scale_factor();
        self.camera
            .set_portrait_phone(logical_width <= 600.0 && width < height);
        if width == self.config.width && height == self.config.height {
            if self.depth_view.is_some() {
                return;
            }
        } else {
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
                sample_count: SAMPLE_COUNT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            info!("Depth texture size: {:?}", depth_texture.size());
            self.depth_view = Some(depth_texture.create_view(&Default::default()));
            let color_texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Multisampled frame color"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: SAMPLE_COUNT,
                dimension: wgpu::TextureDimension::D2,
                format: self.config.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            self.multisample_view = Some(color_texture.create_view(&Default::default()));

            self.window.request_redraw();
        } else {
            self.depth_view = None;
            self.multisample_view = None;
        }
    }

    fn resize_surface(&mut self) {
        let size = surface_size(&self.window);
        self.resize(size.width, size.height);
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

        #[cfg(target_arch = "wasm32")]
        {
            self.inspection_turn_start = None;
        }
        self.camera.interrupt_return();
        self.screen_key = None;
        let control = self.hit_control(position);
        let started_outside = self.hit_device(position).is_none();
        let started_on_screen = self.hits_screen(position);
        let started_on_button = self.camera.is_focused() && self.hits_screen_button(position);
        if control == Some(controls::SLIDER) {
            self.slider_animation = None;
        }
        let slider_grab = if control == Some(controls::SLIDER) {
            self.pointer_front(position)
                .map(|point| point.y - (-65.0 + controls::slider_offset(self.slider_value)))
                .unwrap_or(0.0)
        } else {
            0.0
        };
        self.pointer = Some(PointerGesture {
            id: pointer,
            drag: OrbitDrag::new(self.logical_position(position)),
            started_on_button,
            started_on_screen,
            control,
            slider_grab,
            started_outside,
        });
        if let Some(control) = control {
            if control != controls::SLIDER && !self.camera.is_focused() {
                self.camera.set_controls_view(true, Instant::now());
            }
            self.set_control_pressed(control, true, false);
        }
        self.show_screen_pressed(started_on_button);
    }

    fn move_pointer(&mut self, pointer: PointerId, position: PhysicalPosition<f64>) {
        let logical_position = self.logical_position(position);
        let Some(gesture) = self
            .pointer
            .as_mut()
            .filter(|gesture| gesture.id == pointer)
        else {
            return;
        };
        if let Some(control) = gesture.control {
            let slider_grab = gesture.slider_grab;
            if control == controls::SLIDER {
                if let Some(point) = self.pointer_front(position) {
                    self.set_slider_value(controls::slider_value(point.y - slider_grab));
                }
            }
            return;
        }
        if let Some(delta) = gesture.drag.moved_to(logical_position) {
            self.screen.set_pressed(false);
            let logical_viewport = self.viewport() / self.window.scale_factor() as f32;
            self.camera.orbit(delta, logical_viewport);
            self.window.request_redraw();
        } else if gesture.started_on_button {
            self.show_screen_pressed(self.hits_screen_button(position));
        }
    }

    fn end_pointer(&mut self, pointer: PointerId, position: PhysicalPosition<f64>) {
        if self.has_pointer(pointer) {
            self.move_pointer(pointer, position);
            let ended_on_screen = self.hits_screen(position);
            let ended_on_device = self.hit_device(position).is_some();
            let body_tap = self.pointer.as_ref().is_some_and(|gesture| {
                gesture.control.is_none()
                    && !gesture.started_outside
                    && !gesture.started_on_screen
                    && ended_on_device
                    && !ended_on_screen
                    && !gesture.drag.has_dragged()
            });
            let slider_gesture = self
                .pointer
                .as_ref()
                .is_some_and(|gesture| gesture.control == Some(controls::SLIDER));
            let focus_target = self.pointer.as_ref().and_then(|gesture| {
                if gesture.control.is_some() {
                    return None;
                }
                click_focus_target(
                    self.camera.is_focused(),
                    gesture.started_on_screen,
                    ended_on_screen,
                    gesture.drag.has_dragged(),
                )
            });
            let exit_controls = self.pointer.as_ref().is_some_and(|gesture| {
                gesture.started_outside
                    && !gesture.drag.has_dragged()
                    && self.hit_device(position).is_none()
            });
            if self.screen.is_pressed() {
                self.screen.activate();
            }
            let exit_with_top = self.pointer.as_ref().is_some_and(|gesture| {
                gesture.control == Some(controls::TOP)
                    && self.hit_control(position) == Some(controls::TOP)
            });
            self.finish_pointer(true);
            if exit_with_top {
                let now = Instant::now();
                self.camera.set_controls_view(false, now);
                self.camera.set_focused(false, now);
                self.window.request_redraw();
            }
            if body_tap || (slider_gesture && !self.camera.is_focused()) {
                let now = Instant::now();
                if self.camera.is_focused() {
                    self.camera.set_focused(false, now);
                }
                self.camera.set_controls_view(true, now);
                self.window.request_redraw();
            }
            if exit_controls {
                self.camera.set_controls_view(false, Instant::now());
                self.window.request_redraw();
            }
            if let Some(focused) = focus_target.filter(|_| !body_tap) {
                self.camera.set_focused(focused, Instant::now());
                self.window.request_redraw();
            }
        }
    }

    fn has_pointer(&self, pointer: PointerId) -> bool {
        self.pointer
            .as_ref()
            .is_some_and(|gesture| gesture.id == pointer)
    }

    fn cancel_pointer(&mut self) {
        self.finish_pointer(false);
    }

    fn finish_pointer(&mut self, released: bool) {
        if let Some(gesture) = self.pointer.take() {
            if let Some(control) = gesture.control {
                self.set_control_pressed(control, false, !released);
            }
            self.screen.set_pressed(false);
            self.camera.return_to_front(Instant::now());
            self.window.request_redraw();
        }
    }

    fn hit_control(&self, position: PhysicalPosition<f64>) -> Option<usize> {
        self.hit_device(position).flatten()
    }

    fn hit_device(&self, position: PhysicalPosition<f64>) -> Option<Option<usize>> {
        let viewport = self.viewport();
        let point = Vec2::new(position.x as f32, position.y as f32);
        if point.cmplt(Vec2::ZERO).any() || point.cmpge(viewport).any() {
            return None;
        }
        let ndc = point / viewport * Vec2::new(2.0, -2.0) + Vec2::new(-1.0, 1.0);
        let inverse = self.camera.view_projection(viewport).inverse();
        let near = inverse.project_point3(ndc.extend(0.0));
        let far = inverse.project_point3(ndc.extend(1.0));
        let direction = (far - near).normalize();
        self.hit_triangles
            .iter()
            .filter_map(|(triangle, control)| {
                let triangle = if *control == Some(controls::SLIDER) {
                    triangle.map(|point| {
                        point + glam::Vec3::Y * controls::slider_offset(self.slider_value)
                    })
                } else {
                    *triangle
                };
                screen::ray_distance(near, direction, triangle)
                    .filter(|distance| *distance <= (far - near).length())
                    .map(|distance| (distance, *control))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, control)| control)
    }

    fn pointer_front(&self, position: PhysicalPosition<f64>) -> Option<glam::Vec3> {
        let viewport = self.viewport();
        controls::pointer_on_front(
            self.camera.view_projection(viewport),
            viewport,
            Vec2::new(position.x as f32, position.y as f32),
        )
    }

    fn update_control_geometry(&self, control: usize, amount: f32) {
        let mesh = &self.controls[control];
        let transform = controls::control_transform(control, amount, self.slider_value);
        let mut vertices = mesh.vertices.clone();
        for vertex in &mut vertices {
            let point =
                transform.transform_point3(glam::Vec3::new(vertex[0], vertex[1], vertex[2]));
            let normal =
                transform.transform_vector3(glam::Vec3::new(vertex[7], vertex[8], vertex[9]));
            vertex[0..3].copy_from_slice(&point.to_array());
            vertex[7..10].copy_from_slice(&normal.to_array());
            if control < 4 {
                // A cap in the well receives less ambient light than the raised cap.
                for channel in &mut vertex[3..6] {
                    *channel *= 1.0 - 0.30 * amount;
                }
            }
        }
        self.queue.write_buffer(
            &self.vertex_buffer,
            mesh.offset,
            bytemuck::cast_slice(&vertices),
        );
    }

    fn animate_controls(&mut self, now: Instant) {
        for control in 0..self.control_animations.len() {
            if control == controls::SLIDER {
                continue;
            }
            let (amount, active) = self.control_animations[control].sample(now);
            if (self.control_amounts[control] - amount).abs() > 0.00001 {
                self.control_amounts[control] = amount;
                self.update_control_geometry(control, amount);
            }
            if active {
                self.window.request_redraw();
            }
        }
    }

    fn set_slider_value(&mut self, value: f32) {
        self.slider_animation = None;
        if (self.slider_value - value).abs() < 0.0001 {
            return;
        }
        self.slider_value = value;
        self.update_control_geometry(controls::SLIDER, 0.0);
        self.window.request_redraw();
        #[cfg(target_arch = "wasm32")]
        {
            let detail = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&detail, &"value".into(), &value.into());
            self.dispatch_control_event("rana-slider", &detail);
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn animate_slider_to(&mut self, value: f32) {
        if self
            .slider_animation
            .is_some_and(|(_, target, _)| (target - value).abs() < 0.001)
        {
            return;
        }
        if (self.slider_value - value).abs() < 0.001 {
            self.slider_animation = None;
            return;
        }
        self.slider_animation = Some((self.slider_value, value, Instant::now()));
        self.window.request_redraw();
    }

    fn advance_slider(&mut self, now: Instant) {
        let Some((from, target, start)) = self.slider_animation else {
            return;
        };
        let (value, active) =
            controls::slider_animation_value(from, target, now.duration_since(start).as_secs_f32());
        self.slider_value = value;
        self.update_control_geometry(controls::SLIDER, 0.0);
        if active {
            self.window.request_redraw();
        } else {
            self.slider_animation = None;
        }
    }

    fn set_control_pressed(&mut self, control: usize, pressed: bool, cancelled: bool) {
        if control != controls::SLIDER {
            if pressed {
                self.control_animations[control].press(Instant::now());
            } else {
                self.control_animations[control].release(Instant::now());
            }
        }
        self.window.request_redraw();
        #[cfg(target_arch = "wasm32")]
        {
            let detail = js_sys::Object::new();
            let _ =
                js_sys::Reflect::set(&detail, &"control".into(), &CONTROL_NAMES[control].into());
            let _ = js_sys::Reflect::set(&detail, &"pressed".into(), &pressed.into());
            let _ = js_sys::Reflect::set(&detail, &"cancelled".into(), &cancelled.into());
            self.dispatch_control_event("rana-control", &detail);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = cancelled;
        #[cfg(not(target_arch = "wasm32"))]
        log::info!(
            "Control {} {}",
            CONTROL_NAMES[control],
            if pressed { "pressed" } else { "released" }
        );
    }

    #[cfg(target_arch = "wasm32")]
    fn dispatch_control_event(&self, name: &str, detail: &js_sys::Object) {
        if let Some(canvas) = self.window.canvas() {
            let init = web_sys::CustomEventInit::new();
            init.set_detail(detail);
            if let Ok(event) = web_sys::CustomEvent::new_with_event_init_dict(name, &init) {
                let _ = canvas.dispatch_event(&event);
            }
        }
    }

    fn hits_screen_button(&self, position: PhysicalPosition<f64>) -> bool {
        let viewport = self.viewport();
        let position = Vec2::new(position.x as f32, position.y as f32);
        self.screen
            .surface
            .hits_button(self.camera.view_projection(viewport), position, viewport)
    }

    fn hits_screen(&self, position: PhysicalPosition<f64>) -> bool {
        let viewport = self.viewport();
        self.screen
            .surface
            .hit_uv(
                self.camera.view_projection(viewport),
                Vec2::new(position.x as f32, position.y as f32),
                viewport,
            )
            .is_some()
    }

    fn show_screen_pressed(&mut self, pressed: bool) {
        if self.screen.set_pressed(pressed) {
            self.window.request_redraw();
        }
    }

    fn screen_keyboard_input(&mut self, code: KeyCode, pressed: bool, repeat: bool) {
        if pressed && !repeat && self.pointer.is_none() && self.screen_key.is_none() {
            self.screen_key = Some(code);
            self.show_screen_pressed(true);
        } else if !pressed && self.screen_key == Some(code) {
            self.screen_key = None;
            self.show_screen_pressed(false);
            self.screen.activate();
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn update_html_screen(&self, projection: glam::Mat4) {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        let Some(screen) = document.get_element_by_id("device-html-screen") else {
            return;
        };
        let (min, max) = self.screen.surface.bounds();
        let origin = projection * glam::Vec4::new(min.x, max.y, min.z, 1.0);
        let x = projection * glam::Vec4::new((max.x - min.x) / 480.0, 0.0, 0.0, 0.0);
        let y = projection * glam::Vec4::new(0.0, (min.y - max.y) / 320.0, 0.0, 0.0);
        let viewport = self.viewport() / self.window.scale_factor() as f32;
        let project_x = |v: glam::Vec4| viewport.x * 0.5 * (v.x + v.w);
        let project_y = |v: glam::Vec4| viewport.y * 0.5 * (v.w - v.y);
        let a = project_x(x);
        let b = project_y(x);
        let c = project_x(y);
        let d = project_y(y);
        let e = project_x(origin);
        let f = project_y(origin);
        // The projected winding changes when the screen faces away from the camera.
        let winding = (a * origin.w - e * x.w) * (d * origin.w - f * y.w)
            - (b * origin.w - f * x.w) * (c * origin.w - e * y.w);
        let visible = origin.w > 0.0 && winding > 0.0;
        let style = if visible {
            let w = origin.w;
            format!(
                "transform: matrix3d({},{},0,{},{},{},0,{},0,0,1,0,{},{},0,1); pointer-events: {}; visibility: visible",
                a / w,
                b / w,
                x.w / w,
                c / w,
                d / w,
                y.w / w,
                e / w,
                f / w,
                if self.camera.is_focused() {
                    "auto"
                } else {
                    "none"
                }
            )
        } else {
            "visibility: hidden; pointer-events: none".to_owned()
        };
        let _ = screen.set_attribute("style", &style);
        for id in ["device-side-indicator", "device-button-labels"] {
            if let Some(element) = document.get_element_by_id(id) {
                let _ = element.set_attribute(
                    "style",
                    &style.replace("pointer-events: auto", "pointer-events: none"),
                );
            }
        }
    }

    pub fn render(&mut self) {
        self.animate_controls(Instant::now());
        self.advance_slider(Instant::now());
        let Some(depth_view) = self.depth_view.as_ref() else {
            return;
        };
        let Some(multisample_view) = self.multisample_view.as_ref() else {
            return;
        };

        if self.camera.advance(Instant::now()) {
            self.window.request_redraw();
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(start) = self.inspection_turn_start {
            let progress = Instant::now().duration_since(start).as_secs_f32() / 12.0;
            self.camera.inspection_turn(progress);
            if progress < 1.0 {
                self.window.request_redraw();
            } else {
                self.inspection_turn_start = None;
            }
        }
        let mut camera_uniform = [0.0_f32; 40];
        let view_projection = self.camera.view_projection(self.viewport());
        #[cfg(target_arch = "wasm32")]
        self.update_html_screen(view_projection);
        camera_uniform[..16].copy_from_slice(&view_projection.to_cols_array());
        camera_uniform[16..19].copy_from_slice(&self.camera.light_direction().to_array());
        camera_uniform[20..36].copy_from_slice(&view_projection.inverse().to_cols_array());
        camera_uniform[36..40].copy_from_slice(&self.camera.background_plane());
        self.queue.write_buffer(
            &self.camera_buffer,
            0,
            bytemuck::cast_slice(&camera_uniform),
        );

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
        self.screen.paint(&self.queue, &mut encoder);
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
            pass.set_bind_group(0, &self.camera_bind_group, &[]);
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.index_count, 0, 0..1);
        }

        let color_attachment = wgpu::RenderPassColorAttachment {
            view: multisample_view,
            depth_slice: None,
            resolve_target: Some(&view),
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(self.background),
                store: wgpu::StoreOp::Discard,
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
            pass.set_pipeline(&self.background_pipeline);
            pass.set_bind_group(0, &self.camera_bind_group, &[]);
            pass.set_bind_group(1, &self.shadow_bind_group, &[]);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.camera_bind_group, &[]);
            pass.set_bind_group(1, &self.shadow_bind_group, &[]);
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.body_index_count, 0, 0..1);
            self.screen.draw(&mut pass, &self.camera_bind_group);
        }

        let commands = encoder.finish();
        self.queue.submit([commands]);
        self.queue.present(frame);
        #[cfg(target_arch = "wasm32")]
        if let Some(canvas) = self.window.canvas() {
            if !canvas.has_attribute("data-renderer-ready") {
                let _ = canvas.set_attribute("data-renderer-ready", "true");
            }
        }
        if self.benchmark_end.is_some_and(|end| Instant::now() < end) {
            #[cfg(target_arch = "wasm32")]
            {
                self.benchmark_frames += 1;
                if self.benchmark_frames % 30 == 0 {
                    if let Some(canvas) = self.window.canvas() {
                        let _ = canvas.set_attribute(
                            "data-rendered-frames",
                            &self.benchmark_frames.to_string(),
                        );
                    }
                }
            }
            self.window.request_redraw();
        }
    }
}

#[allow(dead_code)]
enum AppEvent {
    Ready(Box<State>),
    #[cfg(target_arch = "wasm32")]
    SetSlider(f32),
}

pub struct App {
    #[cfg(target_arch = "wasm32")]
    proxy: Option<winit::event_loop::EventLoopProxy<AppEvent>>,
    #[cfg(target_arch = "wasm32")]
    slider_listener: Option<wasm_bindgen::closure::Closure<dyn FnMut(web_sys::CustomEvent)>>,
    state: Option<State>,
}

impl App {
    fn new(#[cfg(target_arch = "wasm32")] event_loop: &EventLoop<AppEvent>) -> Self {
        #[cfg(target_arch = "wasm32")]
        let proxy = Some(event_loop.create_proxy());
        Self {
            state: None,
            #[cfg(target_arch = "wasm32")]
            proxy,
            #[cfg(target_arch = "wasm32")]
            slider_listener: None,
        }
    }
}

impl ApplicationHandler<AppEvent> for App {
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
            let event_proxy = self.proxy.as_ref().unwrap().clone();
            let listener =
                wasm_bindgen::closure::Closure::wrap(Box::new(move |event: web_sys::CustomEvent| {
                    if let Some(value) = event.detail().as_f64().filter(|value| value.is_finite()) {
                        let _ = event_proxy
                            .send_event(AppEvent::SetSlider((value as f32).clamp(0.0, 1.0)));
                    }
                })
                    as Box<dyn FnMut(web_sys::CustomEvent)>);
            canvas
                .add_event_listener_with_callback(
                    "rana-set-slider",
                    listener.as_ref().unchecked_ref(),
                )
                .unwrap_throw();
            self.slider_listener = Some(listener);
            let html_canvas_element = canvas.unchecked_into();
            window_attributes = window_attributes
                .with_canvas(Some(html_canvas_element))
                .with_active(false)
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
                    match State::new(window.clone()).await {
                        Ok(state) => {
                            let _ = proxy.send_event(AppEvent::Ready(Box::new(state)));
                        }
                        Err(error) => {
                            log::error!("Unable to initialize renderer: {error:#}");
                            if let Some(canvas) = window.canvas() {
                                let _ = canvas.set_attribute("data-renderer-error", "true");
                            }
                        }
                    }
                });
            }
        }
    }

    #[allow(unused_mut)]
    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: AppEvent) {
        match event {
            AppEvent::Ready(mut state) => {
                #[cfg(target_arch = "wasm32")]
                {
                    state.resize_surface();
                    state.window.request_redraw();
                }
                self.state = Some(*state);
            }
            #[cfg(target_arch = "wasm32")]
            AppEvent::SetSlider(value) => {
                if let Some(state) = &mut self.state {
                    if !state
                        .pointer
                        .as_ref()
                        .is_some_and(|gesture| gesture.control == Some(controls::SLIDER))
                    {
                        state.animate_slider_to(value);
                    }
                }
            }
        }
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
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                state.resize_surface();
            }
            WindowEvent::RedrawRequested => {
                state.render();
            }
            WindowEvent::CursorMoved { position, .. } => {
                state.cursor = Some(position);
                state.move_pointer(PointerId::Mouse, position);
            }
            WindowEvent::CursorLeft { .. } => {
                state.cursor = None;
                if state.has_pointer(PointerId::Mouse) {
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
                        if state.has_pointer(pointer) {
                            state.cancel_pointer();
                        }
                    }
                }
            }
            WindowEvent::Focused(false) => {
                state.cancel_pointer();
                state.screen_key = None;
                state.show_screen_pressed(false);
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state: key_state,
                        repeat,
                        ..
                    },
                ..
            } => match (code, key_state.is_pressed()) {
                (KeyCode::Escape, true) => {
                    state.cancel_pointer();
                    state.screen_key = None;
                    state.show_screen_pressed(false);
                    state.camera.set_controls_view(false, Instant::now());
                    state.camera.set_focused(false, Instant::now());
                    state.window.request_redraw();
                }
                (KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space, pressed) => {
                    state.screen_keyboard_input(code, pressed, repeat);
                }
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

#[cfg(test)]
mod interaction_tests {
    use super::click_focus_target;

    #[test]
    fn clicks_change_focus_only_when_they_start_and_end_on_the_same_side() {
        assert_eq!(click_focus_target(false, true, true, false), Some(true));
        assert_eq!(click_focus_target(true, false, false, false), Some(false));
        assert_eq!(click_focus_target(true, true, true, false), None);
        assert_eq!(click_focus_target(false, false, false, false), None);
        assert_eq!(click_focus_target(true, false, true, false), None);
        assert_eq!(click_focus_target(true, true, false, false), None);
        assert_eq!(click_focus_target(true, false, false, true), None);
        assert_eq!(click_focus_target(false, true, true, true), None);
    }
}
