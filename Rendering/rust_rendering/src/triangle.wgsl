const LIGHT_HALF_EXTENT: f32 = 240.0;

struct Camera {
    view_projection: mat4x4<f32>,
    light_direction: vec4<f32>,
    inverse_view_projection: mat4x4<f32>,
    background_plane: vec4<f32>,
}
@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var shadow_map: texture_depth_2d;
@group(1) @binding(1) var shadow_sampler: sampler_comparison;
@group(1) @binding(2) var screen_texture: texture_2d<f32>;
@group(1) @binding(3) var screen_sampler: sampler;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) light_position: vec3<f32>,
}

override encode_srgb: bool = false;

fn linear_to_srgb(value: f32) -> f32 {
    if value <= 0.0031308 {
        return 12.92 * value;
    }
    return 1.055 * pow(value, 1.0 / 2.4) - 0.055;
}

fn output_color(color: vec4<f32>) -> vec4<f32> {
    if encode_srgb {
        return vec4<f32>(
            linear_to_srgb(color.r),
            linear_to_srgb(color.g),
            linear_to_srgb(color.b),
            color.a,
        );
    }
    return color;
}

fn project_from_light(point: vec3<f32>) -> vec3<f32> {
    let toward_light = normalize(camera.light_direction.xyz);
    let reference_up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), abs(toward_light.y) > 0.99);
    let light_right = normalize(cross(reference_up, toward_light));
    let light_up = cross(toward_light, light_right);

    return vec3<f32>(
        dot(point, light_right) / LIGHT_HALF_EXTENT,
        dot(point, light_up) / LIGHT_HALF_EXTENT,
        0.5 - dot(point, toward_light) / (2.0 * LIGHT_HALF_EXTENT),
    );
}

struct BackgroundOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) clip: vec2<f32>,
}

@vertex
fn background_vertex(@builtin(vertex_index) index: u32) -> BackgroundOutput {
    var positions = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    let clip = positions[index];
    return BackgroundOutput(vec4<f32>(clip, 1.0, 1.0), clip);
}

@fragment
fn background_fragment(input: BackgroundOutput) -> @location(0) vec4<f32> {
    let near_h = camera.inverse_view_projection * vec4<f32>(input.clip, 0.0, 1.0);
    let far_h = camera.inverse_view_projection * vec4<f32>(input.clip, 1.0, 1.0);
    let near = near_h.xyz / near_h.w;
    let far = far_h.xyz / far_h.w;
    let direction = normalize(far - near);
    let distance = (camera.background_plane.w - dot(camera.background_plane.xyz, near)) / dot(camera.background_plane.xyz, direction);
    let light_position = project_from_light(near + direction * distance);
    let uv = vec2<f32>(0.5 + 0.5 * light_position.x, 0.5 - 0.5 * light_position.y);
    let texel = 1.0 / vec2<f32>(textureDimensions(shadow_map));
    var visibility = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            visibility += textureSampleCompare(shadow_map, shadow_sampler, uv + vec2<f32>(f32(x), f32(y)) * texel * 2.0, light_position.z - 0.0002);
        }
    }
    let inside = all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)) && light_position.z >= 0.0 && light_position.z <= 1.0;
    return vec4<f32>(0.25, 0.23, 0.20, select(0.0, (1.0 - visibility / 25.0) * 0.28, inside));
}

@vertex
fn shadow_vertex(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    return vec4<f32>(project_from_light(position), 1.0);
}

fn shade_directional(
    base_rgb: vec3<f32>,
    surface_normal: vec3<f32>,
    light_position: vec3<f32>,
) -> vec3<f32> {
    let normal = normalize(surface_normal);
    let toward_light = normalize(camera.light_direction.xyz);
    let diffuse = max(dot(normal, toward_light), 0.0);

    // Convert the light's clip coordinates to texture coordinates with a top-left origin.
    let shadow_uv = vec2<f32>(0.5 + 0.5 * light_position.x, 0.5 - 0.5 * light_position.y);
    let bias = 0.0002;
    let visibility = textureSampleCompare(
        shadow_map,
        shadow_sampler,
        shadow_uv,
        light_position.z - bias,
    );

    return base_rgb * (0.2 + 0.8 * diffuse * visibility);
}

@fragment
fn fragment_main(
    @location(0) color: vec4<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) light_position: vec3<f32>,
) -> @location(0) vec4<f32> {
    let lit_color = vec4<f32>(shade_directional(color.rgb, normal, light_position), color.a);
    return output_color(lit_color);
}

@vertex
fn project_front(
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) normal: vec3<f32>,
) -> VertexOutput {
    let clip_position = camera.view_projection * vec4<f32>(position, 1.0);
    return VertexOutput(clip_position, color, normal, project_from_light(position));
}

struct ScreenOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn screen_vertex(@location(0) position: vec3<f32>, @location(1) uv: vec2<f32>) -> ScreenOutput {
    return ScreenOutput(camera.view_projection * vec4<f32>(position, 1.0), uv);
}

@fragment
fn screen_fragment(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    return output_color(textureSample(screen_texture, screen_sampler, uv));
}

struct UiOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec3<f32>,
}

@vertex
fn ui_vertex(@location(0) position: vec2<f32>, @location(1) color: vec3<f32>) -> UiOutput {
    return UiOutput(vec4<f32>(position, 0.0, 1.0), color);
}

@fragment
fn ui_fragment(@location(0) color: vec3<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(color, 1.0);
}
