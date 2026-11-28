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
    @location(3) position: vec3<f32>,
    @location(4) @interpolate(flat) finish: vec4<f32>,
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
            visibility += textureSampleCompare(shadow_map, shadow_sampler, uv + vec2<f32>(f32(x), f32(y)) * texel * 3.5, light_position.z - 0.0002);
        }
    }
    let inside = all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)) && light_position.z >= 0.0 && light_position.z <= 1.0;
    return vec4<f32>(0.25, 0.23, 0.20, select(0.0, (1.0 - visibility / 25.0) * 0.20, inside));
}

@vertex
fn shadow_vertex(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    return vec4<f32>(project_from_light(position), 1.0);
}

fn view_direction(position: vec3<f32>) -> vec3<f32> {
    // The perspective eye projects to a homogeneous point with clip w = 0.
    let eye = camera.inverse_view_projection[2];
    return normalize(eye.xyz / eye.w - position);
}

fn grain_hash(cell: vec3<f32>) -> f32 {
    let p = fract(cell * 0.1031);
    let q = p + dot(p, p.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn aluminum_grain(point: vec3<f32>) -> f32 {
    let cell = floor(point);
    let f = fract(point);
    let t = f * f * (3.0 - 2.0 * f);
    let lower = mix(
        mix(grain_hash(cell), grain_hash(cell + vec3<f32>(1, 0, 0)), t.x),
        mix(grain_hash(cell + vec3<f32>(0, 1, 0)), grain_hash(cell + vec3<f32>(1, 1, 0)), t.x),
        t.y,
    );
    let upper = mix(
        mix(grain_hash(cell + vec3<f32>(0, 0, 1)), grain_hash(cell + vec3<f32>(1, 0, 1)), t.x),
        mix(grain_hash(cell + vec3<f32>(0, 1, 1)), grain_hash(cell + vec3<f32>(1, 1, 1)), t.x),
        t.y,
    );
    return mix(lower, upper, t.z) - 0.5;
}

fn studio_reflection(reflection: vec3<f32>, roughness: f32) -> f32 {
    let toward_light = normalize(camera.light_direction.xyz);
    let front = camera.background_plane.xyz;
    let fill = reflect(-toward_light, front);
    let rim = normalize(toward_light - 1.15 * front);
    let spread = mix(18.0, 2.0, roughness);
    let key_panel = pow(max(dot(reflection, toward_light), 0.0), spread * 0.70);
    let fill_panel = pow(max(dot(reflection, fill), 0.0), spread * 0.45);
    let rim_panel = pow(max(dot(reflection, rim), 0.0), spread * 1.6);
    return 0.30 + 0.58 * key_panel + 0.30 * fill_panel + 0.37 * rim_panel;
}

fn strip_light_reflection(reflection: vec3<f32>) -> f32 {
    let front = camera.background_plane.xyz;
    let right = normalize(vec3<f32>(
        camera.view_projection[0].x,
        camera.view_projection[1].x,
        camera.view_projection[2].x,
    ));
    let up = cross(front, right);
    // Project the reflected ray onto a virtual studio plane facing the camera.
    let facing = dot(reflection, front);
    let panel = vec2<f32>(dot(reflection, right), dot(reflection, up)) / max(facing, 0.05);
    let across_strip = dot(panel, vec2<f32>(0.85, 0.52)) - 0.06;
    let along_strip = dot(panel, vec2<f32>(-0.52, 0.85));
    let edge = max(abs(across_strip) - 0.027, abs(along_strip) - 0.38);
    let antialias = clamp(fwidth(edge), 0.003, 0.022);
    return select(0.0, 1.0 - smoothstep(-antialias, antialias, edge), facing > 0.05);
}

@fragment
fn fragment_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let normal = normalize(input.normal);
    let view = view_direction(input.position);
    let diffuse = max(dot(normal, camera.light_direction.xyz), 0.0);
    // Convert the light's clip coordinates to texture coordinates with a top-left origin.
    let shadow_uv = vec2<f32>(0.5 + 0.5 * input.light_position.x, 0.5 - 0.5 * input.light_position.y);
    let visibility = textureSampleCompare(
        shadow_map,
        shadow_sampler,
        shadow_uv,
        input.light_position.z - 0.0002,
    );

    // Object-space grain follows the case. Fade the finer detail before it can shimmer.
    let grain_position = input.position * 5.2;
    let footprint = max(length(dpdx(grain_position)), length(dpdy(grain_position)));
    var grain = 0.0;
    if input.finish.z > 0.0 {
        grain = aluminum_grain(grain_position) * (1.0 - smoothstep(0.72, 1.85, footprint));
    }
    let metallic = input.finish.x;
    let roughness = clamp(input.finish.y + grain * 0.10, 0.06, 1.0);
    let base = input.color.rgb;
    let reflectance = mix(vec3<f32>(0.04), base, metallic);
    let fresnel = reflectance + (1.0 - reflectance) * pow(1.0 - max(dot(normal, view), 0.0), 5.0);
    let reflection = reflect(-view, normal);
    let environment = studio_reflection(reflection, roughness);
    // Offset the broad reflector toward the key to give the satin face a soft falloff.
    let panel_direction = normalize(mix(camera.background_plane.xyz, camera.light_direction.xyz, 0.32));
    let frontal_panel = max(dot(reflection, panel_direction), 0.0);
    let aluminum_fill = 0.48 * frontal_panel * frontal_panel * input.finish.z;
    let reflected_light = environment + max(1.0 - environment, 0.0) * aluminum_fill;
    let reflected = fresnel * reflected_light * (0.68 + 0.32 * visibility) * (1.0 + 0.045 * grain);
    let body = base * (1.0 - metallic) * (0.30 + 0.57 * diffuse * visibility);
    let gloss_highlight = strip_light_reflection(reflection);
    let edge_gloss = pow(1.0 - max(dot(normal, view), 0.0), 4.0);
    let gloss = input.finish.w * (0.20 * gloss_highlight + 0.10 * edge_gloss * environment);
    let substrate = body * (1.0 - 0.43 * input.finish.w) + reflected;
    return output_color(vec4<f32>(substrate + vec3<f32>(gloss), input.color.a));
}

@vertex
fn project_front(
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) finish: vec4<f32>,
) -> VertexOutput {
    let clip_position = camera.view_projection * vec4<f32>(position, 1.0);
    return VertexOutput(clip_position, color, normal, project_from_light(position), position, finish);
}

struct ScreenOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) position: vec3<f32>,
}

@vertex
fn screen_vertex(@location(0) position: vec3<f32>, @location(1) uv: vec2<f32>) -> ScreenOutput {
    return ScreenOutput(camera.view_projection * vec4<f32>(position, 1.0), uv, position);
}

@fragment
fn screen_fragment(input: ScreenOutput) -> @location(0) vec4<f32> {
    let screen = textureSample(screen_texture, screen_sampler, input.uv);
    let normal = vec3<f32>(0.0, 0.0, 1.0);
    let view = view_direction(input.position);
    let grazing = pow(1.0 - max(dot(normal, view), 0.0), 3.0);
    let reflection = studio_reflection(reflect(-view, normal), 0.19) * (0.006 + 0.045 * grazing);
    return output_color(vec4<f32>(screen.rgb + reflection, screen.a));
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
