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
    // Flash after a hit, how far it has dissolved, how far it has faded like mist.
    @location(6) state: vec3<f32>,
    @location(7) @interpolate(flat) instance: u32,
    @location(8) facing: vec3<f32>,
    // How much skin, cloth, hair and wood; the rest is hide, bark, shell or stone (and fur).
    @location(9) kind: vec4<f32>,
    @location(10) fur: f32,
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
    out.state = vec3(f32(tag & 255u), f32((tag >> 8u) & 255u), f32((tag >> 16u) & 255u)) / 255.0;
    out.instance = in.instance_index;
    out.facing = v.normal;
    out.kind = vec4<f32>(vec4(1u, 2u, 3u, 4u) == vec4(v.joint_indices.z));
    out.fur = f32(v.joint_indices.z == 5u);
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

// Slope (xyz) and height (w, -0.5 to 0.5) of noise with waves of 1 / `scale` metres. Fades out before
// the waves get smaller than a pixel, `pixel` metres wide.
fn waves(p: vec3<f32>, scale: vec3<f32>, pixel: vec3<f32>) -> vec4<f32> {
    let small = scale * pixel;
    let clear = 1.0 - smoothstep(0.25, 0.8, max(small.x, max(small.y, small.z)));
    if clear == 0.0 {
        return vec4(0.0);
    }
    let q = p * scale;
    let i = floor(q);
    let f = q - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    let e = vec2(0.0, 1.0);
    let low = vec4(hash(i), hash(i + e.yxx), hash(i + e.xyx), hash(i + e.yyx));
    let high = vec4(hash(i + e.xxy), hash(i + e.yxy), hash(i + e.xyy), hash(i + e.yyy));
    let z = mix(low, high, u.z);
    let y = mix(z.xy, z.zw, u.y);
    let dz = high - low;
    let slope = vec3(y.y - y.x, mix(z.z - z.x, z.w - z.y, u.x), mix(mix(dz.x, dz.y, u.x), mix(dz.z, dz.w, u.x), u.y));
    return vec4(slope * du * scale, mix(y.x, y.y, u.x) - 0.5) * clear;
}

// Threads over and under each other, seen from the side the cloth faces.
fn weave(p: vec3<f32>, facing: vec3<f32>, pixel: vec3<f32>) -> vec4<f32> {
    let threads = 1400.0;
    let clear = 1.0 - smoothstep(0.8, 2.2, threads * max(pixel.x, max(pixel.y, pixel.z)));
    let side = pow(abs(facing), vec3(4.0));
    let w = side / (side.x + side.y + side.z) * 0.5;
    let s = sin(p * threads);
    let c = cos(p * threads) * threads;
    let slope = vec3(c.x * (w.z * s.y + w.y * s.z), c.y * (w.z * s.x + w.x * s.z), c.z * (w.x * s.y + w.y * s.x));
    return vec4(slope, w.x * s.y * s.z + w.y * s.x * s.z + w.z * s.x * s.y) * clear;
}

// Slope and height in metres, and in `tint` how the colour changes.
fn relief(in: Skin, pixel: vec3<f32>, tint: ptr<function, f32>) -> vec4<f32> {
    let p = in.body;
    var sum = vec4(0.0);
    let hide = 1.0 - dot(in.kind, vec4(1.0)) - in.fur;
    if hide > 0.01 {
        let a = waves(p, vec3(28.0), pixel);
        let b = waves(p, vec3(61.0), pixel);
        let c = waves(p, vec3(133.0), pixel);
        let d = waves(p, vec3(310.0), pixel);
        sum += hide * (0.012 * a + 0.005 * b + 0.002 * c + 0.0008 * d);
        *tint += hide * (0.25 * a.w + 0.2 * b.w + 0.2 * c.w + 0.15 * d.w);
    }
    if in.kind.x > 0.01 {
        let a = waves(p, vec3(45.0), pixel);
        let b = waves(p, vec3(260.0), pixel);
        let c = waves(p, vec3(640.0), pixel);
        sum += in.kind.x * (0.004 * a + 0.0014 * b + 0.0006 * c);
        *tint += in.kind.x * (0.15 * a.w + 0.15 * b.w + 0.1 * c.w);
    }
    if in.kind.y > 0.01 {
        let a = waves(p, vec3(16.0, 7.0, 16.0), pixel);
        let b = weave(p, in.facing, pixel);
        sum += in.kind.y * (0.012 * a + 0.0007 * b);
        *tint += in.kind.y * (0.2 * a.w + 0.35 * b.w);
    }
    if in.kind.z > 0.01 {
        let a = waves(p, vec3(170.0, 9.0, 170.0), pixel);
        let b = waves(p, vec3(430.0, 20.0, 430.0), pixel);
        sum += in.kind.z * (0.005 * a + 0.002 * b);
        *tint += in.kind.z * (0.5 * a.w + 0.4 * b.w);
    }
    if in.kind.w > 0.01 {
        let a = waves(p, vec3(140.0, 5.0, 140.0), pixel);
        let b = waves(p, vec3(420.0, 14.0, 420.0), pixel);
        sum += in.kind.w * (0.0035 * a + 0.001 * b);
        *tint += in.kind.w * (0.6 * a.w + 0.4 * b.w);
    }
    if in.fur > 0.01 {
        // Hairs lie towards the tail, in tufts, and hang down a little.
        let q = vec3(p.x, p.y + 0.35 * p.z, p.z);
        let a = waves(q, vec3(75.0, 75.0, 24.0), pixel);
        let b = waves(q, vec3(230.0, 230.0, 42.0), pixel);
        let c = waves(q, vec3(600.0, 600.0, 90.0), pixel);
        var hairs = 0.0035 * a + 0.0016 * b + 0.0006 * c;
        hairs.z += 0.35 * hairs.y;
        sum += in.fur * hairs;
        *tint += in.fur * (0.25 * a.w + 0.4 * b.w + 0.35 * c.w);
    }
    return sum;
}

@fragment
fn fragment(in: Skin, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let flash = in.state.x;
    let gone = in.state.y;
    // Thin parts and ghosts are a fine grid of holes: no sorting, and shadows stay right.
    let grid = fract(52.9829189 * fract(dot(floor(in.position.xy), vec2(0.06711056, 0.00583715))));
    let burn = noise(in.body * 13.0) * 0.7 + noise(in.body * 31.0) * 0.3;
    if grid > (in.color.a + 0.02) * (1.0 - in.state.z) - 0.01 * in.state.z || burn < gone * 1.05 - 0.02 {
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

    // The slope is exact on the body; differences of the height between pixels would come in blocks of 2x2.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    let body_x = dpdx(in.body);
    let body_y = dpdy(in.body);
    var tint = 1.0;
    let bumps = relief(in, max(abs(body_x), abs(body_y)), &tint).xyz * in.uv_b.y;
    let across = cross(dy, pbr.N);
    let down = cross(pbr.N, dx);
    let det = dot(dx, across);
    let slope = sign(det) * (dot(bumps, body_x) * across + dot(bumps, body_y) * down);
    pbr.N = normalize(max(abs(det), 1e-12) * pbr.N - slope);

    let open = in.uv_b.x;
    // Weak light gets strong, strong light does not turn white.
    let light = 4.0 * in.uv.x / (1.0 + 0.4 * in.uv.x);
    let skin = in.color.rgb * mix(1.0, tint, min(in.uv_b.y * 2.0, 1.0)) * mix(0.7, 1.0, open);
    pbr.material.base_color = vec4(skin, 1.0);
    pbr.material.perceptual_roughness = clamp(in.uv.y, 0.06, 1.0);
    pbr.diffuse_occlusion = vec3(open);
    pbr.specular_occlusion = open;
    // A little light on the outline separates dark bodies from the night; those with light of their own do without.
    let rim = pow(saturate(1.0 - abs(dot(pbr.N, pbr.V))), 3.0) * open * saturate(1.0 - 12.0 * light);
    // Light shines through the tips of the hairs.
    pbr.material.base_color = vec4(min(skin * (1.0 + 0.9 * in.fur * rim), vec3(0.95)), 1.0);
    let edge = smoothstep(gone * 1.05 + 0.1, gone * 1.05, burn) * step(0.001, gone);
    let glow = in.color.rgb * light * (1.0 + 5.0 * flash) + vec3(0.06, 0.06, 0.1) * rim + vec3(3.0, 1.5, 0.5) * edge;
    pbr.material.emissive = vec4(glow, pbr.material.emissive.a);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = vec4(mix(out.color.rgb, vec3(1.9, 1.75, 1.6) * (0.55 + 0.6 * rim), flash * 0.75), 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
