// Ground and water. The pixel texture of every block is computed here from its world position,
// so there are no image files. The vertex alpha carries the block number (Block as u8).

import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_types::PbrInput,
    pbr_functions::main_pass_post_lighting_processing,
    pbr_lighting as lighting,
    pbr_lighting::LAYER_BASE,
    pbr_ambient::ambient_light,
    clustered_forward as clustering,
    shadows::{fetch_directional_shadow, fetch_point_shadow},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{clustered_lights, fog, globals, lights, view},
    mesh_view_types::{DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT, POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT},
};

struct Surface {
    // 1 = draw patterns, 0 = plain colours.
    detail: f32,
    unused_a: f32,
    unused_b: f32,
    unused_c: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> surface: Surface;

const GRASS = 1u;
const DIRT = 2u;
const STONE = 3u;
const SAND = 4u;
const SNOW = 5u;
const GRAVEL = 6u;
const GRANITE = 7u;
const SLATE = 8u;
const BEDROCK = 9u;
const WATER = 10u;
const DRY_GRASS = 11u;
const WOOD = 12u;
const LEAVES = 13u;
const NEEDLES = 14u;
const CACTUS = 15u;
const SANDSTONE = 16u;
const ICE = 17u;
const ASH = 18u;
const PLANKS = 19u;
const GLOOM_GRASS = 26u;
const GLOOM_LEAVES = 27u;
const MUD = 28u;
const QUARTZ = 33u;
const ASHLAR = 36u;
const SUNSTONE = 37u;
const MOSSSTONE = 38u;
const NIGHTSTONE = 39u;
const RUNESTONE = 40u;
const DARKSTONE = 45u;
const REDSTONE = 46u;
const CHERRY_LEAVES = 47u;
const PETAL_GRASS = 48u;
const LAVENDER_GRASS = 49u;
const MOSS_GRASS = 51u;
const CHALK = 53u;
const WHITE_SAND = 57u;
const PALM_LEAVES = 58u;
const APPLE_LEAVES = 66u;
const PICKED_APPLES = 67u;
const FIELD = 74u;
const SILVER_WOOD = 80u;
const SILVER_LEAVES = 81u;
const CHERRY_WOOD = 82u;
const COAL = 59u;
const STAR_ORE = 64u;

const TEXELS = 16.0;
// Linear colour of Block::Dirt, for the lower part of grass blocks.
const DIRT_COLOR = vec3<f32>(0.238, 0.117, 0.056);

fn hash(p: vec3<f32>) -> f32 {
    let i = vec3<u32>(vec3<i32>(p));
    var h = i.x * 0x8da6b343u + i.y * 0xd8163841u + i.z * 0xcb1ab31fu;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) & 0xffffffu) / 16777216.0;
}

// Smooth noise on a grid of `size` texels.
fn blotch(t: vec2<f32>, layer: f32, size: vec2<f32>) -> f32 {
    let p = t / size;
    let i = floor(p);
    let f = p - i;
    let s = f * f * (3.0 - 2.0 * f);
    let a = mix(hash(vec3(i, layer)), hash(vec3(i + vec2(1.0, 0.0), layer)), s.x);
    let b = mix(hash(vec3(i + vec2(0.0, 1.0), layer)), hash(vec3(i + 1.0, layer)), s.x);
    return mix(a, b, s.y);
}

struct Look {
    // Factor on the block colour.
    tint: vec3<f32>,
    roughness: f32,
    // How uneven the texels are lit.
    bump: f32,
    glow: vec3<f32>,
}

// t: texel on the face (y = up on sides), layer: tells faces apart, top: face looks up or down,
// up: height in the block 0..1, base: plain block colour.
fn pattern(block: u32, t: vec2<f32>, layer: f32, top: bool, up: f32, base: vec3<f32>) -> Look {
    let fine = hash(vec3(t, layer));
    var soft = 0.0;
    switch block {
        case GRASS, DRY_GRASS, GLOOM_GRASS, DIRT, SAND, SNOW, GRANITE, MUD, ASH, QUARTZ, PETAL_GRASS, LAVENDER_GRASS,
            MOSS_GRASS, WHITE_SAND: {
            soft = blotch(t, layer, vec2(5.0, 5.0));
        }
        default: {}
    }
    var look = Look(vec3(0.9 + 0.2 * fine), 1.0, 0.12, vec3(0.0));
    switch block {
        case GRASS, DRY_GRASS, GLOOM_GRASS, PETAL_GRASS, LAVENDER_GRASS, MOSS_GRASS: {
            let wide = blotch(t, layer, vec2(23.0, 23.0));
            let blades = 0.72 + 0.3 * fine + 0.3 * soft;
            look.tint = blades * mix(vec3(0.9, 0.96, 0.8), vec3(1.12, 1.04, 1.1), wide);
            if block == PETAL_GRASS {
                // Petals lie in drifts.
                let drift = blotch(t, layer + 4.0, vec2(31.0, 27.0));
                if hash(vec3(t, layer + 8.0)) < 0.08 + 0.5 * smoothstep(0.4, 0.85, drift) {
                    look.tint = vec3(0.94, 0.46, 0.62) / base * (0.75 + 0.35 * fine);
                }
            }
            if block == LAVENDER_GRASS && hash(vec3(t, layer + 8.0)) < 0.52 {
                look.tint = vec3(0.32, 0.16, 0.62) / base * (0.7 + 0.5 * fine);
            }
            if block == MOSS_GRASS {
                look.tint = mix(look.tint, vec3(1.7, 1.35, 0.8) * blades, smoothstep(0.5, 0.75, blotch(t, layer + 4.0, vec2(9.0, 8.0))));
            }
            // The green hangs over the edge, below it is earth.
            let fringe = 2.0 + floor(4.0 * hash(vec3(t.x, 7.0, layer)));
            if !top && (1.0 - up) * TEXELS > fringe {
                look.tint = DIRT_COLOR / base * (0.75 + 0.25 * fine + 0.3 * soft);
            }
            look.bump = 0.2;
        }
        case DIRT: {
            let pebble = step(0.94, hash(vec3(floor(t / 2.0), layer + 3.0)));
            look.tint = vec3(0.75 + 0.25 * fine + 0.3 * soft) + pebble * vec3(0.35, 0.4, 0.45);
            look.bump = 0.2;
        }
        case FIELD: {
            // Furrows, two to a block, with crumbs on their ridges.
            var ridge = 0.5;
            if top { ridge = 0.5 + 0.5 * cos((t.y + 0.5) * 0.7853982); }
            look.tint = vec3(0.45 + 0.75 * ridge + 0.25 * fine * (0.4 + ridge) + 0.15 * soft);
            look.bump = 0.3;
        }
        case STONE, BEDROCK, 59u, 60u, 61u, 62u, 63u, 64u: {
            let bands = blotch(t, layer, vec2(9.0, 3.0));
            let crack = step(abs(blotch(t, layer + 5.0, vec2(8.0, 6.0)) - 0.5), 0.022);
            look.tint = vec3(0.78 + 0.1 * fine + 0.32 * bands) * (1.0 - 0.32 * crack);
            look.bump = 0.14;
            look.roughness = 0.9;
            if block >= COAL && block <= STAR_ORE {
                // Round lumps of different sizes with a dark edge, lit from above.
                let c = floor(t / 5.0);
                var near = 9.0;
                var above = 0.0;
                for (var i = 0; i < 9; i++) {
                    let k = c + vec2(f32(i % 3) - 1.0, f32(i / 3) - 1.0);
                    let r = hash(vec3(k, layer + 30.0));
                    let middle = (k + 0.2 + 0.6 * vec2(r, fract(r * 47.0))) * 5.0;
                    let off = t + 0.5 - middle;
                    let far = length(off) / (1.4 + 1.5 * fract(r * 113.0));
                    if far < near { near = far; above = off.y; }
                }
                if near < 1.0 {
                    var colors = array(vec3(0.012, 0.012, 0.015), vec3(0.62, 0.17, 0.06), vec3(0.58, 0.33, 0.2),
                        vec3(0.72, 0.78, 0.9), vec3(0.1, 0.72, 0.85), vec3(0.4, 0.14, 0.95));
                    let kind = block - COAL;
                    look.tint = colors[kind] / base * (0.75 + 0.3 * fine + 0.12 * above);
                    var rough = array(0.6, 0.45, 0.55, 0.3, 0.12, 0.15);
                    look.roughness = rough[kind];
                    look.bump = 0.35;
                    // Diamonds and star ore glint in turns.
                    if kind >= 4u && fine > 0.55 {
                        let glint = pow(0.5 + 0.5 * sin(globals.time * 1.3 + fine * 60.0), 5.0);
                        look.glow = colors[kind] * (0.12 + 0.7 * glint) * f32(kind - 3u);
                    }
                } else if near < 1.45 {
                    look.tint *= 0.6;
                }
            }
        }
        case SAND, WHITE_SAND: {
            let ripple = 0.5 + 0.5 * sin((t.y + 5.0 * blotch(t, 1.0, vec2(13.0, 13.0))) * 0.9);
            look.tint = vec3(0.88 + 0.12 * fine + 0.08 * soft) + select(0.0, 0.05 * ripple, top);
            look.bump = 0.1;
        }
        case QUARTZ: {
            look.tint = vec3(0.7 + 0.3 * fine + 0.2 * soft);
            // Grains glitter in turns.
            let grain = hash(vec3(t, layer + 9.0));
            if grain > 0.975 {
                look.roughness = 0.2;
                look.glow = vec3(0.5, 0.6, 0.8) * pow(0.5 + 0.5 * sin(globals.time * 1.1 + fine * 60.0), 6.0);
            }
            look.bump = 0.12;
        }
        case SNOW: {
            look.tint = vec3(0.93 + 0.04 * fine + 0.06 * soft);
            // A few crystals catch the light.
            look.roughness = select(0.85, 0.25, fine > 0.985);
            look.bump = 0.1;
        }
        case GRAVEL: {
            let row = floor(t.y / 3.0);
            let stone = hash(vec3(floor((t.x + 2.0 * (row % 2.0)) / 4.0), row, layer));
            look.tint = vec3(0.62 + 0.6 * stone + 0.12 * fine) * mix(vec3(1.05, 1.0, 0.94), vec3(0.94, 1.0, 1.06), stone);
            look.bump = 0.26;
        }
        case GRANITE: {
            look.tint = vec3(0.82 + 0.25 * soft);
            if fine > 0.86 { look.tint *= vec3(1.45, 1.5, 1.55); }
            if fine < 0.14 { look.tint *= 0.5; }
            look.roughness = 0.6;
        }
        case SLATE: {
            let strata = hash(vec3(floor(t.y / 2.0), layer * f32(top), 3.0));
            look.tint = vec3(0.72 + 0.4 * strata + 0.12 * fine);
            look.roughness = 0.65;
        }
        case SANDSTONE: {
            let strata = hash(vec3(floor(t.y / 3.0), 11.0, 3.0));
            look.tint = vec3(0.82 + 0.22 * strata + 0.1 * fine);
        }
        case WOOD: {
            if top {
                let c = abs((t % vec2(TEXELS) + TEXELS) % vec2(TEXELS) - 7.5);
                let ring = floor(max(c.x, c.y));
                look.tint = select(vec3(1.5, 1.45, 1.25), vec3(1.15, 1.1, 1.0), ring % 2.0 == 0.0);
                if ring > 6.0 { look.tint = vec3(0.7); }
            } else {
                look.tint = vec3(0.62 + 0.55 * blotch(t, layer, vec2(1.6, 9.0)) + 0.12 * fine);
                look.bump = 0.25;
            }
        }
        case SILVER_WOOD: {
            if top {
                let c = abs((t % vec2(TEXELS) + TEXELS) % vec2(TEXELS) - 7.5);
                look.tint = vec3(select(1.0, 0.86, floor(max(c.x, c.y)) % 2.0 == 0.0)) * vec3(1.02, 1.0, 0.94);
            } else {
                // Smooth, with short dark lines across.
                let line = step(0.72, blotch(t, layer, vec2(4.5, 0.8)));
                look.tint = vec3(0.8 + 0.25 * blotch(t, layer + 3.0, vec2(3.0, 9.0)) + 0.05 * fine) * (1.0 - 0.45 * line);
                look.bump = 0.08;
            }
            look.roughness = 0.45;
        }
        case CHERRY_WOOD: {
            if top {
                let c = abs((t % vec2(TEXELS) + TEXELS) % vec2(TEXELS) - 7.5);
                let ring = floor(max(c.x, c.y));
                look.tint = select(vec3(1.45, 1.55, 1.3), vec3(1.2, 1.2, 1.1), ring % 2.0 == 0.0);
                if ring > 6.5 { look.tint = vec3(0.7); }
            } else {
                // Smooth bark that shines like silk, with pale bands around it.
                let band = step(0.7, blotch(t, layer, vec2(6.0, 0.9)));
                look.tint = vec3(0.78 + 0.3 * blotch(t, layer + 3.0, vec2(9.0, 1.6)) + 0.06 * fine);
                look.tint = mix(look.tint, vec3(1.5, 1.75, 1.6), 0.55 * band);
                look.bump = 0.12;
            }
            look.roughness = 0.5;
        }
        case SILVER_LEAVES: {
            // Green in the shade of the crown, silver at the tips.
            let leaf = blotch(t, layer, vec2(3.2, 2.2));
            look.tint = vec3(0.56 + 0.55 * leaf + 0.1 * fine) * mix(vec3(0.62, 0.92, 0.74), vec3(1.25, 1.08, 1.2), leaf * leaf);
            look.bump = 0.35;
            // Their pale undersides flash in the wind.
            let turn = sin(globals.time * 1.6 + fine * 400.0 + t.x * 0.08);
            if fine > 0.92 { look.tint *= 1.0 + 0.6 * smoothstep(0.3, 1.0, turn); }
        }
        case PLANKS: {
            let board = floor(t.y / 4.0);
            let seam = (t.y % 4.0 + 4.0) % 4.0 < 1.0 || ((t.x + board * 5.0) % 16.0 + 16.0) % 16.0 < 1.0;
            look.tint = vec3(0.86 + 0.16 * hash(vec3(board, layer, 5.0)) + 0.14 * blotch(t, layer, vec2(7.0, 1.0)));
            if seam { look.tint *= 0.68; }
            look.roughness = 0.8;
        }
        case MUD: {
            // Wet spots shine.
            let wet = smoothstep(0.5, 0.62, blotch(t, layer, vec2(9.0, 7.0)));
            look.tint = vec3(0.85 + 0.2 * fine + 0.2 * soft) * (1.0 - 0.45 * wet);
            look.roughness = mix(1.0, 0.22, wet);
            look.bump = 0.2 * (1.0 - wet);
        }
        case CHERRY_LEAVES: {
            let leaf = blotch(t, layer, vec2(2.6, 2.6));
            look.tint = vec3(0.62 + 0.42 * leaf + 0.14 * fine) * mix(vec3(1.0, 0.72, 0.84), vec3(1.05, 1.06, 1.04), leaf);
            if fine > 0.93 { look.tint = vec3(1.1, 1.55, 1.35); }
            look.bump = 0.35;
        }
        case CHALK: {
            let bands = blotch(t, layer, vec2(11.0, 3.0));
            let crack = step(abs(blotch(t, layer + 5.0, vec2(9.0, 7.0)) - 0.5), 0.02);
            look.tint = vec3(0.8 + 0.07 * fine + 0.2 * bands) * (1.0 - 0.2 * crack);
            look.bump = 0.1;
            // Splinters of crystal in the rock.
            let grain = hash(vec3(t, layer + 9.0));
            if grain > 0.988 {
                look.roughness = 0.15;
                look.glow = vec3(0.5, 0.4, 0.8) * pow(0.5 + 0.5 * sin(globals.time * 1.1 + fine * 60.0), 4.0);
            }
        }
        case LEAVES, NEEDLES, GLOOM_LEAVES, PALM_LEAVES, APPLE_LEAVES, PICKED_APPLES: {
            let long = select(vec2(2.5, 2.5), vec2(1.3, 4.0), block == NEEDLES);
            let leaf = blotch(t, layer, long);
            look.tint = vec3(0.4 + 0.85 * leaf + 0.2 * fine) * mix(vec3(0.85, 0.95, 1.0), vec3(1.15, 1.05, 0.9), leaf);
            look.bump = 0.4;
        }
        case ASHLAR, SUNSTONE, MOSSSTONE: {
            // Hewn stones of different sizes: in every metre one tall stone, two flat ones or four small ones.
            let pair = floor(t.y / 16.0);
            let x = t.x + 11.0 * (pair % 2.0) + floor(7.0 * hash(vec3(pair, layer, 2.0)));
            let column = floor(x / 22.0);
            let kind = hash(vec3(column, pair, layer + 6.0));
            var size = vec2(22.0, 8.0);
            if kind < 0.3 { size.y = 16.0; } else if kind > 0.65 { size.x = 11.0; }
            let cell = floor(vec2(x, t.y) / size);
            let at = vec2(x, t.y) - cell * size;
            let stone = hash(vec3(cell, layer + 3.0 * kind));
            let hue = hash(vec3(cell, layer + 11.0));
            let wide = blotch(t, layer, vec2(61.0, 43.0));
            look.tint = (0.72 + 0.36 * stone + 0.16 * wide) * mix(vec3(0.93, 0.98, 1.07), vec3(1.08, 1.0, 0.9), hue);
            look.bump = 0.09;
            look.roughness = 0.85;
            // Marks of the chisel run slanting over some, others are worn in soft hollows.
            if hue > 0.45 {
                look.tint *= 0.93 + 0.12 * hash(vec3(floor((t.x + t.y * select(1.0, -1.0, stone > 0.5)) / 2.0), cell.y, layer));
            } else {
                look.tint *= 0.88 + 0.2 * blotch(t, layer + 2.0, vec2(4.0, 3.0));
            }
            if block == MOSSSTONE {
                let moss = smoothstep(0.56, 0.7, blotch(t, layer, vec2(17.0, 12.0)) + 0.12 * step(at.y, 1.5));
                look.tint = mix(look.tint, vec3(0.5, 0.86, 0.36) * (0.85 + 0.3 * fine), 0.8 * moss);
                look.bump += 0.12 * moss;
            }
            // Joints, chipped corners, and edges that catch the light.
            let rim = min(at, size - 1.0 - at);
            let chipped = rim.x + rim.y < 3.0 && hash(vec3(cell, layer + 17.0)) > 0.6;
            if at.x < 1.0 || at.y < 1.0 || chipped {
                look.tint *= 0.58;
            } else if at.y > size.y - 1.5 || at.x > size.x - 1.5 {
                look.tint *= 1.14;
            } else if at.y < 2.0 {
                look.tint *= 0.86;
            }
        }
        case DARKSTONE, REDSTONE: {
            // One smooth block each with a chiselled frame.
            let at = fract(t / TEXELS) * TEXELS;
            let rim = min(min(at.x, at.y), min(15.0 - at.x, 15.0 - at.y));
            let stone = hash(vec3(floor(t / TEXELS), layer));
            look.tint = vec3(0.86 + 0.2 * stone + 0.14 * blotch(t, layer, vec2(6.0, 4.0)));
            look.bump = 0.05;
            look.roughness = 0.7;
            if rim < 1.0 {
                look.tint *= 0.66;
            } else if rim > 2.5 && rim < 3.5 {
                look.tint *= select(0.7, 1.35, at.y < 3.5 || at.x > 11.5);
            }
        }
        case NIGHTSTONE, RUNESTONE: {
            // Polished black with a few fine veins that glow faintly and breathe.
            let wide = blotch(t, layer, vec2(37.0, 31.0));
            look.tint = vec3(0.8 + 0.4 * wide + 0.05 * fine);
            look.roughness = 0.3;
            look.bump = 0.02;
            let breath = 0.65 + 0.35 * sin(globals.time * 0.8 + 9.0 * wide);
            let vein = abs(blotch(t + 7.0 * wide, layer + 5.0, vec2(23.0, 17.0)) - 0.5);
            look.glow = vec3(0.16, 0.07, 0.42) * smoothstep(0.012, 0.003, vein) * breath;
            if block == RUNESTONE {
                // One sign for each block: rhombs, angles and hourglasses.
                let c = (t % vec2(TEXELS) + TEXELS) % vec2(TEXELS);
                let x = abs(c.x - 7.5) - 0.5;
                let y = c.y - 7.5;
                let kind = u32(5.0 * hash(vec3(floor(t / TEXELS), layer + 1.0)));
                let up = select(y, -y, kind == 2u);
                var line = false;
                switch kind {
                    case 0u: { line = abs(x + abs(y) - 5.0) < 0.6 || x + abs(y) < 1.6; }
                    case 1u, 2u: { line = abs(up + x - 4.5) < 0.6 || abs(up + x - 0.5) < 0.6; }
                    case 3u: { line = abs(x - abs(y) + 0.5) < 0.6 || abs(abs(y) - 5.5) < 0.6; }
                    default: { line = abs(x + abs(y) - 5.0) < 0.6 || (abs(x - abs(y) + 0.5) < 0.6 && abs(y) > 2.6); }
                }
                line = line && x < 5.5;
                if line { look.glow = vec3(0.75, 0.35, 2.1) * breath; }
            }
        }
        case CACTUS: {
            let rib = (t.x % 4.0 + 4.0) % 4.0;
            look.tint = vec3(select(1.02, 0.7, rib < 1.0) + 0.1 * fine);
            if !top && rib == 2.0 && fine > 0.8 { look.tint = vec3(2.0, 1.6, 1.9); }
        }
        case ICE: {
            let scratch = step(0.93, blotch(vec2(t.x + t.y, t.x - t.y), layer, vec2(1.2, 14.0)));
            look.tint = vec3(0.86 + 0.2 * blotch(t, layer, vec2(11.0, 11.0))) + 0.3 * scratch;
            look.roughness = 0.18;
            look.bump = 0.03;
        }
        case ASH: {
            look.tint = vec3(0.7 + 0.35 * fine + 0.3 * soft);
            // Embers that breathe slowly.
            let spot = hash(vec3(t, layer + 9.0));
            if spot > 0.9965 {
                look.glow = vec3(3.2, 0.7, 0.08) * (0.55 + 0.45 * sin(globals.time * 1.3 + fine * 40.0));
            }
            look.bump = 0.2;
        }
        default: {}
    }
    return look;
}

fn wave(p: vec2<f32>, dir: vec2<f32>, freq: f32, speed: f32) -> vec2<f32> {
    return dir * cos(dot(p, dir) * freq + globals.time * speed);
}

// Slope of the water surface; the waves move south like the rivers.
fn water_slope(p: vec2<f32>) -> vec2<f32> {
    let q = p - vec2(0.0, globals.time * 0.7);
    let ripples = vec2(
        blotch(q * 3.0, 1.0, vec2(1.0, 1.0)) - 0.5,
        blotch(q * 3.0, 2.0, vec2(1.0, 1.0)) - 0.5,
    );
    return 0.035 * wave(p, vec2(0.28, 0.96), 1.1, -1.5) + 0.03 * wave(p, vec2(-0.6, 0.8), 1.9, -1.9)
        + 0.02 * wave(p, vec2(0.9, 0.44), 3.1, -2.6) + 0.1 * ripples;
}

// The same light as Bevy's `apply_pbr_lighting`, without what ground and water never use. Shadow maps, the
// most expensive part, are only read where a light arrives at all: not on sides turned away or out of reach.
fn light(pbr: PbrInput) -> vec4<f32> {
    let color = pbr.material.base_color;
    let rough = pbr.material.perceptual_roughness;
    let f0 = 0.16 * pbr.material.reflectance * pbr.material.reflectance;
    var in: lighting::LightingInput;
    in.layers[LAYER_BASE].NdotV = max(dot(pbr.N, pbr.V), 0.0001);
    in.layers[LAYER_BASE].N = pbr.N;
    in.layers[LAYER_BASE].R = reflect(-pbr.V, pbr.N);
    in.layers[LAYER_BASE].perceptual_roughness = rough;
    in.layers[LAYER_BASE].roughness = lighting::perceptualRoughnessToRoughness(rough);
    in.P = pbr.world_position.xyz;
    in.V = pbr.V;
    in.diffuse_color = color.rgb;
    in.metallic = 0.0;
    in.F0_dielectric = f0;
    in.F0_metallic = color.rgb;
    in.F_ab = lighting::F_AB(rough, in.layers[LAYER_BASE].NdotV);

    let view_z = dot(vec4(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z,
        view.view_from_world[3].z), pbr.world_position);
    var sum = ambient_light(pbr.world_position, pbr.N, pbr.V, in.layers[LAYER_BASE].NdotV, color.rgb, f0, rough,
        pbr.diffuse_occlusion);

    let cluster = clustering::view_fragment_cluster_index(pbr.frag_coord.xy, view_z, pbr.is_orthographic);
    let near = clustering::unpack_clusterable_object_index_ranges(cluster);
    for (var i = near.first_point_light_index_offset; i < near.first_spot_light_index_offset; i++) {
        let id = clustering::get_clusterable_object_id(i);
        let lamp = &clustered_lights.data[id];
        let way = (*lamp).position_radius.xyz - in.P;
        // Zero beyond the range of the light.
        if dot(way, way) * (*lamp).color_inverse_square_range.w >= 1.0 { continue; }
        var part = lighting::point_light(id, &in, true, true);
        if any(part > vec3(0.0)) {
            if ((*lamp).flags & POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
                part *= fetch_point_shadow(id, pbr.world_position, pbr.world_normal, pbr.frag_coord.xy);
            }
            sum += part;
        }
    }
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        var part = lighting::directional_light(i, &in, true);
        if any(part > vec3(0.0)) {
            if (lights.directional_lights[i].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
                part *= fetch_directional_shadow(i, pbr.world_position, pbr.world_normal, view_z, pbr.frag_coord.xy);
            }
            sum += part;
        }
    }
    let glow = pbr.material.emissive.rgb * color.a * mix(1.0, view.exposure, pbr.material.emissive.a);
    return vec4(view.exposure * sum + glow, color.a);
}

@fragment
fn fragment(vertex: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = vertex;
    let block = u32(in.color.a * 255.0 + 0.5);
    in.color.a = 1.0;
    var pbr = pbr_input_from_standard_material(in, is_front);
    let n = normalize(in.world_normal);
    let p = in.world_position.xyz;

    // Patterns fade out before they get smaller than a pixel.
    let pixel = length(fwidth(p)) * TEXELS;
    // Hewn stones are large, so they stay visible further away.
    let coarse = select(1.0, 2.0, (block >= ASHLAR && block <= MOSSSTONE) || block == DARKSTONE || block == REDSTONE);
    let detail = surface.detail * (1.0 - smoothstep(0.7, 2.6, pixel / coarse));
    let is_water = block == WATER;

    if is_water {
        let fade = surface.detail / (1.0 + 0.004 * pixel * pixel);
        let s = water_slope(p.xz) * fade;
        if abs(n.y) > 0.5 {
            pbr.N = normalize(vec3(-s.x, 1.0, -s.y) * sign(pbr.N.y));
        }
    } else if detail > 0.0 {
        let a = abs(n);
        let top = a.y > 0.5;
        // A little inside the block, so the cell is unambiguous.
        let q = p - n * 0.01;
        var uv = q.xz;
        var depth = q.y;
        if a.x > 0.5 { uv = q.zy; depth = q.x; }
        if a.z > 0.5 { uv = q.xy; depth = q.z; }
        let t = floor(uv * TEXELS);
        let layer = floor(depth) * 4.0 + a.x + 2.0 * a.y;
        let ao = in.color.rgb;
        // Pattern colours are relative; the vertex colour already holds shade and block colour.
        let look = pattern(block, t, layer, top, fract(q.y), block_color(block));
        var color = ao * mix(vec3(1.0), look.tint, detail);
        // A faint seam keeps single blocks readable.
        let edge = min(fract(uv), 1.0 - fract(uv));
        color *= 1.0 - 0.1 * detail * step(min(edge.x, edge.y), 1.0 / TEXELS);
        pbr.material.base_color = vec4(color, 1.0);
        pbr.material.perceptual_roughness = mix(1.0, look.roughness, detail);
        pbr.material.emissive = vec4(look.glow * detail, pbr.material.emissive.a);
        // Three numbers from one hash.
        let tilt = fract(hash(vec3(t, layer + 20.0)) * vec3(1.0, 256.0, 65536.0)) - 0.5;
        pbr.N = normalize(n + tilt * 2.0 * look.bump * detail);
    }

    if block == RUNESTONE {
        // The signs shine as far as one can see.
        pbr.material.emissive += vec4(vec3(0.11, 0.05, 0.31) * (surface.detail - detail), 0.0);
    }

    var out: FragmentOutput;
    out.color = light(pbr);
    if is_water && is_front {
        // Flat views mirror the sky (its colour at the horizon) and hide the river bed.
        let facing = clamp(dot(pbr.N, pbr.V), 0.0, 1.0);
        let mirror = 0.04 + 0.86 * pow(1.0 - facing, 4.0);
        out.color = vec4(mix(out.color.rgb, fog.base_color.rgb, mirror * 0.75), mix(out.color.a, 1.0, mirror));
    }
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}

// Only grass needs its own colour, to replace it with earth.
fn block_color(block: u32) -> vec3<f32> {
    if block == GLOOM_GRASS { return vec3(0.069, 0.098, 0.107); }
    if block == PETAL_GRASS { return vec3(0.181, 0.413, 0.076); }
    if block == LAVENDER_GRASS { return vec3(0.209, 0.270, 0.107); }
    if block == MOSS_GRASS { return vec3(0.054, 0.195, 0.030); }
    if block == DRY_GRASS { return vec3(0.413, 0.371, 0.089); }
    if block >= COAL && block <= STAR_ORE { return vec3(0.205); }
    return vec3(0.112, 0.337, 0.034);
}
