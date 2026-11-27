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
}

@fragment
fn fragment_main(@location(0) color: vec4<f32>) -> @location(0) vec4<f32> {
    return color;
}

@vertex
fn project_front(
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
) -> VertexOutput {
    let scale = 0.01;
    let aspect = 16.0 / 9.0;
    let rot_position = rotate_y(position, radians(90.0));
    let clip_position = vec4<f32>(
        rot_position.x * scale / aspect,
        rot_position.y * scale,
        0.5 - rot_position.z * 0.007,
        1.0,
    );
    return VertexOutput(clip_position, color);
}
