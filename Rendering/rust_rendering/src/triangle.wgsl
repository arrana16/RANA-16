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
    // When the camera is on the unlit side, the cast shadow falls toward the
    // camera, not onto the virtual backdrop behind the device.
    let incidence = dot(camera.background_plane.xyz, camera.light_direction.xyz);
    if incidence <= 0.35 {
        return vec4<f32>(0.0);
    }
    // A camera-facing backdrop is an approximation. At grazing incidence its
    // projected shadow becomes arbitrarily large, so fade it before it can
    // sweep across the shot. Direct shadows on the device remain unaffected.
    let backdrop_shadow_fade = smoothstep(0.35, 0.85, incidence);
    let near_h = camera.inverse_view_projection * vec4<f32>(input.clip, 0.0, 1.0);
    let far_h = camera.inverse_view_projection * vec4<f32>(input.clip, 1.0, 1.0);
    let near = near_h.xyz / near_h.w;
    let far = far_h.xyz / far_h.w;
    let direction = normalize(far - near);
    let distance = (camera.background_plane.w - dot(camera.background_plane.xyz, near)) / dot(camera.background_plane.xyz, direction);
    let light_position = project_from_light(near + direction * distance);
    let uv = vec2<f32>(0.5 + 0.5 * light_position.x, 0.5 - 0.5 * light_position.y);
    let texel = 1.0 / vec2<f32>(textureDimensions(shadow_map));
    // A weighted, overlapping filter avoids the visible bands produced by
    // sparsely spaced shadow samples against the light landscape background.
    var visibility = 0.0;
    var weight_sum = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let weight = f32(3 - abs(x)) * f32(3 - abs(y));
            visibility += weight * textureSampleCompare(shadow_map, shadow_sampler, uv + vec2<f32>(f32(x), f32(y)) * texel * 1.5, light_position.z - 0.0002);
            weight_sum += weight;
        }
    }
    let inside = all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)) && light_position.z >= 0.0 && light_position.z <= 1.0;
    return vec4<f32>(0.22, 0.24, 0.22, select(0.0, (1.0 - visibility / weight_sum) * 0.16 * backdrop_shadow_fade, inside));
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

// A fixed studio environment, expressed as angular softboxes. Reflections stay
// in world space as the camera moves; rough surfaces see wider, dimmer panels.
fn softbox(ray: vec3<f32>, direction: vec3<f32>, width: f32, softness: f32) -> f32 {
    let cosine = dot(ray, normalize(direction));
    return smoothstep(width - softness, width + softness, cosine);
}

fn studio_reflection(reflection: vec3<f32>, roughness: f32) -> f32 {
    let blur = roughness * roughness;
    let key = softbox(reflection, vec3<f32>(-0.55, 0.8, 1.0), 0.91 - 0.18 * blur, 0.045 + 0.14 * blur);
    let fill = softbox(reflection, vec3<f32>(0.85, 0.15, 0.7), 0.89 - 0.20 * blur, 0.06 + 0.16 * blur);
    let rim = softbox(reflection, vec3<f32>(0.1, 0.9, -0.65), 0.95 - 0.12 * blur, 0.025 + 0.10 * blur);
    let sky = smoothstep(-0.7, 0.8, reflection.y);
    // Compress overlapping lights smoothly instead of clipping them at display
    // white. This retains detail on polished bevels facing multiple panels.
    let radiance = 0.24 + 0.16 * sky + 0.44 * key + 0.24 * fill + 0.48 * rim;
    return radiance / (1.0 + 0.45 * radiance);
}

// A finite reflector creates broad illumination across a flat satin panel.
// Intersect the reflected ray with a studio card in world space, so highlights
// shift with both the viewing angle and the point on the device.
fn satin_card(position: vec3<f32>, reflection: vec3<f32>, roughness: f32) -> f32 {
    let facing = reflection.z;
    let distance = (260.0 - position.z) / max(facing, 0.05);
    let hit = position.xy + reflection.xy * distance;
    let local = abs(hit - vec2<f32>(-45.0, 75.0));
    let edge = max(local.x - 125.0, local.y - 135.0);
    let softness = 35.0 + 150.0 * roughness;
    return select(0.0, 1.0 - smoothstep(-softness, softness, edge), facing > 0.05);
}

// Large cards to either side and behind the product keep polished surfaces
// legible when the key light or front card are outside the reflected view.
// Their finite extent makes the fill vary smoothly over the case as it turns.
fn wraparound_cards(position: vec3<f32>, reflection: vec3<f32>, roughness: f32) -> f32 {
    let side_facing = abs(reflection.x);
    let side_sign = select(-1.0, 1.0, reflection.x >= 0.0);
    let side_distance = (240.0 - side_sign * position.x) / max(side_facing, 0.05);
    let side_hit = position.yz + reflection.yz * side_distance;
    let side_local = abs(side_hit - vec2<f32>(45.0, -65.0));
    let softness = 60.0 + 120.0 * roughness;
    let side_edge = max(side_local.x - 175.0, side_local.y - 210.0);
    let side = (1.0 - smoothstep(-softness, softness, side_edge)) * smoothstep(0.05, 0.30, side_facing);

    let back_facing = max(-reflection.z, 0.0);
    let back_distance = (240.0 + position.z) / max(back_facing, 0.05);
    let back_hit = position.xy + reflection.xy * back_distance;
    let back_local = abs(back_hit - vec2<f32>(40.0, 45.0));
    let back_edge = max(back_local.x - 185.0, back_local.y - 190.0);
    let back = (1.0 - smoothstep(-softness, softness, back_edge)) * smoothstep(0.05, 0.30, back_facing);
    return max(side, back);
}

fn strip_light_reflection(reflection: vec3<f32>, roughness: f32) -> f32 {
    // A long rectangular softbox, rather than a painted stripe in camera space.
    let facing = reflection.z;
    let panel = reflection.xy / max(facing, 0.05);
    let across = dot(panel, vec2<f32>(0.85, 0.52)) - 0.35;
    let along = dot(panel, vec2<f32>(-0.52, 0.85));
    let edge = max(abs(across) - 0.10, abs(along) - 0.8);
    let softness = 0.035 + roughness * 0.18 + fwidth(edge);
    return select(0.0, 1.0 - smoothstep(-softness, softness, edge), facing > 0.05);
}

// The display and bezel sit under the same glass: use the same world-space
// sources for both, with a subtler response over the emissive screen content.
fn glass_studio(position: vec3<f32>, reflection: vec3<f32>, roughness: f32) -> f32 {
    let strip = strip_light_reflection(reflection, roughness);
    let broad = satin_card(position, reflection, 0.4);
    let side = wraparound_cards(position, reflection, 0.4);
    return 0.20 * strip + 0.025 * broad + 0.018 * side;
}

// The key shadow map also identifies nearby blockers. Only shallow separations
// contribute here: distant cast shadows must not darken the environment fill.
fn contact_shadow(uv: vec2<f32>, receiver_depth: f32) -> f32 {
    let texel = 1.0 / vec2<f32>(textureDimensions(shadow_map));
    let near_depth = receiver_depth - 0.25 / (2.0 * LIGHT_HALF_EXTENT);
    let far_depth = receiver_depth - 3.0 / (2.0 * LIGHT_HALF_EXTENT);
    var occlusion = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let sample_uv = uv + vec2<f32>(f32(x), f32(y)) * texel * 2.0;
            let near_visibility = textureSampleCompare(shadow_map, shadow_sampler, sample_uv, near_depth);
            let far_visibility = textureSampleCompare(shadow_map, shadow_sampler, sample_uv, far_depth);
            occlusion += max(far_visibility - near_visibility, 0.0);
        }
    }
    let inside = all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)) && receiver_depth >= 0.0 && receiver_depth <= 1.0;
    return select(0.0, occlusion / 9.0, inside);
}

// GGX microfacet response for the directional key, shared by metals and
// dielectrics. The broad studio cards above provide the surrounding fill.
fn key_specular(normal: vec3<f32>, view: vec3<f32>, light: vec3<f32>, f0: vec3<f32>, roughness: f32) -> vec3<f32> {
    let n_dot_l = max(dot(normal, light), 0.0);
    let n_dot_v = max(dot(normal, view), 0.001);
    let half_sum = view + light;
    let halfway = half_sum * inverseSqrt(max(dot(half_sum, half_sum), 0.000001));
    let n_dot_h = max(dot(normal, halfway), 0.0);
    let v_dot_h = max(dot(view, halfway), 0.0);
    let alpha = roughness * roughness;
    let alpha2 = alpha * alpha;
    let denominator = n_dot_h * n_dot_h * (alpha2 - 1.0) + 1.0;
    let distribution = alpha2 / max(3.14159265 * denominator * denominator, 0.0001);
    let k = (roughness + 1.0) * (roughness + 1.0) * 0.125;
    let visibility_v = n_dot_v / (n_dot_v * (1.0 - k) + k);
    let visibility_l = n_dot_l / (n_dot_l * (1.0 - k) + k);
    let fresnel = f0 + (1.0 - f0) * pow(1.0 - v_dot_h, 5.0);
    return fresnel * (distribution * visibility_v * visibility_l / max(4.0 * n_dot_v, 0.001));
}

@fragment
fn fragment_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let authored_normal = normalize(input.normal);
    // Some CAD triangles next to the rear vents contain normals pointing far
    // away from their face. Satin aluminum around the vents needs a tighter
    // correction than the glass and other finishes. The gradual transition
    // preserves ordinary rounded surfaces.
    let face = normalize(cross(dpdx(input.position), dpdy(input.position)));
    let face_normal = face * select(-1.0, 1.0, dot(face, authored_normal) >= 0.0);
    let alignment = dot(face_normal, authored_normal);
    let aluminum = input.finish.z;
    let correction_start = mix(0.90, 0.98, aluminum);
    let correction_end = mix(0.98, 0.999, aluminum);
    let normal = normalize(mix(face_normal, authored_normal, smoothstep(correction_start, correction_end, alignment)));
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
    let base_environment = studio_reflection(reflection, roughness);
    let wrap_fill = wraparound_cards(input.position, reflection, roughness) * metallic;
    let environment = base_environment + (1.0 - base_environment) * 0.68 * wrap_fill;
    let aluminum_fill = 0.65 * satin_card(input.position, reflection, roughness) * input.finish.z;
    let reflected_light = environment + max(1.0 - environment, 0.0) * aluminum_fill;
    let reflected = fresnel * reflected_light * (0.90 + 0.10 * visibility) * (1.0 + 0.045 * grain);
    let body = base * (1.0 - metallic) * (0.30 + 0.57 * diffuse * visibility);
    let edge_gloss = pow(1.0 - max(dot(normal, view), 0.0), 4.0);
    let gloss = input.finish.w * (glass_studio(input.position, reflection, roughness) + 0.10 * edge_gloss * environment);
    let key_highlight = key_specular(normal, view, normalize(camera.light_direction.xyz), reflectance, roughness) * (0.22 * visibility);
    let contact = contact_shadow(shadow_uv, input.light_position.z);
    let ambient_visibility = 1.0 - 0.30 * contact;
    let substrate = body * (1.0 - 0.43 * input.finish.w) + reflected;
    return output_color(vec4<f32>((substrate + vec3<f32>(gloss)) * ambient_visibility + key_highlight, input.color.a));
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
    let reflected_ray = reflect(-view, normal);
    let reflection = studio_reflection(reflected_ray, 0.10) * (0.006 + 0.045 * grazing)
        + 0.65 * glass_studio(input.position, reflected_ray, 0.10);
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
