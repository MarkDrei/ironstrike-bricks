//! Shapes as distance functions: negative inside, zero on the surface. They melt into each other,
//! which gives grown forms instead of stuck-together balls.

use std::ops::*;
#[derive(Clone, Copy, Debug, Default)]
pub struct V {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
pub const fn v(x: f32, y: f32, z: f32) -> V {
    V { x, y, z }
}
impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        v(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        v(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f32> for V {
    type Output = V;
    fn mul(self, o: f32) -> V {
        v(self.x * o, self.y * o, self.z * o)
    }
}
impl Mul<V> for V {
    type Output = V;
    fn mul(self, o: V) -> V {
        v(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}
impl Div<V> for V {
    type Output = V;
    fn div(self, o: V) -> V {
        v(self.x / o.x, self.y / o.y, self.z / o.z)
    }
}
impl V {
    pub fn dot(self, o: V) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn norm(self) -> V {
        self * (1.0 / self.len().max(1e-9))
    }
    pub fn lerp(self, o: V, t: f32) -> V {
        self + (o - self) * t
    }
    pub fn rx(self, a: f32) -> V {
        let (q, c) = a.sin_cos();
        v(self.x, c * self.y - q * self.z, q * self.y + c * self.z)
    }
    pub fn ry(self, a: f32) -> V {
        let (q, c) = a.sin_cos();
        v(c * self.x + q * self.z, self.y, -q * self.x + c * self.z)
    }
    pub fn rz(self, a: f32) -> V {
        let (q, c) = a.sin_cos();
        v(c * self.x - q * self.y, q * self.x + c * self.y, self.z)
    }
}
pub fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn hash(x: i32, y: i32, z: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6b343)
        ^ (y as u32).wrapping_mul(0xd8163841)
        ^ (z as u32).wrapping_mul(0xcb1ab31f)
        ^ s.wrapping_mul(0x9e3779b9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a2d39);
    h ^= h >> 15;
    (h & 0xffffff) as f32 / 16777216.
}
pub fn noise(p: V) -> f32 {
    // -1..1
    let f = v(p.x.floor(), p.y.floor(), p.z.floor());
    let (i, j, k) = (f.x as i32, f.y as i32, f.z as i32);
    let q = p - f;
    let u = |t: f32| t * t * (3. - 2. * t);
    let (a, b, c) = (u(q.x), u(q.y), u(q.z));
    let h = |x, y, z| hash(i + x, j + y, k + z, 7);
    let l = |z| mix(mix(h(0, 0, z), h(1, 0, z), a), mix(h(0, 1, z), h(1, 1, z), a), b);
    mix(l(0), l(1), c) * 2. - 1.
}
pub fn fbm(mut p: V, n: i32) -> f32 {
    let mut a = 0.5;
    let mut r = 0.;
    for _ in 0..n {
        r += a * noise(p);
        p = p * 2.03 + v(3.1, 1.7, 5.2);
        a *= 0.5
    }
    r
}
/// Distance to the nearest border between cells.
pub fn cracks(p: V) -> f32 {
    let f = v(p.x.floor(), p.y.floor(), p.z.floor());
    let (mut a, mut b) = (9f32, 9f32);
    for i in -1..2 {
        for j in -1..2 {
            for k in -1..2 {
                let (x, y, z) = (f.x as i32 + i, f.y as i32 + j, f.z as i32 + k);
                let c =
                    v(x as f32 + hash(x, y, z, 1), y as f32 + hash(x, y, z, 2), z as f32 + hash(x, y, z, 3));
                let d = (c - p).len();
                if d < a {
                    b = a;
                    a = d
                } else if d < b {
                    b = d
                }
            }
        }
    }
    b - a
}
pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0. {
        return a.min(b);
    }
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0., 1.);
    mix(b, a, h) - k * h * (1. - h)
}
pub fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}
pub fn ball(p: V, c: V, r: f32) -> f32 {
    (p - c).len() - r
}
pub fn egg(p: V, c: V, r: V) -> f32 {
    let q = p - c;
    let a = (q / r).len();
    let b = (q / (r * r)).len();
    if b < 1e-6 {
        return -r.x.min(r.y).min(r.z);
    }
    a * (a - 1.) / b
}
/// Capsule whose radius changes from ra to rb.
pub fn limb(p: V, a: V, b: V, ra: f32, rb: f32) -> f32 {
    let (q, d) = (p - a, b - a);
    let t = (q.dot(d) / d.dot(d)).clamp(0., 1.);
    (q - d * t).len() - mix(ra, rb, t)
}
pub fn path(p: V, pts: &[(V, f32)], k: f32) -> f32 {
    pts.windows(2).fold(9., |d, w| smin(d, limb(p, w[0].0, w[1].0, w[0].1, w[1].1), k))
}
/// Chiselled boulder: many planes around a centre.
pub fn rock(p: V, c: V, size: V, seed: u32, planes: i32, k: f32) -> f32 {
    let q = p - c;
    let big = size.x.max(size.y).max(size.z);
    if q.len() > big * 1.3 + 0.25 {
        return q.len() - big * 1.15;
    }
    let q = q / size;
    let mut d = -9f32;
    for i in 0..planes {
        let y = 1. - 2. * (i as f32 + 0.5) / planes as f32;
        let r = (1. - y * y).sqrt();
        let a = i as f32 * 2.39996 + hash(i, 1, 0, seed) * 1.1 + seed as f32;
        let n = v(a.cos() * r, y + (hash(i, 2, 0, seed) - 0.5) * 0.35, a.sin() * r).norm();
        // Real length of the scaled normal keeps distances about right.
        let l = (n / size).len();
        let o = 0.76 + 0.24 * hash(i, 3, 0, seed);
        d = smax(d, (q.dot(n) - o) / l, k)
    }
    d
}
#[derive(Clone, Copy)]
pub struct S {
    pub d: f32,
    pub c: V,
    pub glow: V,
    pub rough: f32,
    pub bump: f32,
    pub alpha: f32,
    /// Fine pattern in `beasts.wesl`: HIDE, SKIN, CLOTH, HAIR, WOOD or FUR.
    pub kind: u8,
}
pub const HIDE: u8 = 0;
pub const SKIN: u8 = 1;
pub const CLOTH: u8 = 2;
pub const HAIR: u8 = 3;
pub const WOOD: u8 = 4;
pub const FUR: u8 = 5;
pub fn s(d: f32, c: V, rough: f32, bump: f32) -> S {
    S { d, c, glow: v(0., 0., 0.), rough, bump, alpha: 1., kind: HIDE }
}
pub fn lit(d: f32, c: V, g: V) -> S {
    S { d, c, glow: g, rough: 0.3, bump: 0., alpha: 1., kind: HIDE }
}
impl S {
    pub fn of(self, kind: u8) -> S {
        S { kind, ..self }
    }
    pub fn u(self, o: S, k: f32) -> S {
        let h = if k <= 0. {
            if self.d < o.d { 1. } else { 0. }
        } else {
            (0.5 + 0.5 * (o.d - self.d) / k).clamp(0., 1.)
        };
        S {
            d: smin(self.d, o.d, k),
            c: o.c.lerp(self.c, h),
            glow: o.glow.lerp(self.glow, h),
            rough: mix(o.rough, self.rough, h),
            bump: mix(o.bump, self.bump, h),
            alpha: mix(o.alpha, self.alpha, h),
            kind: if h > 0.5 { self.kind } else { o.kind },
        }
    }
}
pub fn rgb(h: u32) -> V {
    let f = |s: u32| (((h >> s) & 255) as f32 / 255.).powf(2.2);
    v(f(16), f(8), f(0))
}
