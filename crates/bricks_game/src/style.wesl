// Drawn parts of the overlay: round glass buttons with symbols, the touch stick, and the letter.

import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Look {
    // Number of the drawing, see `Icon` in style.rs.
    kind: f32,
    // 0 = button, 1 = pressed button, 2 = symbol alone.
    state: f32,
    unused_a: f32,
    unused_b: f32,
    color: vec4<f32>,
}

@group(1) @binding(0) var<uniform> look: Look;

fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    let t = clamp(dot(p - a, ab) / dot(ab, ab), 0.0, 1.0);
    return length(p - a - ab * t);
}

fn slab(p: vec2<f32>, half_size: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - half_size + r;
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn half_plane(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let n = normalize(vec2(b.y - a.y, a.x - b.x));
    return dot(p - a, n);
}

fn triangle(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>) -> f32 {
    let turn = sign(half_plane(c, a, b));
    return max(max(-half_plane(p, a, b) * turn, -half_plane(p, b, c) * turn), -half_plane(p, c, a) * turn);
}

fn chevron(p: vec2<f32>, y: f32) -> f32 {
    return seg(vec2(abs(p.x), p.y), vec2(0.0, y), vec2(0.36, y + 0.32)) - 0.075;
}

fn hull(p: vec2<f32>) -> f32 {
    return max(length((p - vec2(0.0, 0.14)) * vec2(1.0, 1.45)) - 0.58, 0.16 - p.y);
}

// Signed distance to a symbol inside the unit circle, y down.
fn symbol(kind: i32, p: vec2<f32>) -> f32 {
    let m = vec2(abs(p.x), p.y);
    switch kind {
        case 0 { return min(chevron(p, -0.42), chevron(p, -0.02)); }
        case 1 { let q = vec2(p.x, -p.y); return min(chevron(q, -0.42), chevron(q, -0.02)); }
        // Boat with a sail.
        case 4 {
            let sail = max(max(0.09 - p.x, p.y - 0.02), half_plane(p, vec2(0.09, -0.6), vec2(0.5, 0.02)));
            return min(min(hull(p), seg(p, vec2(0.0, 0.1), vec2(0.0, -0.58)) - 0.045), sail);
        }
        // Out of the boat.
        case 5 {
            let arrow = min(seg(p, vec2(0.0, -0.02), vec2(0.0, -0.5)), seg(m, vec2(0.0, -0.55), vec2(0.2, -0.34)));
            return min(hull(p), arrow - 0.065);
        }
        // World down and up: a planet with minus or plus.
        case 6, 7 {
            let ring = abs(length(p) - 0.54) - 0.05;
            var sign_ = seg(p, vec2(-0.22, 0.0), vec2(0.22, 0.0));
            if kind == 7 { sign_ = min(sign_, seg(p, vec2(0.0, -0.22), vec2(0.0, 0.22))); }
            return min(ring, sign_ - 0.07);
        }
        // Bag.
        case 8 {
            let body = abs(slab(p - vec2(0.0, 0.13), vec2(0.44, 0.36), 0.14)) - 0.05;
            let handle = max(abs(length(p - vec2(0.0, -0.25)) - 0.2) - 0.05, p.y + 0.25);
            let flap = seg(p, vec2(-0.4, 0.08), vec2(0.4, 0.08)) - 0.04;
            return min(min(body, handle), min(flap, slab(p - vec2(0.0, 0.14), vec2(0.08, 0.12), 0.04)));
        }
        // Console.
        case 9 {
            let q = vec2(p.x + 0.22, abs(p.y + 0.04));
            let arrow = seg(q, vec2(0.14, 0.0), vec2(-0.16, 0.28));
            return min(arrow, seg(p, vec2(0.1, 0.32), vec2(0.45, 0.32))) - 0.07;
        }
        case 10 { return slab(m - vec2(0.2, 0.0), vec2(0.09, 0.4), 0.05); }
        // Options: sliders.
        case 11 {
            var d = 1.0;
            for (var i = -1; i <= 1; i++) {
                let y = f32(i) * 0.32;
                let x = select(0.2, -0.2, i == 0);
                d = min(d, seg(p, vec2(-0.45, y), vec2(0.45, y)) - 0.04);
                d = min(d, length(p - vec2(x, y)) - 0.125);
            }
            return d;
        }
        // Heart.
        case 12 {
            let q = vec2(m.x, 0.42 - p.y) / 0.86;
            if q.x + q.y > 1.0 { return (length(q - vec2(0.25, 0.75)) - 0.3536) * 0.86; }
            let e = max(q.x + q.y, 0.0) * 0.5;
            let d = min(dot(q - vec2(0.0, 1.0), q - vec2(0.0, 1.0)), dot(q - e, q - e));
            return sqrt(d) * sign(q.x - q.y) * 0.86;
        }
        // Berry with a leaf.
        case 13 {
            let leaf = max(length(p - vec2(0.0, -0.3)) - 0.36, length(p - vec2(0.36, -0.62)) - 0.36);
            return min(length(p - vec2(-0.04, 0.16)) - 0.42, leaf);
        }
        // Moon.
        case 14 { return max(length(p) - 0.52, 0.44 - length(p - vec2(0.26, -0.18))); }
        // Bolt.
        case 15 {
            let upper = triangle(p, vec2(0.16, -0.62), vec2(-0.36, 0.1), vec2(0.08, 0.1));
            let lower = triangle(p, vec2(-0.16, 0.62), vec2(0.36, -0.1), vec2(-0.08, -0.1));
            return min(upper, lower) - 0.02;
        }
        // Open book.
        case 16 {
            let page = abs(slab(m - vec2(0.27, 0.02 + 0.1 * m.x), vec2(0.27, 0.36), 0.05)) - 0.045;
            let lines = seg(m, vec2(0.17, -0.1), vec2(0.38, -0.08)) - 0.035;
            return min(page, min(lines, seg(m, vec2(0.17, 0.12), vec2(0.38, 0.14)) - 0.035));
        }
        // Anchor.
        case 17 {
            let stem = min(seg(p, vec2(0.0, -0.26), vec2(0.0, 0.46)), seg(m, vec2(0.0, -0.12), vec2(0.24, -0.12)));
            let q = p - vec2(0.0, 0.04);
            let arc = max(abs(length(q) - 0.42) - 0.05, 0.12 - q.y);
            let tip = triangle(m, vec2(0.28, 0.2), vec2(0.56, 0.24), vec2(0.45, 0.0));
            return min(min(stem - 0.055, arc), min(tip, abs(length(p - vec2(0.0, -0.4)) - 0.11) - 0.045));
        }
        // Shield.
        case 18 {
            let edge = max(length(m - vec2(-0.32, -0.25)) - 0.82, -0.5 - p.y);
            return min(abs(edge + 0.07) - 0.06, length(p - vec2(0.0, -0.06)) - 0.15);
        }
        // Apple core with its stem.
        case 19 {
            let y = p.y - 0.08;
            let core = max(m.x - 0.08 - 1.1 * y * y, abs(y) - 0.42) * 0.8 - 0.07;
            return min(core, seg(p, vec2(0.0, -0.4), vec2(0.14, -0.7)) - 0.06);
        }
        case 23 { return seg(abs(p), vec2(0.0), vec2(0.28)) - 0.07; }
        // Tick.
        default { return min(seg(p, vec2(-0.3, 0.02), vec2(-0.08, 0.25)), seg(p, vec2(-0.08, 0.25), vec2(0.34, -0.24))) - 0.07; }
    }
}

fn linear(c: vec3<f32>) -> vec3<f32> {
    return pow(c, vec3(2.2));
}

// Paint a colour with this coverage over what is there.
fn over(under: vec4<f32>, color: vec3<f32>, a: f32) -> vec4<f32> {
    let alpha = a + under.a * (1.0 - a);
    return vec4((color * a + under.rgb * under.a * (1.0 - a)) / max(alpha, 1e-4), alpha);
}

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2(0.1031, 0.1147));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x * 17.0);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let top = mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x);
    return mix(top, mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

fn clouds(p: vec2<f32>) -> f32 {
    return noise(p) * 0.5 + noise(p * 2.1 + 7.0) * 0.27 + noise(p * 4.3 + 3.0) * 0.15 + noise(p * 9.1) * 0.08;
}

fn button(p: vec2<f32>, r: f32) -> vec4<f32> {
    let d = length(p) - r;
    let pressed = look.state == 1.0;
    let light = look.color.rgb;
    let y = p.y / r;
    let inside = 1.0 - smoothstep(-1.0, 0.5, d);
    let glass = mix(vec3(0.004, 0.007, 0.014), light, select(0.0, 0.45, pressed));
    // Darker towards the bottom, with a soft gleam at the top.
    var out = over(vec4(0.0), glass, inside * (0.46 + 0.14 * y));
    out = over(out, vec3(1.0), inside * 0.13 * smoothstep(0.1, -1.0, y));
    let rim = 1.0 - smoothstep(0.6, 1.8, abs(d + 1.8));
    out = over(out, select(vec3(1.0), light, pressed), rim * select(0.2 + 0.25 * smoothstep(0.5, -1.0, y), 1.0, pressed));
    return out;
}

fn stick(p: vec2<f32>, r: f32) -> vec4<f32> {
    let d = length(p) - r;
    let inside = 1.0 - smoothstep(-1.0, 0.5, d);
    var out = over(vec4(0.0), vec3(0.004, 0.007, 0.014), inside * (0.12 + 0.3 * pow(length(p) / r, 3.0)));
    out = over(out, vec3(1.0), 0.3 * (1.0 - smoothstep(0.6, 1.8, abs(d + 1.8))));
    // A small arrow head for each direction.
    let a = abs(p) / r;
    let q = select(a.yx, a, a.x < a.y);
    let head = seg(q, vec2(0.0, 0.84), vec2(0.075, 0.765)) - 0.018;
    return over(out, vec3(1.0), 0.65 * (1.0 - smoothstep(-0.6, 0.6, head * r)));
}

fn knob(p: vec2<f32>, r: f32) -> vec4<f32> {
    let d = length(p) - r;
    let inside = 1.0 - smoothstep(-1.0, 0.5, d);
    let shade = 0.75 - 0.35 * p.y / r;
    var out = over(vec4(0.0), vec3(shade), inside * 0.6);
    out = over(out, look.color.rgb, inside * 0.75 * smoothstep(0.42, 0.3, length(p) / r));
    return over(out, vec3(1.0), 0.8 * (1.0 - smoothstep(0.6, 1.8, abs(d + 1.8))));
}

fn wax(p: vec2<f32>, r: f32) -> vec4<f32> {
    let angle = atan2(p.y, p.x);
    // Pressed out unevenly around the stamp.
    let edge = r * (0.9 + 0.045 * sin(angle * 3.0 + 1.0) + 0.035 * sin(angle * 7.0));
    let d = length(p) - edge;
    let q = p / r;
    let ring = length(q) - 0.66;
    // Heights of rim, groove and symbol; their slope catches the light from the top left.
    let h = vec2(symbol(15, q), symbol(15, q + vec2(0.05, 0.05)));
    let mark = smoothstep(0.05, -0.05, h.x) - smoothstep(0.05, -0.05, h.y);
    let groove = exp(-pow(ring * 14.0, 2.0)) * dot(normalize(q + 1e-4), vec2(0.7, 0.7));
    let bulge = smoothstep(-0.28 * r, 0.0, d) * dot(normalize(q + 1e-4), vec2(-0.7, -0.7));
    var c = linear(vec3(0.62, 0.09, 0.08)) * (1.0 + 0.9 * bulge + 0.8 * groove - 0.6 * mark);
    c = mix(c, linear(vec3(0.97, 0.62, 0.5)), 0.75 * smoothstep(0.03, -0.03, h.x));
    c += vec3(0.25) * pow(max(0.0, 1.0 - length(q - vec2(-0.42, -0.5)) * 2.6), 2.0);
    var out = over(vec4(0.0), vec3(0.05, 0.02, 0.0), 0.5 * (1.0 - smoothstep(-0.1 * r, 0.1 * r, d - 0.02 * r)));
    return over(out, max(c, vec3(0.0)), 1.0 - smoothstep(-1.0, 0.6, d));
}

// An old letter, rolled up at the top and bottom, with worn edges.
fn parchment(uv: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let k = size.x / 700.0;
    let s = size / k;
    let p = uv * s;
    let roll = 25.0;
    let side = min(p.x, s.x - p.x);
    let left = p.x < s.x * 0.5;

    // Torn sides with a few deeper notches.
    let along = vec2(p.y * 0.045, select(9.0, 2.0, left));
    let torn = 15.0 + 9.0 * clouds(along) + 5.0 * noise(along * 7.0) + 16.0 * pow(noise(along * 0.9 + 5.0), 6.0);
    let depth = side - torn;
    var out = over(vec4(0.0), vec3(0.0), 0.4 * smoothstep(-13.0, 3.0, depth));

    let spots = clouds(p * 0.011);
    var c = mix(vec3(0.90, 0.79, 0.57), vec3(0.76, 0.6, 0.37), smoothstep(0.3, 0.75, spots));
    // Fibres and grain.
    c *= 0.955 + 0.09 * noise(p * vec2(0.05, 0.9)) * noise(p * 0.15);
    c *= 0.97 + 0.06 * hash(floor(p * 1.5));
    // Water stain with a darker rim.
    let stain = length((p - vec2(s.x * 0.83, s.y * 0.3)) * vec2(1.0, 1.15)) - 62.0 - 20.0 * clouds(p * 0.03);
    c *= 1.0 - 0.07 * smoothstep(3.0, -3.0, stain) - 0.13 * exp(-stain * stain * 0.05);
    // Folded once.
    let fold = p.x - s.x * 0.5 - 2.0 * noise(vec2(p.y * 0.05, 1.0));
    c *= 1.0 - 0.13 * exp(-fold * fold * 0.4) + 0.07 * exp(-(fold - 3.0) * (fold - 3.0) * 0.2);
    // Browned towards the edges.
    let worn = exp(-max(depth, 0.0) / (12.0 + 24.0 * noise(p * 0.03)));
    c = mix(c, vec3(0.36, 0.21, 0.1), 0.8 * worn);
    // The rolls throw a shadow on the sheet.
    let from_roll = min(p.y, s.y - p.y) - roll;
    c *= 1.0 - 0.5 * exp(-max(from_roll, 0.0) / select(7.0, 16.0, p.y < s.y * 0.5));
    let sheet = smoothstep(-0.8, 0.8, depth) * step(0.0, from_roll);
    out.a *= smoothstep(-4.0, 2.0, from_roll);
    out = over(out, linear(c), sheet);

    if from_roll < 2.0 {
        let y = select(s.y - p.y, p.y, p.y < s.y * 0.5) / roll * 2.0 - 1.0;
        let round = sqrt(max(1.0 - y * y, 0.0));
        let up = select(-y, y, p.y < s.y * 0.5);
        var r = mix(vec3(0.84, 0.70, 0.47), vec3(0.66, 0.49, 0.28), smoothstep(0.3, 0.75, clouds(p * vec2(0.02, 0.06))));
        r *= 0.42 + 0.62 * round - 0.22 * up;
        r *= 0.96 + 0.08 * noise(p * vec2(0.04, 1.1));
        let end = side - 5.0 - 3.0 * noise(vec2(p.y * 0.3, 4.0));
        // At the ends the layers of the roll can be seen.
        let layers = 0.75 + 0.25 * sin(length(vec2((end - 4.0) * 1.8, y * 9.0)) * 2.4);
        r = mix(r, vec3(0.4, 0.25, 0.13) * layers, smoothstep(9.0, 6.0, end));
        let cover = smoothstep(-0.8, 0.8, end) * smoothstep(1.02, 0.94, abs(y));
        out = over(out, linear(max(r, vec3(0.0))), cover);
    }
    return out;
}

// Height of old parchment: cockled in large waves, with soft wrinkles and pores.
fn hide(p: vec2<f32>) -> f32 {
    let bent = p + 14.0 * vec2(clouds(p * 0.02), clouds(p * 0.02 + 40.0));
    let wrinkles = abs(noise(bent * vec2(0.035, 0.06)) - 0.5) * 2.6 + abs(noise(bent * vec2(0.11, 0.08) + 9.0) - 0.5) * 1.1;
    return clouds(p * 0.012) * 6.0 + wrinkles + noise(p * 0.45) * 0.3 + noise(p * 1.1) * 0.16;
}

// The log book: two pages of parchment on a leather cover.
fn book(uv: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let k = size.x / 820.0;
    let s = size / k;
    let p = uv * s;
    let middle = s * 0.5;
    // Shadow and leather.
    var out = over(vec4(0.0), vec3(0.0), 0.55 * smoothstep(14.0, -6.0, slab(p - middle, middle - 12.0, 14.0)));
    let cover = slab(p - middle, middle - 8.0, 10.0);
    var leather = vec3(0.30, 0.16, 0.085) * (0.75 + 0.5 * clouds(p * 0.09));
    leather *= 1.0 + 0.35 * smoothstep(-5.0, -2.0, cover);
    out = over(out, linear(leather), smoothstep(0.7, -0.7, cover));

    // Worn edges, different on every side, with a few nicks.
    let rim = min(p, s - p);
    let along = select(vec2(p.x * 0.05, select(3.0, 11.0, p.y < middle.y)), vec2(p.y * 0.05, select(23.0, 17.0, p.x < middle.x)), rim.x < rim.y);
    let ragged = 15.0 + 3.5 * clouds(along) + 1.6 * noise(along * 9.0) + 9.0 * pow(noise(along * 1.3 + 5.0), 7.0);
    let depth = min(rim.x, rim.y) - ragged;
    // The sheets below look out at the sides.
    let sheets = rim.x - 10.5;
    let edges = vec3(0.72, 0.6, 0.41) * (0.72 + 0.28 * sin(p.x * 3.6));
    out = over(out, linear(edges), smoothstep(-0.5, 0.5, min(sheets, rim.y - 15.0)));

    let relief = hide(p) - hide(p + vec2(1.6, 1.6));
    let spots = clouds(p * 0.012 + 4.0);
    var c = mix(vec3(0.91, 0.81, 0.61), vec3(0.77, 0.61, 0.38), smoothstep(0.28, 0.78, spots));
    c *= 1.0 + clamp(relief * 0.17, -0.16, 0.14);
    // Blotches where the skin was thicker.
    c *= 0.94 + 0.12 * smoothstep(0.35, 0.65, clouds(p * 0.035 + 12.0));
    c *= 0.98 + 0.04 * hash(floor(p * 1.4));
    // Fine veins of the skin and dark specks.
    let vein = abs(clouds(p * vec2(0.02, 0.028) + 31.0) - 0.5);
    c *= 1.0 - 0.09 * smoothstep(0.018, 0.0, vein);
    c *= 1.0 - 0.3 * smoothstep(0.93, 0.98, noise(p * 0.33 + 50.0));
    // The ring of a cup, and damp in one corner.
    let ring = length(p - vec2(s.x * 0.9, s.y * 0.66)) - 31.0 - 2.0 * noise(p * 0.08);
    c *= 1.0 - 0.13 * exp(-ring * ring * 0.16) * noise(p * 0.05 + 2.0) * 1.5;
    let damp = length((p - vec2(s.x * 0.04, s.y * 0.95)) * vec2(1.0, 1.3)) - 95.0 - 40.0 * clouds(p * 0.025);
    c *= 1.0 - 0.07 * smoothstep(3.0, -3.0, damp) - 0.12 * exp(-damp * damp * 0.05);
    let worn = exp(-max(depth, 0.0) / (8.0 + 20.0 * noise(p * 0.03)));
    c = mix(c, vec3(0.36, 0.21, 0.1), 0.75 * worn);
    // Both pages bend down into the fold.
    let fold = abs(p.x - middle.x);
    c *= 1.0 - 0.62 * exp(-fold / 13.0) - 0.16 * exp(-fold / 46.0) + 0.07 * exp(-(fold - 70.0) * (fold - 70.0) / 900.0);
    out = over(out, linear(max(c, vec3(0.0))), smoothstep(-0.7, 0.7, depth));

    if look.state == 1.0 {
        // A ribbon hangs over the right page.
        let q = p - vec2(s.x - 74.0, 0.0);
        let end = 74.0 - 11.0 * (1.0 - abs(q.x) / 12.0);
        let ribbon = max(max(abs(q.x) - 12.0, 5.0 - q.y), q.y - end);
        out = over(out, vec3(0.03, 0.01, 0.0), 0.35 * smoothstep(5.0, -2.0, max(ribbon, abs(q.x - 2.0) - 12.0)));
        let weave = 0.86 + 0.1 * sin(q.x * 2.6) + 0.12 * noise(q * vec2(0.3, 0.12)) - 0.25 * exp(-pow((q.y - 16.0) * 0.2, 2.0));
        out = over(out, linear(vec3(0.66, 0.13, 0.09) * weave), smoothstep(0.6, -0.6, ribbon));
    }
    return out;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let kind = i32(look.kind);
    if kind == 30 { return parchment(in.uv, in.size); }
    if kind == 32 { return book(in.uv, in.size); }
    let p = (in.uv - 0.5) * in.size;
    let r = min(in.size.x, in.size.y) * 0.5;
    if kind == 20 { return stick(p, r); }
    if kind == 21 { return knob(p, r); }
    if kind == 31 { return wax(p, r); }
    var out = vec4(0.0);
    var reach = r * 1.4;
    if look.state < 2.0 {
        out = button(p, r);
        reach = r * 0.84;
    }
    let d = symbol(kind, p / reach) * reach;
    if look.state < 2.0 {
        out = over(out, vec3(0.0), 0.35 * (1.0 - smoothstep(-1.0, 3.0, d)));
        return over(out, vec3(1.0), 0.95 * (1.0 - smoothstep(-0.6, 0.6, d)));
    }
    return over(out, look.color.rgb, 1.0 - smoothstep(-0.6, 0.6, d));
}
