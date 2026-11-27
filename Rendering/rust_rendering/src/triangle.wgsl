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
}

override encode_srgb: bool = false;

fn linear_to_srgb(value: f32) -> f32 {
    if value <= 0.0031308 {
        return 12.92 * value;
    }
    return 1.055 * pow(value, 1.0 / 2.4) - 0.055;
}

fn shade_directional(base_rgb: vec3<f32>, surface_normal: vec3<f32>) -> vec3<f32> {
    let normal = normalize(surface_normal);
    let toward_light = normalize(vec3<f32>(-0.5, 0.75, 1.0));
    let diffuse = max(dot(normal, toward_light), 0.0);

    return base_rgb * (0.2 + 0.8 * diffuse);
}

@fragment
fn fragment_main(
    @location(0) color: vec4<f32>,
    @location(1) normal: vec3<f32>,
) -> @location(0) vec4<f32> {
    let lit_color = vec4<f32>(shade_directional(color.rgb, normal), color.a);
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
    let angle = radians(45.0);
    let rot_position = rotate_y(position, angle);
    let rot_normal = rotate_y(normal, angle);
    let clip_position = vec4<f32>(
        rot_position.x * scale / aspect,
        rot_position.y * scale,
        0.5 - rot_position.z * 0.007,
        1.0,
    );
    return VertexOutput(clip_position, color, rot_normal);
}
