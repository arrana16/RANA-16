@vertex
fn place_vertex(@location(0) position: vec2<f32>) -> @builtin(position) vec4<f32> {
    return vec4<f32>(position, 0.0, 1.0);
}

@fragment
fn fragment_main() -> @location(0) vec4<f32> {
    return vec4<f32>(0.9, 0.3, 0.1, 1.0);
}

@vertex
fn project_front(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    let scale = 0.01;
    let aspect = 16.0 / 9.0;
    return vec4<f32>(
        position.x * scale / aspect,
        position.y * scale,
        0.5,
        1.0,
    );
}
