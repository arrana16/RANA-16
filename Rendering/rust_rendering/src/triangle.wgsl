const MODEL_YAW_DEGREES: f32 = 45.0;
const LIGHT_DIRECTION: vec3<f32> = vec3<f32>(-0.5, 0.75, 1.0);
const LIGHT_HALF_EXTENT: f32 = 110.0;

@group(0) @binding(0) var shadow_map: texture_depth_2d;
@group(0) @binding(1) var shadow_sampler: sampler_comparison;

fn rotate_y(point: vec3<f32>, angle: f32) -> vec3<f32> {
    let c = cos(angle);
    let s = sin(angle);

    return vec3<f32>(
         c * point.x + s * point.z,
         point.y,
        -s * point.x + c * point.z,
    );
}

@vertex
fn place_vertex(@location(0) position: vec2<f32>) -> @builtin(position) vec4<f32> {
    return vec4<f32>(position, 0.0, 1.0);
}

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

fn project_from_light(point: vec3<f32>) -> vec3<f32> {
    let toward_light = normalize(LIGHT_DIRECTION);
    let light_right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), toward_light));
    let light_up = cross(toward_light, light_right);

    return vec3<f32>(
        dot(point, light_right) / LIGHT_HALF_EXTENT,
        dot(point, light_up) / LIGHT_HALF_EXTENT,
        0.5 - dot(point, toward_light) / (2.0 * LIGHT_HALF_EXTENT),
    );
}

@vertex
fn shadow_vertex(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    let rotated = rotate_y(position, radians(MODEL_YAW_DEGREES));
    return vec4<f32>(project_from_light(rotated), 1.0);
}

fn shade_directional(
    base_rgb: vec3<f32>,
    surface_normal: vec3<f32>,
    light_position: vec3<f32>,
) -> vec3<f32> {
    let normal = normalize(surface_normal);
    let toward_light = normalize(LIGHT_DIRECTION);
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
    if encode_srgb {
        return vec4<f32>(
            linear_to_srgb(lit_color.r),
            linear_to_srgb(lit_color.g),
            linear_to_srgb(lit_color.b),
            lit_color.a,
        );
    }
    return lit_color;
}

@vertex
fn project_front(
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) normal: vec3<f32>,
) -> VertexOutput {
    let scale = 0.01;
    let aspect = 16.0 / 9.0;
    let angle = radians(MODEL_YAW_DEGREES);
    let rot_position = rotate_y(position, angle);
    let rot_normal = rotate_y(normal, angle);
    let clip_position = vec4<f32>(
        rot_position.x * scale / aspect,
        rot_position.y * scale,
        0.5 - rot_position.z * 0.007,
        1.0,
    );
    return VertexOutput(clip_position, color, rot_normal, project_from_light(rot_position));
}
