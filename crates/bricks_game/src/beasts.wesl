// Skin of the creatures. Colour, light and openness are in the vertices (see `beasts.rs`), fine
// bumps are computed here from the place on the body, so they move with it.

import bevy_pbr::render::{
    mesh_functions,
    skinning,
    view_transformations::position_world_to_clip,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
};

struct Skin {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    // Light, roughness.
    @location(2) uv: vec2<f32>,
    // Openness (0 = deep in a fold), bumps.
    @location(3) uv_b: vec2<f32>,
    @location(4) color: vec4<f32>,
    @location(5) body: vec3<f32>,
    // Flash after a hit, how far it has dissolved.
    @location(6) state: vec2<f32>,
    @location(7) @interpolate(flat) instance: u32,
}

@vertex
fn vertex(in: Vertex) -> Skin {
    let v = decompress_vertex(in, in.instance_index);
    let world_from_local = skinning::skin_model(v.joint_indices, v.joint_weights, in.instance_index);
    let tag = mesh_functions::get_tag(in.instance_index);
    var out: Skin;
    out.world_normal = skinning::skin_normals(world_from_local, v.normal);
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(v.position, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
    out.uv = v.uv;
    out.uv_b = v.uv_b;
    out.color = v.color;
    out.body = v.position;
    out.state = vec2(f32(tag & 255u), f32((tag >> 8u) & 255u)) / 255.0;
    out.instance = in.instance_index;
    return out;
}

fn hash(p: vec3<f32>) -> f32 {
    let i = vec3<u32>(vec3<i32>(p));
    var h = i.x * 0x8da6b343u + i.y * 0xd8163841u + i.z * 0xcb1ab31fu;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) & 0xffffffu) / 16777216.0;
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let e = vec2(0.0, 1.0);
    let low = mix(mix(hash(i), hash(i + e.yxx), u.x), mix(hash(i + e.xyx), hash(i + e.yyx), u.x), u.y);
    let high = mix(mix(hash(i + e.xxy), hash(i + e.yxy), u.x), mix(hash(i + e.xyy), hash(i + e.yyy), u.x), u.y);
    return mix(low, high, u.z);
}

@fragment
fn fragment(in: Skin, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let flash = in.state.x;
    let gone = in.state.y;
    // Thin parts and ghosts are a fine grid of holes: no sorting, and shadows stay right.
    let grid = fract(52.9829189 * fract(dot(floor(in.position.xy), vec2(0.06711056, 0.00583715))));
    let burn = noise(in.body * 13.0) * 0.7 + noise(in.body * 31.0) * 0.3;
    if grid > in.color.a + 0.02 || burn < gone * 1.05 - 0.02 {
        discard;
    }

    var mesh: VertexOutput;
    mesh.position = in.position;
    mesh.world_position = in.world_position;
    mesh.world_normal = in.world_normal;
    mesh.uv = in.uv;
    mesh.uv_b = in.uv_b;
    mesh.color = in.color;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    mesh.instance_index = in.instance;
    var pbr = pbr_input_from_standard_material(mesh, is_front);

    // Bumps in metres, fading before they get smaller than a pixel.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    let clear = 1.0 / (1.0 + 9000.0 * dot(dx, dx));
    let grain = noise(in.body * 28.0) * 0.5 + noise(in.body * 61.0) * 0.3 + noise(in.body * 133.0) * 0.2;
    let height = grain * in.uv_b.y * 0.03 * clear;
    let across = cross(dy, pbr.N);
    let down = cross(pbr.N, dx);
    let det = dot(dx, across);
    let slope = sign(det) * (dpdx(height) * across + dpdy(height) * down);
    pbr.N = normalize(abs(det) * pbr.N - slope);

    let open = in.uv_b.x;
    // Weak light gets strong, strong light does not turn white.
    let light = 4.0 * in.uv.x / (1.0 + 0.4 * in.uv.x);
    let skin = in.color.rgb * mix(1.0, 0.65 + 0.7 * grain, min(in.uv_b.y, 1.0)) * mix(0.7, 1.0, open);
    pbr.material.base_color = vec4(skin, 1.0);
    pbr.material.perceptual_roughness = clamp(in.uv.y, 0.06, 1.0);
    pbr.diffuse_occlusion = vec3(open);
    pbr.specular_occlusion = open;
    // A little light on the outline separates dark bodies from the night.
    let rim = pow(1.0 - abs(dot(pbr.N, pbr.V)), 3.0) * open;
    let edge = smoothstep(gone * 1.05 + 0.1, gone * 1.05, burn) * step(0.001, gone);
    let glow = in.color.rgb * light * (1.0 + 5.0 * flash) + vec3(0.06, 0.06, 0.1) * rim + vec3(3.0, 1.5, 0.5) * edge;
    pbr.material.emissive = vec4(glow, pbr.material.emissive.a);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = vec4(mix(out.color.rgb, vec3(1.9, 1.75, 1.6) * (0.55 + 0.6 * rim), flash * 0.75), 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
