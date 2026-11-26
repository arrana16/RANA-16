@vertex
fn vertex_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corners = array<vec2<f32>, 3>(
        vec2<f32>(-0.6, -0.4),
        vec2<f32>( 0.6, -0.4),
        vec2<f32>( 0.0,  0.6),
    );

    return vec4<f32>(corners[index], 0.0, 1.0);
}

@fragment
fn fragment_main() -> @location(0) vec4<f32> {
    return vec4<f32>(0.9, 0.3, 0.1, 1.0);
}
