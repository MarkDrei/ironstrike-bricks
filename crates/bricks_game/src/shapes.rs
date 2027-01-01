//! Builds smooth 3D models (boat, workbench, tools) from curves: tubes, rounded boxes and free
//! surfaces. All parts of a model share one mesh and the wood material; colours are per vertex.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bricks_world::items::{Material as Stuff, Tool};
use bricks_world::knut;
use bricks_world::noise::value2;

pub const LIGHT_WOOD: Color = Color::srgb(0.78, 0.58, 0.37);
pub const WOOD: Color = Color::srgb(0.6, 0.41, 0.25);
pub const DARK_WOOD: Color = Color::srgb(0.38, 0.25, 0.15);
const STONE: Color = Color::srgb(0.55, 0.56, 0.58);
const GRANITE: Color = Color::srgb(0.62, 0.42, 0.36);
const IRON: Color = Color::srgb(0.3, 0.31, 0.34);

/// Material of all models: wood grain that is tinted by the vertex colours; and the same for shining metal.
#[derive(Resource, Clone)]
pub struct Wood(pub Handle<StandardMaterial>, pub Handle<StandardMaterial>);

pub struct ShapesPlugin;

impl Plugin for ShapesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, make_wood);
    }
}

fn make_wood(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    const SIZE: u32 = 128;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            // Long fibres along v, slightly wavy.
            let (u, v) = (x as f32 / SIZE as f32, y as f32 / SIZE as f32);
            let bent = u * 26.0 + 1.5 * value2(1, u * 3.0, v * 4.0);
            let g = 0.72 + 0.2 * value2(2, bent, v * 3.0) + 0.1 * value2(3, bent * 3.0, v * 9.0);
            // The first texel row is plain for parts without grain.
            let g = if x == 0 { 1.0 } else { g };
            let c = (g.min(1.0) * 255.0) as u8;
            data.extend([c, c, c, 255]);
        }
    }
    let mut image = Image::new(
        Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::MirrorRepeat,
        address_mode_v: ImageAddressMode::MirrorRepeat,
        ..ImageSamplerDescriptor::linear()
    });
    let plain = StandardMaterial {
        base_color_texture: Some(images.add(image)),
        perceptual_roughness: 0.75,
        reflectance: 0.3,
        double_sided: true,
        cull_mode: None,
        ..default()
    };
    let shiny = StandardMaterial { perceptual_roughness: 0.42, reflectance: 0.55, ..plain.clone() };
    commands.insert_resource(Wood(materials.add(plain), materials.add(shiny)));
}

#[derive(Clone)]
pub struct Shape {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
    /// First of the four corners of every narrow edge of a broad board.
    edges: Vec<u32>,
    /// 0 is the finest; round parts of the others have fewer corners, for the distance.
    level: usize,
    /// Applied to all parts added from now on.
    pub place: Transform,
    pub color: Color,
    /// Wood grain on the following parts.
    pub grain: bool,
}

impl Shape {
    pub fn new() -> Self {
        Self {
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            colors: Vec::new(),
            indices: Vec::new(),
            edges: Vec::new(),
            level: 0,
            place: Transform::IDENTITY,
            color: WOOD,
            grain: true,
        }
    }

    pub fn at_level(level: usize) -> Self {
        Self { level, ..Self::new() }
    }

    /// A surface through rows of points, `at(row, column)` = (position, normal). The grain follows
    /// the rows.
    pub fn grid(&mut self, rows: usize, columns: usize, at: impl Fn(usize, usize) -> (Vec3, Vec3)) {
        let first = self.positions.len() as u32;
        let color = self.color.to_linear().to_f32_array();
        let mut along = 0.0;
        for i in 0..rows {
            along += if i > 0 { at(i, 0).0.distance(at(i - 1, 0).0) } else { 0.0 };
            let mut across = 0.0;
            for j in 0..columns {
                let (p, n) = at(i, j);
                across += if j > 0 { p.distance(at(i, j - 1).0) } else { 0.0 };
                self.positions.push(self.place.transform_point(p).to_array());
                self.normals.push((self.place.rotation * n.normalize_or(Vec3::Y)).to_array());
                self.uvs.push(if self.grain { [0.02 + across, along * 0.7] } else { [0.0, 0.0] });
                self.colors.push(color);
            }
        }
        let c = columns as u32;
        for i in 0..rows as u32 - 1 {
            for j in 0..c - 1 {
                let a = first + i * c + j;
                for t in [[a, a + c, a + 1], [a + 1, a + c, a + c + 1]] {
                    // At the poles of a ball and the ends of a bar triangles have no area.
                    let [p, q, r] = t.map(|k| Vec3::from(self.positions[k as usize]));
                    if (q - p).cross(r - p).length_squared() > 1e-14 {
                        self.indices.extend(t);
                    }
                }
            }
        }
    }

    /// A smooth surface through points; normals follow from the neighbours.
    pub fn surface(&mut self, rows: usize, columns: usize, point: impl Fn(usize, usize) -> Vec3) {
        self.grid(rows, columns, |i, j| {
            let down = point((i + 1).min(rows - 1), j) - point(i.saturating_sub(1), j);
            let right = point(i, (j + 1).min(columns - 1)) - point(i, j.saturating_sub(1));
            (point(i, j), down.cross(right))
        });
    }

    /// A round bar along points (position, radius), closed at both ends.
    pub fn tube(&mut self, path: &[(Vec3, f32)]) {
        let sides = [14, 8, 5][self.level];
        let last = path.len() - 1;
        let path: Vec<_> =
            (0..=last).filter(|i| i % (1 << self.level) == 0 || *i == last).map(|i| path[i]).collect();
        let n = path.len();
        self.grid(n + 2, sides + 1, |i, j| {
            let k = i.clamp(1, n) - 1;
            let (centre, radius) = path[k];
            let ahead = (path[(k + 1).min(n - 1)].0 - path[k.saturating_sub(1)].0).normalize_or(Vec3::Y);
            let side = ahead.any_orthonormal_vector();
            let a = j as f32 / sides as f32 * TAU;
            let out = side * a.cos() + ahead.cross(side) * a.sin();
            match i {
                0 => (centre, -ahead),
                i if i == n + 1 => (centre, ahead),
                _ => (centre + out * radius, out),
            }
        });
    }

    /// A box with round edges and corners.
    pub fn rounded_box(&mut self, centre: Vec3, size: Vec3, round: f32) {
        let steps = [4, 2, 1][self.level];
        let inner = size / 2.0 - round;
        // Angles run through every quarter with both ends doubled, which leaves flat faces between.
        let quarter = |k: usize| (k % (steps + 1)) as f32 / steps as f32 * FRAC_PI_2;
        let (rows, columns) = (2 * (steps + 1) + 2, 4 * (steps + 1) + 1);
        self.grid(rows, columns, |i, j| {
            if i == 0 || i == rows - 1 {
                let y = if i == 0 { -1.0 } else { 1.0 };
                return (centre + Vec3::Y * y * size.y / 2.0, Vec3::Y * y);
            }
            let up = (i - 1) / (steps + 1);
            let pitch = quarter(i - 1) - FRAC_PI_2 * (1 - up) as f32;
            let j = j % (columns - 1);
            let q = j / (steps + 1);
            let yaw = quarter(j) + q as f32 * FRAC_PI_2;
            let n = Vec3::new(yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos());
            let corner = Vec3::new(
                if q == 0 || q == 3 { inner.x } else { -inner.x },
                if up == 1 { inner.y } else { -inner.y },
                if q < 2 { inner.z } else { -inner.z },
            );
            (centre + corner + n * round, n)
        });
    }

    /// A box with sharp edges around the origin; few corners, for things made of many boards.
    pub fn plank(&mut self, size: Vec3) {
        for (axis, along) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::X), (Vec3::Z, Vec3::Y)] {
            for n in [axis, -axis] {
                // Both broad sides stay: the edges are at most 6 cm wide, the board at least 20.
                if size.z < 0.065 && size.x > 0.19 && axis != Vec3::Z {
                    self.edges.push(self.positions.len() as u32);
                }
                let across = n.cross(along);
                let sign = |i: usize| i as f32 * 2.0 - 1.0;
                self.grid(2, 2, |i, j| ((n + along * sign(i) + across * sign(j)) * size / 2.0, n));
            }
        }
    }

    /// The head of a rivet: only a square that is lit like a dome, left out in the distance.
    pub fn rivet(&mut self, at: Vec3, out: Vec3, size: f32) {
        self.edges.push(self.positions.len() as u32);
        let up = if out.y.abs() > 0.9 { Vec3::Z } else { Vec3::Y };
        let side = out.cross(up);
        let sign = |i: usize| i as f32 * 2.0 - 1.0;
        self.grid(2, 2, |i, j| {
            let off = up * sign(i) + side * sign(j);
            (at + off * size / 2.0, out + off * 0.7)
        });
    }

    /// Copy another model into this one.
    pub fn add(&mut self, other: &Shape, at: Transform) {
        let first = self.positions.len() as u32;
        self.positions.extend(other.positions.iter().map(|&p| at.transform_point(p.into()).to_array()));
        self.normals.extend(other.normals.iter().map(|&n| (at.rotation * Vec3::from(n)).to_array()));
        self.uvs.extend(&other.uvs);
        self.colors.extend(&other.colors);
        self.indices.extend(other.indices.iter().map(|i| i + first));
        self.edges.extend(other.edges.iter().map(|i| i + first));
    }

    /// The same without the narrow edges of boards, for shadows and the distance.
    pub fn coarse(&self) -> Self {
        let mut keep = vec![true; self.positions.len()];
        for &e in &self.edges {
            keep[e as usize..e as usize + 4].fill(false);
        }
        fn kept<T: Copy>(all: &[T], keep: &[bool]) -> Vec<T> {
            all.iter().zip(keep).filter(|(_, k)| **k).map(|(v, _)| *v).collect()
        }
        let place = keep.iter().scan(0, |n, &k| {
            *n += k as u32;
            Some(*n - k as u32)
        });
        let place: Vec<u32> = place.collect();
        let used = self.indices.iter().filter(|i| keep[**i as usize]);
        Self {
            positions: kept(&self.positions, &keep),
            normals: kept(&self.normals, &keep),
            uvs: kept(&self.uvs, &keep),
            colors: kept(&self.colors, &keep),
            indices: used.map(|i| place[*i as usize]).collect(),
            edges: Vec::new(),
            ..self.clone()
        }
    }

    /// Corners and colour of every triangle.
    #[cfg(test)]
    pub fn triangles(&self) -> impl Iterator<Item = ([Vec3; 3], [f32; 4])> + '_ {
        self.indices
            .chunks(3)
            .map(|t| ([0, 1, 2].map(|k| self.positions[t[k] as usize].into()), self.colors[t[0] as usize]))
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// A ball with a slightly uneven surface.
    pub fn blob(&mut self, centre: Vec3, radius: f32, [rows, columns]: [usize; 2], uneven: f32) {
        self.grid(rows, columns, |i, j| {
            let pitch = (i as f32 / (rows - 1) as f32 - 0.5) * PI;
            let yaw = (j % (columns - 1)) as f32 / (columns - 1) as f32 * TAU;
            let n = Vec3::new(yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos());
            let r =
                radius * (1.0 + uneven * (n.x * 9.0 + centre.z * 40.0).sin() * (n.y * 8.0 + n.z * 7.0).cos());
            (centre + n * r, n)
        });
    }

    /// Turns all triangles to the side of their normals. The material lights them from the side they are wound for, and
    /// those of `tube` are wound inwards.
    pub fn outward(mut self) -> Self {
        for t in self.indices.as_chunks_mut::<3>().0 {
            let [p, q, r] = t.map(|k| Vec3::from(self.positions[k as usize]));
            let n: Vec3 = t.iter().map(|k| Vec3::from(self.normals[*k as usize])).sum();
            if (q - p).cross(r - p).dot(n) < 0.0 {
                t.swap(1, 2);
            }
        }
        self
    }

    pub fn build(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.insert_indices(Indices::U32(self.indices));
        mesh
    }
}

/// Points of a curve with `n` pieces.
pub fn curve(n: usize, f: impl Fn(f32) -> (Vec3, f32)) -> Vec<(Vec3, f32)> {
    (0..=n).map(|i| f(i as f32 / n as f32)).collect()
}

/// Boat hull lines at `t` from stern (0) to bow (1): (z, half width, keel height, rim height).
fn hull_line(t: f32) -> (f32, f32, f32, f32) {
    let aft = ((0.45 - t) / 0.45).max(0.0);
    let fore = ((t - 0.45) / 0.55).max(0.0);
    let half = 0.8 - 0.24 * aft * aft - 0.79 * fore.powf(2.4);
    let keel = -0.3 + 0.06 * aft * aft + 0.55 * fore.powf(3.0);
    (1.6 - 3.9 * t, half, keel, 0.36 + 0.1 * aft * aft + 0.42 * fore * fore)
}

/// Rowing boat floating at y = 0, bow towards -z.
pub fn boat() -> Mesh {
    const ROWS: usize = 28;
    const COLUMNS: usize = 25;
    let mut s = Shape::new();
    let section = |i: usize, j: usize, inside: bool| {
        let (z, half, keel, rim) = hull_line(i as f32 / (ROWS - 1) as f32);
        let a = (j as f32 / (COLUMNS - 1) as f32 * 2.0 - 1.0) * FRAC_PI_2;
        // The inner floor stays above the water surface.
        let (half, keel) =
            if inside { ((half - 0.05).max(0.0), (keel + 0.06).max(-0.03)) } else { (half, keel) };
        Vec3::new(half * a.sin(), keel + (rim - keel) * (1.0 - a.cos()), z)
    };
    s.color = WOOD;
    s.surface(ROWS, COLUMNS, |i, j| section(i, j, false));
    s.color = LIGHT_WOOD;
    s.surface(ROWS, COLUMNS, |i, j| section(i, j, true));
    // Stern board.
    s.color = WOOD;
    for z in [0.0, -0.05] {
        s.surface(2, COLUMNS, |i, j| {
            let p = section(0, j, false);
            Vec3::new(p.x, if i == 0 { p.y } else { 0.46 }, p.z + z)
        });
    }
    // Rims, keel and strakes.
    s.color = DARK_WOOD;
    for side in [-1.0, 1.0] {
        s.tube(&curve(24, |t| {
            let (z, half, _, rim) = hull_line(t);
            (Vec3::new(side * half, rim, z), 0.045)
        }));
        for (height, width) in [(0.35f32, 0.012), (0.68, 0.012)] {
            s.tube(&curve(24, |t| {
                let (z, half, keel, rim) = hull_line(t);
                let a = (1.0 - height).acos();
                (Vec3::new(side * half * a.sin(), keel + (rim - keel) * height, z), width)
            }));
        }
    }
    s.tube(&curve(12, |t| (Vec3::new((t - 0.5) * 1.12, 0.46, 1.6), 0.045)));
    s.tube(&curve(24, |t| {
        let (z, _, keel, rim) = hull_line(t);
        (Vec3::new(0.0, if t > 0.99 { rim } else { keel }, z), 0.04)
    }));
    // Benches and floor boards.
    s.color = LIGHT_WOOD;
    for (z, w) in [(0.85, 1.36), (-0.35, 1.42)] {
        s.rounded_box(Vec3::new(0.0, 0.2, z), Vec3::new(w, 0.06, 0.3), 0.025);
    }
    for x in [-0.27, 0.0, 0.27] {
        s.rounded_box(Vec3::new(x, 0.0, 0.2), Vec3::new(0.24, 0.035, 2.3), 0.015);
    }
    // Rowlocks and the curved lantern post.
    s.color = IRON;
    s.grain = false;
    for side in [-1.0, 1.0] {
        s.tube(&curve(10, |t| {
            let a = PI * t;
            (Vec3::new(side * 0.8, 0.5 - 0.05 * a.sin(), 0.25 + 0.05 * a.cos()), 0.012)
        }));
    }
    s.tube(&curve(18, |t| {
        let bend = (t - 0.45).max(0.0) / 0.55;
        (Vec3::new(0.0, 0.7 + 1.24 * t - 0.25 * bend * bend, -2.1 + 0.42 * bend.powf(1.5)), 0.022 - 0.006 * t)
    }));
    s.place = Transform::from_translation(LANTERN);
    // Foot, corner posts and a roof with a chimney.
    let [w, h] = LANTERN_GLASS;
    for (y, wide) in [(-h / 2.0 - 0.02, w + 0.05), (h / 2.0 + 0.015, w + 0.06)] {
        s.rounded_box(Vec3::Y * y, Vec3::new(wide, 0.035, wide), 0.012);
    }
    // A bar all around between the world and how far the boat gets.
    s.rounded_box(Vec3::Y * -0.075, Vec3::new(w + 0.014, 0.014, w + 0.014), 0.004);
    for [x, z] in [[-1.0, -1.0], [-1.0, 1.0], [1.0, -1.0], [1.0, 1.0]] {
        let at = Vec3::new(x, 0.0, z) * (w / 2.0 + 0.004);
        s.tube(&[(at - Vec3::Y * h / 2.0, 0.012), (at + Vec3::Y * h / 2.0, 0.012)]);
    }
    s.tube(&[-0.01, 0.03, 0.07, 0.075, 0.115, 0.13].map(|y| {
        let r = if y < 0.071 { 0.15 - 1.5 * y } else { 0.05 - 0.2 * (y - 0.075) };
        (Vec3::Y * (h / 2.0 + 0.035 + y), r)
    }));
    s.build()
}

/// The chest in the bow of the boat with the linings of Knut Ballast (`bricks_world::knut`).
pub fn boat_chest(linings: u32) -> Mesh {
    let has = |lining: u32| linings & lining != 0;
    let mut s = Shape::new();
    let [body, lid] = if has(knut::STONE) {
        [Color::srgb(0.62, 0.25, 0.18), Color::srgb(0.5, 0.17, 0.13)]
    } else {
        [LIGHT_WOOD, WOOD]
    };
    s.color = body;
    s.rounded_box(Vec3::new(0.0, 0.14, -1.0), Vec3::new(0.56, 0.24, 0.36), 0.02);
    s.color = lid;
    s.rounded_box(Vec3::new(0.0, 0.3, -1.0), Vec3::new(0.6, 0.09, 0.4), 0.035);
    s.color = if has(knut::TREASURE) { Color::srgb(0.55, 0.57, 0.62) } else { IRON };
    for x in [-0.19, 0.19] {
        s.rounded_box(Vec3::new(x, 0.18, -1.0), Vec3::new(0.045, 0.345, 0.415), 0.012);
    }
    s.rounded_box(Vec3::new(0.0, 0.25, -0.805), Vec3::new(0.08, 0.1, 0.03), 0.01);
    s.grain = false;
    if has(knut::METAL) {
        // Panes between the bands.
        s.color = Color::srgb(0.74, 0.92, 0.97);
        for (x, wide) in [(-0.1, 0.1), (0.1, 0.1)] {
            s.rounded_box(Vec3::new(x, 0.13, -0.818), Vec3::new(wide, 0.13, 0.02), 0.006);
        }
        s.rounded_box(Vec3::new(0.0, 0.343, -1.0), Vec3::new(0.3, 0.016, 0.24), 0.006);
    }
    if has(knut::TREASURE) {
        // Iron at the corners, crystals along the lid.
        s.color = Color::srgb(0.55, 0.57, 0.62);
        for (x, z) in [(-0.27, -0.83), (0.27, -0.83), (-0.27, -1.17), (0.27, -1.17)] {
            s.rounded_box(Vec3::new(x, 0.15, z), Vec3::new(0.06, 0.26, 0.06), 0.012);
        }
        let colors = [[0.98, 0.45, 0.72], [0.4, 0.68, 1.0], [0.45, 0.95, 0.76]];
        for (i, x) in [-0.25f32, -0.11, 0.0, 0.11, 0.25].into_iter().enumerate() {
            let [r, g, b] = colors[i % 3];
            s.color = Color::srgb(r, g, b);
            let at = Vec3::new(x, 0.33, -0.87);
            let tip = at + Vec3::new(x * 0.15, 0.1 - 0.03 * (i % 2) as f32, 0.02);
            s.tube(&[(at, 0.02), (at.lerp(tip, 0.6), 0.024), (tip, 0.002)]);
        }
    }
    if has(knut::LOOT) {
        // Roots that hold it from all sides.
        for (i, lean) in [0.06f32, -0.05, 0.03].into_iter().enumerate() {
            s.color = if i == 1 { Color::srgb(0.36, 0.3, 0.17) } else { Color::srgb(0.27, 0.2, 0.13) };
            s.tube(&curve(48, |t| {
                let a = t * TAU;
                let corner = |v: f32| v.signum() * v.abs().powf(0.45);
                let y = 0.07 + 0.07 * i as f32 + lean * (a * 2.0 + i as f32).sin();
                let at = Vec3::new(0.305 * corner(a.sin()), y, -1.0 + 0.205 * corner(a.cos()));
                (at, 0.014 + 0.005 * (a * 5.0 + i as f32).sin())
            }));
        }
        // Two go over the lid, where the rower sees them.
        for side in [-1.0f32, 1.0] {
            s.tube(&curve(40, |t| {
                let a = t * TAU;
                let corner = |v: f32| v.signum() * v.abs().powf(0.45);
                let x = side * (0.235 + 0.035 * (a * 2.0 + side).sin());
                let at = Vec3::new(x, 0.18 + 0.175 * corner(a.sin()), -1.0 + 0.215 * corner(a.cos()));
                (at, 0.016 + 0.005 * (a * 5.0).sin())
            }));
        }
    }
    if has(knut::TOOLS) {
        // Stone hearts glow in the floor.
        for (x, z) in [(-0.2, -0.8), (0.2, -0.8), (-0.2, -1.2), (0.2, -1.2)] {
            s.color = Color::srgb(0.42, 0.4, 0.42);
            s.blob(Vec3::new(x, 0.05, z), 0.06, [6, 9], 0.15);
            s.color = Color::srgb(1.0, 0.42, 0.12);
            s.blob(Vec3::new(x * 1.02, 0.06, -1.0 + (z + 1.0) * 1.18), 0.032, [5, 7], 0.0);
        }
    }
    s.build()
}

/// Centre of the lantern glass of the boat.
pub const LANTERN: Vec3 = Vec3::new(0.0, 1.33, -1.68);
/// Its width and height.
const LANTERN_GLASS: [f32; 2] = [0.25, 0.44];

/// The glowing glass, with flat sides for the numerals.
pub fn lantern_glass() -> Mesh {
    let mut s = Shape::new();
    s.color = Color::WHITE;
    s.grain = false;
    let [w, h] = LANTERN_GLASS;
    s.rounded_box(Vec3::ZERO, Vec3::new(w, h, w), 0.02);
    s.build()
}

/// The strokes of a letter of height 1 that starts at x = 0, with serifs, and its width. A stroke is a band: rows of its
/// two sides.
fn letter(sign: char) -> (Vec<Vec<[Vec2; 2]>>, f32) {
    const THICK: f32 = 0.18;
    const THIN: f32 = 0.085;
    let band = |a: [f32; 2], b: [f32; 2], side: Vec2| {
        let (a, b) = (Vec2::from(a), Vec2::from(b));
        let n = (a.distance(b) / 0.07).ceil().max(3.0) as usize;
        (0..=n).map(|i| a.lerp(b, i as f32 / n as f32)).map(|p| [p - side, p + side]).collect::<Vec<_>>()
    };
    let down = |x: f32, to: f32, thick: f32| band([x, 1.0], [to, 0.0], Vec2::X * thick / 2.0);
    let flat = |x: f32, to: f32, y: f32| band([x, y], [to, y], Vec2::Y * 0.03);
    let foot = |x: f32| flat(x - 0.18, x + 0.18, 0.03);
    let head = |x: f32| flat(x - 0.18, x + 0.18, 0.97);
    let round = |x: f32, a: f32, b: f32, w: f32| {
        (0..=16)
            .map(|i| Vec2::from_angle(a + (b - a) * i as f32 / 16.0))
            .map(|d| [0.0, 1.0].map(|k| Vec2::new(x, 0.5) + d * Vec2::new(w - THICK * k, 0.5 - 0.05 * k)))
            .collect::<Vec<_>>()
    };
    match sign {
        'I' => (vec![down(0.18, 0.18, THICK), foot(0.18), head(0.18)], 0.36),
        'V' => (vec![down(0.18, 0.5, THICK), down(0.82, 0.5, THIN), head(0.18), head(0.82)], 1.0),
        'X' => {
            let ends = [foot(0.18), foot(0.8), head(0.18), head(0.8)];
            ([down(0.18, 0.8, THICK), down(0.8, 0.18, THIN)].into_iter().chain(ends).collect(), 0.98)
        }
        'L' => {
            let end = band([0.68, 0.0], [0.68, 0.24], Vec2::X * 0.03);
            (vec![down(0.18, 0.18, THICK), head(0.18), flat(0.0, 0.71, 0.03), end], 0.71)
        }
        'C' => (vec![round(0.48, 0.75, TAU - 0.75, 0.48)], 0.86),
        'D' => (
            vec![down(0.18, 0.18, THICK), foot(0.18), head(0.18), round(0.26, -FRAC_PI_2, FRAC_PI_2, 0.6)],
            0.86,
        ),
        'M' => {
            let ends = [foot(0.18), foot(1.02), head(0.18), head(1.02)];
            let strokes = [
                down(0.18, 0.18, THIN),
                down(0.18, 0.6, THICK),
                down(1.02, 0.6, THIN),
                down(1.02, 1.02, THICK),
            ];
            (strokes.into_iter().chain(ends).collect(), 1.2)
        }
        // Without end: a lying eight, broad where it turns.
        _ => {
            let at = |a: f32| Vec2::new(0.65 + 0.58 * a.sin(), 0.5 + 0.33 * (2.0 * a).sin());
            let eight = (0..=40).map(|i| {
                let a = i as f32 / 40.0 * TAU;
                let side = (at(a + 0.01) - at(a - 0.01)).normalize().perp() * (0.045 + 0.04 * a.sin().abs());
                [at(a) - side, at(a) + side]
            });
            (vec![eight.collect()], 1.3)
        }
    }
}

/// Numerals on the front and back of the lantern glass: (text, centre on the glass, height). They look forged: every
/// stroke has a ridge, one side of it in the shade, and uneven dents.
pub fn numerals(all: &[(String, Vec2, f32)]) -> Mesh {
    const GAP: f32 = 0.1;
    let mut s = Shape::new();
    s.grain = false;
    let [w, _] = LANTERN_GLASS;
    for (text, at, height) in all {
        let width = text.chars().map(|c| letter(c).1 + GAP).sum::<f32>() - GAP;
        // Long ones get smaller to stay on their part of the glass.
        let room = (w / 2.0 - 0.02 - at.x.abs()) * 2.0;
        let size = height.min(room / width);
        for face in [0.0, PI] {
            let flat = Transform::from_translation(at.extend(w / 2.0 + 0.001)).with_scale(Vec3::splat(size));
            s.place = Transform::from_rotation(Quat::from_rotation_y(face)) * flat;
            let mut x = -width / 2.0;
            for c in text.chars() {
                let (strokes, wide) = letter(c);
                for (n, [a, b]) in strokes.iter().flat_map(|l| l.windows(2)).map(|r| [r[0], r[1]]).enumerate()
                {
                    for side in 0..2 {
                        let dent = value2(7, x * 31.0 + n as f32 * 1.7, side as f32 * 5.3);
                        let tone = [0.02, 0.4][side] + [0.3, 0.6][side] * dent;
                        s.color = Color::linear_rgb(tone, tone, tone);
                        s.grid(2, 2, |i, j| {
                            let row = [a, b][i];
                            let ridge = (row[0] + row[1]) / 2.0;
                            let (p, z) = if j == side { (row[side], 0.0) } else { (ridge, 0.03) };
                            ((p + Vec2::new(x, -0.5)).extend(z), Vec3::Z)
                        });
                    }
                }
                x += wide + GAP;
            }
        }
    }
    s.build()
}

/// An oar; the origin is in the rowlock, the blade points to +x.
pub fn oar() -> Mesh {
    let mut s = Shape::new();
    s.color = LIGHT_WOOD;
    s.tube(&curve(6, |t| (Vec3::X * (t * 1.75 - 0.55), 0.024)));
    s.surface(13, 9, |i, j| {
        let t = i as f32 / 12.0;
        let w = 0.09 * (1.0 - (2.0 * t - 1.1).abs().powf(3.0) * 0.75);
        let u = j as f32 / 4.0 - 1.0;
        Vec3::new(1.15 + 0.5 * t, 0.018 * (1.0 - u * u), u * w)
    });
    s.build()
}

/// A flame around the origin, 0.3 m high.
pub fn flame() -> Mesh {
    let mut s = Shape::new();
    s.grain = false;
    s.color = Color::WHITE;
    s.tube(&curve(12, |t| {
        let belly = (t * PI).sin().max(0.0).powf(0.7) * (1.0 - t * 0.75);
        (Vec3::new(0.012 * (t * 7.0).sin(), t * 0.3 - 0.12, 0.0), 0.085 * belly)
    }));
    s.build()
}

/// The two logs of a campfire in the cell 0..1.
pub fn campfire(level: usize) -> Shape {
    let mut s = Shape::at_level(level);
    s.color = DARK_WOOD;
    for turn in [0.6, -0.6] {
        let turn = Quat::from_rotation_y(turn);
        s.tube(&curve(6, |t| {
            let at = Vec3::new(t - 0.5, 0.01 * (t * 9.0).sin(), 0.0);
            (Vec3::new(0.5, 0.08, 0.5) + turn * at, 0.075 + 0.012 * (t * 12.0).sin())
        }));
    }
    s
}

/// Berry bush in the middle of the cell floor (origin), with or without berries.
/// Berry bush; `level` 0 is for looking at it closely, 1 and 2 are for a distance where corners and berries
/// are only a few pixels large.
pub fn bush(berries: bool, level: usize) -> Shape {
    let (leaves, berry) = [([8, 12], [5, 7]), ([5, 8], [3, 5]), ([4, 6], [3, 4])][level];
    let mut s = Shape::new();
    s.grain = false;
    let blobs = [
        (Vec3::new(0.0, 0.42, 0.0), 0.3),
        (Vec3::new(0.24, 0.27, 0.1), 0.23),
        (Vec3::new(-0.22, 0.3, 0.12), 0.24),
        (Vec3::new(0.08, 0.25, -0.25), 0.23),
        (Vec3::new(-0.1, 0.2, 0.27), 0.2),
    ];
    for (i, (centre, r)) in blobs.into_iter().enumerate() {
        let k = i as f32 * 0.035;
        s.color = Color::srgb(0.2 + k, 0.42 + k, 0.17);
        s.blob(centre, r, leaves, 0.1);
    }
    if berries {
        s.color = Color::srgb(0.3, 0.22, 0.72);
        for i in 0..14 {
            // Spread over the outside of the blobs.
            let (centre, r) = blobs[i % blobs.len()];
            let yaw = i as f32 * 2.4;
            let n = Vec3::new(yaw.cos(), 0.25 + 0.12 * (i % 4) as f32, yaw.sin()).normalize();
            let away = if centre.x == 0.0 { n } else { (n + centre.with_y(0.0) * 3.0).normalize() };
            s.blob(centre + away * r, 0.045, berry, 0.0);
        }
    }
    s
}

/// An open bar with few sides, lit from above, so that bunches of it shine from every side.
fn stalk(s: &mut Shape, path: &[(Vec3, f32)], sides: usize) {
    s.grid(path.len(), sides + 1, |i, j| {
        let a = (j % sides) as f32 / sides as f32 * TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        (path[i].0 + out * path[i].1, out + Vec3::Y * 1.2)
    });
}

/// Apples on the sides and below a cube of leaves around the origin.
pub fn apples(level: usize) -> Shape {
    let mut s = Shape::at_level(level);
    s.grain = false;
    let places =
        [(0.5, -0.12, 0.2), (0.16, -0.24, -0.5), (-0.5, 0.1, -0.2), (-0.22, -0.28, 0.5), (0.1, -0.52, 0.06)];
    for (i, at) in places.into_iter().take([5, 4, 3][level]).enumerate() {
        let at = Vec3::from(at) * Vec3::new(1.06, 1.0, 1.06);
        let ripe = (i as f32 * 1.9).sin() * 0.5 + 0.5;
        s.color = Color::srgb(0.84, 0.1 + 0.2 * ripe, 0.1);
        s.blob(at, 0.115, [[6, 9], [4, 5], [3, 5]][level], 0.0);
        if level == 0 {
            s.color = Color::srgb(0.3, 0.2, 0.1);
            stalk(&mut s, &[(at + Vec3::Y * 0.1, 0.011), (at + Vec3::new(0.01, 0.19, 0.0), 0.014)], 3);
        }
    }
    s
}

/// A young apple tree.
pub fn sapling(level: usize) -> Shape {
    let mut s = Shape::at_level(level);
    s.grain = false;
    s.color = Color::srgb(0.4, 0.28, 0.17);
    s.tube(&curve(6, |t| (Vec3::new(0.03 * (t * PI).sin(), 0.62 * t, 0.0), 0.028 - 0.014 * t)));
    let leaves =
        [(0.0, 0.7, 0.0, 0.17), (0.15, 0.56, 0.05, 0.12), (-0.13, 0.5, 0.08, 0.11), (0.0, 0.54, -0.15, 0.11)];
    for (i, (x, y, z, r)) in leaves.into_iter().enumerate() {
        s.color = Color::srgb(0.32 + 0.05 * i as f32, 0.58 + 0.03 * i as f32, 0.2);
        s.blob(Vec3::new(x, y, z), r, [[8, 11], [5, 7], [4, 5]][level], 0.14);
    }
    s
}

/// Grain: `stage` 0 has just come up, 1 is green, 2 is ripe with heavy ears.
pub fn wheat(stage: usize, level: usize) -> Shape {
    let mut s = Shape::at_level(level);
    s.grain = false;
    let many = [[14, 8, 4], [20, 8, 4], [22, 8, 4]][stage][level];
    let thick = [1.0, 1.9, 3.4][level];
    for i in 0..many {
        // Spread over the whole cell, so that a patch becomes a field.
        let (turn, far) = (i as f32 * 2.4, 0.5 * ((i as f32 + 0.5) / many as f32).sqrt());
        let foot = Vec3::new(turn.cos(), 0.0, turn.sin()) * far;
        let sway = Vec3::new((i as f32 * 1.7).sin(), 0.0, (i as f32 * 2.9).cos());
        let tall = [0.2, 0.62, 0.8][stage] * (0.88 + 0.16 * (i as f32 * 5.3).sin());
        let at = |t: f32| foot + sway * 0.1 * tall * t * t + Vec3::Y * tall * t;
        let k = 0.05 * (i as f32 * 3.1).sin();
        s.color = match stage {
            2 => Color::srgb(0.84 + k, 0.68 + k, 0.33),
            _ => Color::srgb(0.38 + k, 0.64 + k, 0.24),
        };
        let wide = if stage == 2 { 0.011 } else { 0.016 } * thick;
        let end = if stage == 2 { wide * 0.6 } else { 0.0 };
        let path = [(at(0.0), wide), (at(0.6), wide * 0.8), (at(1.0), end)];
        if level == 0 {
            stalk(&mut s, &path, 3);
        } else {
            stalk(&mut s, &[path[0], path[2]], 3);
        }
        if stage == 2 {
            // The ear bends over to one side.
            let tip = at(1.0);
            let ear = |t: f32| tip + sway * (0.13 * t) + Vec3::Y * (0.2 * t - 0.09 * t * t);
            s.color = Color::srgb(0.93 + k, 0.74 + k, 0.33);
            let round = [0.0, 0.037, 0.031, 0.0];
            let path: Vec<_> = match level {
                0 => (0..4).map(|n| (ear(n as f32 / 3.0), round[n])).collect(),
                _ => vec![(ear(0.0), 0.0), (ear(0.4), 0.03 * thick), (ear(1.0), 0.0)],
            };
            stalk(&mut s, &path, 3);
        }
    }
    s
}

/// Carrots in the ground: ripe ones show their orange shoulders under feathery leaves.
pub fn carrots(ripe: bool, level: usize) -> Shape {
    let mut s = Shape::at_level(level);
    s.grain = false;
    for (n, (x, z)) in [(-0.22, -0.18), (0.2, -0.22), (0.24, 0.2), (-0.18, 0.24)].into_iter().enumerate() {
        let foot = Vec3::new(x, 0.0, z);
        if ripe {
            s.color = Color::srgb(0.95, 0.45, 0.1);
            s.blob(foot + Vec3::Y * 0.03, 0.085, [[6, 9], [4, 6], [3, 5]][level], 0.0);
        }
        let size = if ripe { 1.0 } else { 0.5 };
        let (fronds, leaflets) = [(5, 5), (4, 2), (3, 0)][level];
        for i in 0..fronds {
            let turn = Quat::from_rotation_y(i as f32 * TAU / fronds as f32 + n as f32 * 1.3);
            let high = 0.42 + 0.1 * ((i + 3 * n) as f32 * 2.1).sin();
            let at = |t: f32| {
                foot + turn * Vec3::new(0.2 * t * t + 0.02, high * (t * 1.9).sin(), 0.0) * size
                    + Vec3::Y * 0.06 * size
            };
            let k = 0.06 * ((i + n) as f32 * 1.7).sin();
            s.color = Color::srgb(0.27 + k, 0.56 + k, 0.17);
            let wide = [0.012, 0.02, 0.09][level] * size;
            let rows = 4 - level;
            s.surface(rows, 2, |r, c| {
                at(r as f32 / (rows - 1) as f32) + turn * Vec3::Z * (c as f32 - 0.5) * wide
            });
            for l in 0..leaflets {
                let t = 0.35 + 0.65 * l as f32 / leaflets as f32;
                let long = 0.12 * (1.15 - t) * size + 0.02;
                for side in [-1.0, 1.0] {
                    s.surface(2, 2, |r, c| {
                        let u = r as f32;
                        let half = [0.034, 0.0][r] * if level > 0 { 2.0 } else { 1.0 } * size;
                        at(t + 0.1 * u) + turn * Vec3::new((c as f32 - 0.5) * half, 0.02 * u, side * long * u)
                    });
                }
            }
        }
    }
    s
}

/// Where the flame of an upright torch burns.
pub const TORCH_TIP: Vec3 = Vec3::new(0.0, 0.66, 0.0);

/// Torch standing on the origin.
pub fn torch(level: usize) -> Shape {
    let mut s = Shape::at_level(level);
    s.color = WOOD;
    s.tube(&curve(8, |t| (Vec3::Y * t * 0.52, 0.026 + 0.012 * t)));
    s.color = DARK_WOOD;
    s.tube(&curve(8, |t| (Vec3::Y * (0.44 + 0.14 * t), 0.045 + 0.012 * (t * PI * 3.0).sin().abs())));
    s
}

/// Bottle around its middle, its cork, and the rolled letter with a ribbon that fits through the neck.
pub fn bottle() -> Mesh {
    upright(
        Color::WHITE,
        &[
            (-0.24, 0.07),
            (-0.225, 0.095),
            (-0.2, 0.1),
            (0.04, 0.1),
            (0.09, 0.09),
            (0.13, 0.065),
            (0.17, 0.046),
            (0.28, 0.042),
            (0.281, 0.052),
            (0.305, 0.052),
        ],
    )
}

pub fn cork() -> Mesh {
    upright(LIGHT_WOOD, &[(0.26, 0.036), (0.3, 0.039), (0.355, 0.043)])
}

pub fn scroll() -> Mesh {
    let mut s = Shape::new();
    s.grain = false;
    s.color = Color::srgb(0.95, 0.88, 0.7);
    s.tube(&curve(6, |t| (Vec3::Y * (t - 0.5) * 0.26, 0.031)));
    // The edge of the paper, and its end inside the roll.
    s.color = Color::srgb(0.78, 0.66, 0.45);
    s.tube(&curve(2, |t| (Vec3::new(0.0, (t - 0.5) * 0.26, 0.03), 0.004)));
    s.tube(&curve(2, |t| (Vec3::Y * (t - 0.5) * 0.264, 0.017)));
    s.color = Color::srgb(0.7, 0.14, 0.1);
    s.tube(&curve(2, |t| (Vec3::Y * (t - 0.5) * 0.03, 0.036)));
    s.build()
}

/// Round around the upright axis: heights and radii.
fn upright(color: Color, line: &[(f32, f32)]) -> Mesh {
    let mut s = Shape::new();
    (s.grain, s.color) = (false, color);
    s.tube(&line.iter().map(|&(y, r)| (Vec3::Y * y, r)).collect::<Vec<_>>());
    s.build()
}

/// Bed over two cells; the head is in the cell 0..1, the foot towards +z.
pub fn bed(level: usize) -> Shape {
    let mut s = Shape::at_level(level);
    s.color = WOOD;
    for x in [0.06, 0.94] {
        s.rounded_box(Vec3::new(x, 0.26, 1.0), Vec3::new(0.07, 0.16, 1.86), 0.03);
        for (z, top) in [(0.07, 0.85), (1.93, 0.55)] {
            s.tube(&curve(14, |t| (Vec3::new(x, t * top, z), 0.036 + 0.012 * (t * PI * 4.0).sin().abs())));
        }
    }
    // Curved head and foot boards.
    for (z, low, side, middle) in [(0.07, 0.3, 0.74, 1.0), (1.93, 0.2, 0.44, 0.56)] {
        let top = |t: f32| side + (middle - side) * (t * PI).sin();
        s.color = LIGHT_WOOD;
        for back in [-0.02, 0.02] {
            s.surface(2, 17, |i, j| {
                let t = j as f32 / 16.0;
                Vec3::new(0.06 + 0.88 * t, if i == 0 { low } else { top(t) }, z + back)
            });
        }
        s.color = DARK_WOOD;
        s.tube(&curve(16, |t| (Vec3::new(0.06 + 0.88 * t, top(t), z), 0.032)));
    }
    s.grain = false;
    s.color = Color::srgb(0.9, 0.87, 0.78);
    s.rounded_box(Vec3::new(0.5, 0.38, 1.0), Vec3::new(0.82, 0.2, 1.8), 0.07);
    s.color = Color::srgb(0.97, 0.96, 0.92);
    s.rounded_box(Vec3::new(0.5, 0.51, 0.34), Vec3::new(0.6, 0.14, 0.34), 0.068);
    s.color = Color::srgb(0.68, 0.2, 0.17);
    s.rounded_box(Vec3::new(0.5, 0.41, 1.27), Vec3::new(0.87, 0.22, 1.2), 0.09);
    s.color = Color::srgb(0.9, 0.78, 0.5);
    s.rounded_box(Vec3::new(0.5, 0.42, 0.72), Vec3::new(0.885, 0.23, 0.16), 0.07);
    s
}

/// Stems of a group of mushrooms; origin in the middle of the cell floor.
pub fn glowcap_stems(level: usize) -> Shape {
    let mut s = Shape::at_level(level);
    s.grain = false;
    s.color = Color::srgb(0.8, 0.82, 0.74);
    for ([x, z], tall, _) in GLOWCAPS {
        s.tube(&curve(6, |t| {
            (Vec3::new(x * (0.7 + 0.3 * t), tall * t, z * (0.7 + 0.3 * t)), 0.045 - 0.015 * t)
        }));
    }
    s
}

/// Their glowing caps, drawn with a material of their own.
pub fn glowcap_caps() -> Shape {
    let mut s = Shape::new();
    s.grain = false;
    s.color = Color::srgb(0.35, 0.85, 0.8);
    for ([x, z], tall, r) in GLOWCAPS {
        s.grid(8, 15, |i, j| {
            // A dome that is open below.
            let pitch = i as f32 / 7.0 * FRAC_PI_2;
            let yaw = (j % 14) as f32 / 14.0 * TAU;
            let n = Vec3::new(yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos());
            (Vec3::new(x, tall - 0.03, z) + n * Vec3::new(r, r * 0.8, r), n)
        });
    }
    s
}

/// A bunch of lavender, origin on the ground. Whole hills are full of them, so every corner counts.
pub fn lavender(level: usize) -> Shape {
    let mut s = Shape::at_level(level);
    s.grain = false;
    // An open bar with few sides.
    let bar = |s: &mut Shape, path: &[(Vec3, f32)], sides: usize| {
        s.grid(path.len(), sides + 1, |i, j| {
            let a = (j % sides) as f32 / sides as f32 * TAU;
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            // Turned up, so that the bunch shines in the sun from every side.
            (path[i].0 + out * path[i].1, out + Vec3::Y * 1.5)
        });
    };
    let many = [11, 7, 4][level];
    let thick = [1.0, 1.4, 2.3][level];
    for i in 0..many {
        let (turn, lean) = (i as f32 * 2.4, 0.07 + 0.3 * (i as f32 / many as f32).sqrt());
        let tall = 0.62 + 0.2 * (i as f32 * 1.7).sin();
        let out = Vec3::new(turn.cos(), 0.0, turn.sin()) * lean;
        let at = |t: f32| out * (0.35 + 0.65 * t * t) + Vec3::Y * tall * t;
        s.color = Color::srgb(0.45, 0.58, 0.36);
        if level < 2 {
            bar(&mut s, &[(at(0.0), 0.011 * thick), (at(0.55), 0.0)], 3);
        }
        s.color =
            [Color::srgb(0.6, 0.42, 0.88), Color::srgb(0.5, 0.33, 0.8), Color::srgb(0.7, 0.52, 0.94)][i % 3];
        let ear = [(0.48, 0.0), (0.64, 0.036), (0.84, 0.029), (1.0, 0.0)].map(|(t, r)| (at(t), r * thick));
        match level {
            0 => bar(&mut s, &ear, 5),
            1 => bar(&mut s, &[ear[0], ear[1], ear[3]], 3),
            _ => bar(&mut s, &[(at(0.3), 0.03 * thick), ear[3]], 3),
        }
    }
    s
}

/// Fronds that arch outwards from the middle, with leaflets on both sides.
pub fn fern(level: usize) -> Shape {
    let mut s = Shape::at_level(level);
    s.grain = false;
    let (fronds, leaflets) = [(9, 9), (7, 5), (5, 0)][level];
    // From far away a frond is one long leaf.
    let (rows, wide) = [(5, 0.02), (4, 0.02), (3, 0.2)][level];
    for i in 0..fronds {
        let turn = Quat::from_rotation_y(i as f32 * TAU / fronds as f32 + 0.3 * (i as f32 * 2.1).sin());
        let long = 0.72 + 0.16 * (i as f32 * 1.3).sin();
        let at = |t: f32| Vec3::new(0.04 + long * t, 0.72 * (t * 2.3).sin() * (1.0 - 0.25 * t), 0.0);
        s.color = Color::srgb(0.32, 0.5, 0.2);
        s.surface(rows, 2, |r, c| {
            turn * (at(r as f32 / (rows - 1) as f32) + Vec3::Z * (c as f32 - 0.5) * wide)
        });
        for k in 0..leaflets {
            let t = 0.16 + 0.84 * k as f32 / leaflets as f32;
            let half = 0.27 * (1.0 - t).powf(0.7) * (0.55 + 0.45 * (t * 6.0).min(1.0));
            let wide = 0.62 * long / leaflets as f32;
            s.color = Color::srgb(0.26 + 0.12 * t, 0.52 + 0.14 * t, 0.17);
            for side in [-1.0, 1.0] {
                let rows = 3 - level;
                s.surface(rows, 2, |r, c| {
                    let u = r as f32 / (rows - 1) as f32;
                    let across = (c as f32 - 0.5) * wide * (1.0 - u * u * 0.95);
                    let tip = Vec3::new(0.09 * u + across, -0.05 * u * u, side * half * u);
                    turn * (at(t) + tip)
                });
            }
        }
    }
    s
}

/// Stones around the foot of crystals.
pub fn pebbles(level: usize) -> Shape {
    let mut s = Shape::at_level(level);
    s.grain = false;
    s.color = Color::srgb(0.78, 0.76, 0.82);
    let many = [6, 4, 2][level];
    for i in 0..many {
        let a = i as f32 * TAU / many as f32 + 0.4;
        let r = 0.05 + 0.025 * (i as f32 * 2.3).sin();
        let n = [7, 4, 3][level];
        s.blob(Vec3::new(a.cos() * 0.27, r * 0.4, a.sin() * 0.27), r, [n, n + 2], 0.3);
    }
    s
}

/// A group of six-sided crystals with facets that catch the light.
pub fn crystals(kind: usize) -> Shape {
    let mut s = Shape::new();
    s.grain = false;
    let [dark, light] = [
        [Color::srgb(0.86, 0.3, 0.56), Color::srgb(1.0, 0.78, 0.9)],
        [Color::srgb(0.24, 0.46, 0.92), Color::srgb(0.76, 0.9, 1.0)],
        [Color::srgb(0.2, 0.75, 0.58), Color::srgb(0.8, 1.0, 0.93)],
    ][kind];
    for (i, (tall, thick, lean)) in
        [(1.15, 0.15, 0.06), (0.8, 0.12, 0.42), (0.62, 0.1, 0.6), (0.9, 0.11, 0.33), (0.5, 0.09, 0.75)]
            .into_iter()
            .enumerate()
    {
        let turn = Quat::from_rotation_y(i as f32 * 2.2 + kind as f32) * Quat::from_rotation_z(-lean);
        let ring = |r: f32, y: f32, k: usize| {
            let a = (k % 6) as f32 * TAU / 6.0;
            turn * Vec3::new(r * a.cos(), y, r * a.sin())
        };
        let rows = [(thick * 0.85, -0.08), (thick, tall * 0.76), (0.0, tall)];
        for k in 0..6 {
            for (n, pair) in rows.windows(2).enumerate() {
                let mix = ((k * 5 + i + n * 2) % 6) as f32 / 5.0;
                s.color = dark.mix(&light, mix);
                let a = (k as f32 + 0.5) * TAU / 6.0;
                let normal = turn * Vec3::new(a.cos(), n as f32 * 0.6, a.sin());
                s.grid(2, 2, |r, c| (ring(pair[r].0, pair[r].1, k + c), normal));
            }
        }
    }
    s
}

/// One of Ilk's: six sides, pointed at both ends, 1.7 m tall around its middle. The material gives the colour.
pub fn song_crystal() -> Mesh {
    let mut s = Shape::new();
    s.grain = false;
    let rows = [(0.0, -0.85), (0.34, -0.3), (0.4, 0.25), (0.0, 0.85)];
    for k in 0..6 {
        let at = |(r, y): (f32, f32), k: usize| {
            let a = k as f32 * TAU / 6.0;
            Vec3::new(r * a.cos(), y, r * a.sin())
        };
        for (n, pair) in rows.windows(2).enumerate() {
            let shade = 0.55 + 0.45 * ((k * 5 + n * 2) % 6) as f32 / 5.0;
            s.color = Color::srgb(shade, shade, shade);
            let a = (k as f32 + 0.5) * TAU / 6.0;
            let slope = (pair[0].0 - pair[1].0) / (pair[1].1 - pair[0].1);
            let normal = Vec3::new(a.cos(), slope, a.sin()).normalize();
            s.grid(2, 2, |r, c| (at(pair[r], k + c), normal));
        }
    }
    s.outward().build()
}

/// A note in the air, 0.4 m tall.
pub fn note() -> Mesh {
    let mut s = Shape::new();
    s.grain = false;
    s.color = Color::WHITE;
    s.blob(Vec3::new(-0.05, -0.15, 0.0), 0.075, [7, 12], 0.0);
    s.tube(&[(Vec3::new(0.012, -0.13, 0.0), 0.014), (Vec3::new(0.012, 0.2, 0.0), 0.014)]);
    s.tube(&curve(7, |t| (Vec3::new(0.012 + 0.13 * t, 0.2 - 0.15 * t * t, 0.0), 0.024 * (1.0 - 0.7 * t))));
    s.outward().build()
}

pub fn emberflower_stem(level: usize) -> Shape {
    let mut s = Shape::at_level(level);
    s.grain = false;
    s.color = Color::srgb(0.24, 0.42, 0.2);
    s.tube(&curve(7, |t| (Vec3::new(0.05 * (t * PI).sin(), 0.42 * t, 0.0), 0.024 - 0.006 * t)));
    // Three long leaves bend outwards from the foot.
    for i in 0..3 {
        let turn = Quat::from_rotation_y(i as f32 * TAU / 3.0 + 0.4);
        s.surface(7, 3, |r, c| {
            let (t, u) = (r as f32 / 6.0, c as f32 - 1.0);
            let half = 0.055 * (t * PI).sin().max(0.0).powf(0.7);
            turn * Vec3::new(0.02 + 0.27 * t, 0.3 * (t * 2.2).sin() + 0.02 * u.abs(), u * half)
        });
    }
    s
}

/// Petals like small flames, open above.
pub fn emberflower_petals() -> Shape {
    let mut s = Shape::new();
    s.grain = false;
    s.color = Color::srgb(1.0, 0.5, 0.15);
    for i in 0..9 {
        let inner = i >= 6;
        let turn = Quat::from_rotation_y(i as f32 * TAU / if inner { 3.0 } else { 6.0 });
        let (out, tall) = if inner { (0.06, 0.26) } else { (0.15, 0.22) };
        s.surface(8, 5, |r, c| {
            let (t, u) = (r as f32 / 7.0, c as f32 / 2.0 - 1.0);
            let half = 0.085 * (t * 0.94 * PI + 0.1).sin().max(0.0).powf(0.8);
            // The belly of a tulip, its tips turned outwards.
            let far = 0.02 + out * (t * 1.9).sin() + 0.06 * t * t * t - 0.03 * u * u;
            turn * Vec3::new(far, 0.41 + tall * t, u * half)
        });
    }
    s
}

/// A seal (0 frost, 1 sun, 2 flood): a round plate that stands upright in the middle of its cell, seen from both sides.
pub fn seal(kind: usize, level: usize) -> Shape {
    let mut s = Shape::at_level(level);
    s.grain = false;
    let [r, g, b] = [[0.46, 0.58, 0.72], [0.85, 0.58, 0.2], [0.24, 0.5, 0.4]][kind];
    s.color = Color::srgb(r, g, b);
    // Its outline, from the middle of the front over the rim to the middle of the back.
    const LINE: [[f32; 2]; 14] = [
        [0.0, 0.05],
        [0.31, 0.05],
        [0.335, 0.055],
        [0.35, 0.08],
        [0.385, 0.092],
        [0.42, 0.08],
        [0.435, 0.03],
        [0.435, -0.03],
        [0.42, -0.08],
        [0.385, -0.092],
        [0.35, -0.08],
        [0.335, -0.055],
        [0.31, -0.05],
        [0.0, -0.05],
    ];
    let columns = [40, 20, 10][level];
    s.surface(LINE.len(), columns + 1, |i, j| {
        let a = (j % columns) as f32 / columns as f32 * TAU;
        let [r, z] = LINE[i];
        // Worn by the years.
        let r = r * (1.0 + 0.012 * (a * 3.0 + kind as f32).sin() + 0.008 * (a * 7.0).cos());
        Vec3::new(0.5 + r * a.cos(), 0.5 + r * a.sin(), 0.5 + z)
    });
    s
}

/// The glowing sign on both sides of a seal.
pub fn seal_sign(kind: usize) -> Shape {
    let mut s = Shape::at_level(1);
    s.grain = false;
    let [r, g, b] = [[0.5, 0.8, 1.0], [1.0, 0.75, 0.3], [0.4, 1.0, 0.75]][kind];
    s.color = Color::srgb(r, g, b);
    let at = |x: f32, y: f32| Vec3::new(x, y, 0.052);
    let polar = |r: f32, a: f32| at(r * a.cos(), r * a.sin());
    for back in [0.0, PI] {
        s.place = Transform::from_xyz(0.5, 0.5, 0.5).with_rotation(Quat::from_rotation_y(back));
        match kind {
            0 => {
                for i in 0..6 {
                    let a = i as f32 * TAU / 6.0 + TAU / 12.0;
                    s.tube(&[(polar(0.0, a), 0.014), (polar(0.28, a), 0.012)]);
                    for (from, long) in [(0.12, 0.09), (0.19, 0.075)] {
                        for side in [-0.8, 0.8] {
                            let foot = polar(from, a);
                            s.tube(&[(foot, 0.012), (foot + polar(long, a + side) - at(0.0, 0.0), 0.009)]);
                        }
                    }
                }
            }
            1 => {
                s.tube(&curve(33, |t| (polar(0.14, t * TAU), 0.012)));
                for i in 0..12 {
                    let a = i as f32 * TAU / 12.0;
                    let far = if i % 2 == 0 { 0.29 } else { 0.24 };
                    s.tube(&[(polar(0.17, a), 0.024), (polar(far, a), 0.003)]);
                }
                // The eye.
                for side in [-1.0, 1.0] {
                    s.tube(&curve(17, |t| (at(0.22 * (t - 0.5), side * 0.055 * (t * PI).sin()), 0.009)));
                }
                s.blob(at(0.0, 0.0), 0.028, [6, 9], 0.0);
            }
            _ => {
                for i in 0..3 {
                    let y = -0.2 + 0.09 * i as f32;
                    let wide = 0.2 + 0.03 * i as f32;
                    s.tube(&curve(33, |t| {
                        let x = (t * 2.0 - 1.0) * wide;
                        (at(x, y + 0.022 * (x * 26.0 + i as f32).sin()), 0.012)
                    }));
                }
                // A crescent.
                s.tube(&curve(25, |t| {
                    let a = PI * (0.3 + 1.3 * t);
                    (at(0.075 * a.cos(), 0.16 + 0.075 * a.sin()), 0.004 + 0.02 * (t * PI).sin())
                }));
            }
        }
    }
    s
}

/// White strokes, flat on both sides of a stone around the origin.
fn chalk(draw: impl Fn(&mut Shape)) -> Mesh {
    let mut s = Shape::at_level(1);
    s.grain = false;
    s.color = Color::srgb(0.96, 0.95, 0.9);
    for z in [-0.5, 0.5] {
        s.place = Transform::from_xyz(0.0, 0.0, z).with_scale(Vec3::new(1.0, 1.0, 0.15));
        draw(&mut s);
    }
    // As flat as paint, also in the light.
    for (n, p) in s.normals.iter_mut().zip(&s.positions) {
        *n = [0.0, 0.0, p[2].signum()];
    }
    s.outward().build()
}

/// Points along x.
pub fn chalk_arrow() -> Mesh {
    chalk(|s| {
        let at = |x: f32, y: f32| Vec3::new(x, y, 0.0);
        s.tube(&curve(9, |t| (at(-0.36 + 0.68 * t, 0.02 * (t * 9.0).sin()), 0.05 + 0.01 * (t * 14.0).sin())));
        for side in [-1.0, 1.0] {
            s.tube(&[(at(0.36, 0.0), 0.05), (at(0.06, 0.26 * side), 0.04)]);
        }
    })
}

/// Four small hands, each a little different.
pub fn chalk_hands() -> Mesh {
    chalk(|s| {
        for i in 0..4 {
            let (x, y) = ([-0.27, 0.0, 0.26, 0.08][i], [0.12, -0.24, 0.1, 0.24][i]);
            let (size, lean) = ([1.25, 1.1, 1.0, 0.85][i], [0.15, -0.1, 0.25, -0.2][i]);
            let at = |r: f32, a: f32| {
                Vec3::new(x + size * r * (a + lean).sin(), y - 0.04 + size * r * (a + lean).cos(), 0.0)
            };
            s.blob(at(0.0, 0.0), 0.062 * size, [6, 11], 0.0);
            for (k, long) in [0.125, 0.15, 0.155, 0.135].into_iter().enumerate() {
                let a = -0.6 + 0.36 * k as f32;
                s.tube(&[(at(0.03, a), 0.022 * size), (at(long, a), 0.022 * size)]);
                s.blob(at(long, a), 0.022 * size, [5, 9], 0.0);
            }
            s.tube(&[(at(0.02, 1.5), 0.022 * size), (at(0.115, 1.3), 0.022 * size)]);
            s.blob(at(0.115, 1.3), 0.022 * size, [5, 9], 0.0);
        }
    })
}

/// Rusty rails on sleepers, along x from the origin.
pub fn rails(long: f32) -> Mesh {
    let mut s = Shape::at_level(1);
    s.color = DARK_WOOD;
    for i in 0..(long / 0.8) as i32 {
        s.rounded_box(Vec3::new(0.4 + 0.8 * i as f32, 0.03, 0.0), Vec3::new(0.18, 0.08, 1.3), 0.02);
    }
    s.grain = false;
    s.color = Color::srgb(0.42, 0.27, 0.2);
    for z in [-0.42, 0.42] {
        s.rounded_box(Vec3::new(long / 2.0, 0.11, z), Vec3::new(long, 0.09, 0.07), 0.015);
    }
    s.build()
}

/// Wheel over a shaft around the origin, on an axle along z, with its rope and a bucket.
pub fn winding_wheel(rope: f32) -> Mesh {
    let mut s = Shape::at_level(1);
    s.grain = false;
    s.color = Color::srgb(0.4, 0.29, 0.24);
    let at = |r: f32, a: f32| Vec3::new(r * a.sin(), r * a.cos(), 0.0);
    s.tube(&curve(33, |t| (at(1.5, t * TAU), 0.09)));
    for i in 0..8 {
        s.tube(&[(at(0.0, i as f32 * TAU / 8.0), 0.05), (at(1.5, i as f32 * TAU / 8.0), 0.05)]);
    }
    s.tube(&[(Vec3::Z * -3.0, 0.1), (Vec3::Z * 3.0, 0.1)]);
    s.color = Color::srgb(0.72, 0.6, 0.42);
    let down = Vec3::new(1.55, 0.0, 0.0);
    s.tube(&[(down, 0.035), (down - Vec3::Y * rope, 0.035)]);
    s.color = WOOD;
    s.tube(&[(down - Vec3::Y * (rope + 0.6), 0.28), (down - Vec3::Y * rope, 0.36)]);
    s.build()
}

/// The open box of a mine wagon around a block of stone, along z.
pub fn wagon() -> Mesh {
    let mut s = Shape::at_level(0);
    s.color = WOOD;
    for side in [-1.0, 1.0] {
        for y in 0..3 {
            let y = 0.4 + 0.27 * y as f32;
            s.rounded_box(Vec3::new(0.57 * side, y, 0.0), Vec3::new(0.08, 0.25, 1.4), 0.02);
            s.rounded_box(Vec3::new(0.0, y, 0.66 * side), Vec3::new(1.08, 0.25, 0.08), 0.02);
        }
    }
    s.grain = false;
    s.color = Color::srgb(0.36, 0.3, 0.29);
    for side in [-1.0, 1.0] {
        for z in [-0.55, 0.55] {
            s.rounded_box(Vec3::new(0.6 * side, 0.67, z), Vec3::new(0.09, 0.85, 0.1), 0.02);
            // Wheels.
            let hub = Vec3::new(0.46 * side, 0.27, z * 0.7);
            s.tube(&[(hub - Vec3::X * 0.04, 0.17), (hub + Vec3::X * 0.04, 0.17)]);
        }
    }
    s.build()
}

/// Three small flowers of one colour.
pub fn skyflower(kind: usize, level: usize) -> Shape {
    const COLORS: [[f32; 3]; 4] = [[1.0, 0.95, 0.92], [1.0, 0.8, 0.3], [0.97, 0.55, 0.74], [0.6, 0.7, 1.0]];
    let [r, g, b] = COLORS[kind];
    let mut s = Shape::at_level(level);
    s.grain = false;
    for (i, [x, z, high]) in
        [[0.05, -0.2, 0.34], [-0.24, 0.12, 0.26], [0.22, 0.2, 0.22]].into_iter().enumerate()
    {
        let (foot, top) = (Vec3::new(x, 0.0, z), Vec3::new(x * 1.15, high, z * 1.15));
        s.color = Color::srgb(0.3, 0.55, 0.22);
        s.grid(2, 2, |row, side| {
            (if row == 0 { foot } else { top } + Vec3::X * (side as f32 - 0.5) * 0.025, Vec3::Y)
        });
        let petals = [6, 4, 2][level];
        s.color = Color::srgb(r, g, b);
        for k in 0..petals {
            // From the middle outwards, hanging a little.
            let turn = Quat::from_rotation_y(k as f32 * TAU / petals as f32 + i as f32);
            let wide = 0.2 / petals as f32;
            s.grid([4, 2, 2][level], 2, |row, side| {
                let t = row as f32 / ([3, 1, 1][level]) as f32;
                let half = wide * (0.35 + 0.65 * (t * 2.4).sin().max(0.0));
                (top + turn * Vec3::new((side as f32 - 0.5) * 2.0 * half, -0.035 * t * t, 0.11 * t), Vec3::Y)
            });
        }
        if level < 2 {
            s.color = Color::srgb(1.0, 0.72, 0.15);
            s.blob(top + Vec3::Y * 0.012, 0.028, [4, 6], 0.0);
        }
    }
    s
}

/// Around a fire at the origin: a small tent, a kettle, a log to sit on and two cups.
pub fn camp() -> Mesh {
    let mut s = Shape::new();
    // The tent opens to the fire, which is at its +z side.
    let (back, front, half, top) = (-3.2, -1.2, 1.15, 1.75);
    s.color = DARK_WOOD;
    for z in [front, back] {
        for side in [-1.0, 1.0] {
            // The poles cross above the cloth.
            s.tube(&[
                (Vec3::new(side * (half + 0.05), 0.0, z), 0.035),
                (Vec3::new(-side * 0.1, top + 0.18, z), 0.028),
            ]);
        }
    }
    s.tube(&[(Vec3::new(0.0, top, back - 0.15), 0.03), (Vec3::new(0.0, top, front + 0.15), 0.03)]);
    s.grain = false;
    s.color = Color::srgb(0.78, 0.68, 0.47);
    // The cloth hangs through a little; two sheets, as each is seen from one side only.
    let cloth = |t: f32, u: f32, side: f32| {
        let sag = 0.09 * (t * PI).sin() * (0.4 + 0.6 * (u * PI).sin());
        let z = back + (front - back) * u;
        Vec3::new(side * (half * t - sag * 0.8), top * (1.0 - t) - sag * 0.5 + 0.03, z)
    };
    for side in [-1.0, 1.0] {
        for inside in [0.0, 0.02] {
            s.surface(9, 13, |i, j| cloth(i as f32 / 8.0, j as f32 / 12.0, side) - Vec3::Y * inside);
        }
    }
    // A patch: he sews as he builds.
    s.color = Color::srgb(0.45, 0.55, 0.62);
    s.surface(4, 4, |i, j| {
        cloth(0.42 + 0.07 * i as f32, 0.5 + 0.06 * j as f32, 1.0) + Vec3::new(0.02, 0.02, 0.0)
    });
    s.color = Color::srgb(0.66, 0.56, 0.38);
    for inside in [0.0, 0.02] {
        // Closed behind.
        s.surface(9, 9, |i, j| {
            let (t, u) = (i as f32 / 8.0, j as f32 / 4.0 - 1.0);
            Vec3::new(u * half * t, top * (1.0 - t) + 0.02, back + inside)
        });
    }
    // A blanket inside.
    s.color = Color::srgb(0.62, 0.25, 0.2);
    s.rounded_box(Vec3::new(0.3, 0.07, -2.3), Vec3::new(0.8, 0.12, 1.6), 0.05);
    s.color = Color::srgb(0.86, 0.82, 0.72);
    s.rounded_box(Vec3::new(0.3, 0.17, -2.9), Vec3::new(0.55, 0.13, 0.32), 0.06);
    s.grain = true;
    // Something to sit on.
    s.color = WOOD;
    s.tube(&curve(8, |t| (Vec3::new(1.45, 0.17, -0.7 + 1.5 * t), 0.18 + 0.012 * (t * 9.0).sin())));
    s.color = LIGHT_WOOD;
    for z in [-0.72, 0.81] {
        s.tube(&[(Vec3::new(1.45, 0.17, z), 0.17), (Vec3::new(1.45, 0.17, z + 0.01 * z.signum()), 0.17)]);
    }
    // Three poles over the fire hold the kettle.
    s.color = DARK_WOOD;
    for i in 0..3 {
        let a = i as f32 * TAU / 3.0 + 0.5;
        let foot = Vec3::new(a.cos() * 0.8, 0.0, a.sin() * 0.8);
        s.tube(&[(foot, 0.028), (Vec3::new(-foot.x * 0.12, 1.65, -foot.z * 0.12), 0.022)]);
    }
    s.grain = false;
    s.color = Color::srgb(0.2, 0.2, 0.22);
    s.tube(&[(Vec3::Y * 1.45, 0.008), (Vec3::Y * 1.12, 0.008)]);
    s.tube(&curve(12, |t| {
        let a = t * PI;
        (Vec3::new(0.19 * a.cos(), 0.96 + 0.17 * a.sin(), 0.0), 0.012)
    }));
    let pot = [(0.7, 0.1), (0.73, 0.17), (0.82, 0.21), (0.92, 0.2), (0.97, 0.17), (1.0, 0.14), (1.03, 0.03)];
    s.tube(&pot.map(|(y, r)| (Vec3::Y * y, r)));
    s.tube(&[(Vec3::new(0.0, 0.84, 0.18), 0.035), (Vec3::new(0.0, 0.95, 0.34), 0.02)]);
    // Two cups side by side, one of them never used.
    for (z, color) in [(-0.25, Color::srgb(0.85, 0.38, 0.26)), (0.12, Color::srgb(0.3, 0.5, 0.75))] {
        s.color = color;
        let at = Vec3::new(1.45, 0.34, z);
        let cup = [(0.0, 0.045), (0.02, 0.06), (0.14, 0.068), (0.145, 0.06), (0.05, 0.05)];
        s.tube(&cup.map(|(y, r)| (at + Vec3::Y * y, r)));
        s.tube(&curve(8, |t| {
            let a = (t - 0.5) * PI;
            (at + Vec3::new(-0.06 - 0.045 * a.cos(), 0.075 + 0.045 * a.sin(), 0.0), 0.011)
        }));
    }
    s.build()
}

/// Place, height and cap radius of the mushrooms in a group.
const GLOWCAPS: [([f32; 2], f32, f32); 4] = [
    ([0.0, 0.0], 0.5, 0.2),
    ([0.24, 0.1], 0.32, 0.14),
    ([-0.2, 0.18], 0.26, 0.12),
    ([-0.05, -0.25], 0.2, 0.1),
];

/// Half a bench in the cell 0..1: half a trunk on a thick foot, open towards +x where the other half stands.
pub fn bench(level: usize) -> Shape {
    let mut s = Shape::at_level(level);
    s.color = LIGHT_WOOD;
    for (z, long) in [(0.35, 0.06), (0.65, 0.09)] {
        // Up to the edge of the cell, so two halves meet.
        s.rounded_box(Vec3::new(0.5 + long / 2.0, 0.44, z), Vec3::new(1.0 - long, 0.09, 0.285), 0.025);
    }
    s.color = DARK_WOOD;
    s.rounded_box(Vec3::new(0.3, 0.36, 0.5), Vec3::new(0.12, 0.08, 0.56), 0.02);
    s.color = WOOD;
    for z in [0.32, 0.68] {
        let out = (z - 0.5) * 0.35;
        s.tube(&curve(8, |t| (Vec3::new(0.3, 0.36 * t, z + out * (1.0 - t)), 0.055 - 0.012 * t)));
    }
    s
}

/// A broad plank with a stick to paddle, along z; the water is at its origin.
pub fn raft() -> Mesh {
    let mut s = Shape::new();
    s.color = WOOD;
    s.rounded_box(Vec3::new(0.0, 0.03, 0.0), Vec3::new(0.62, 0.11, 2.1), 0.035);
    s.color = DARK_WOOD;
    // Once a part of a ship.
    for z in [-0.72, 0.78] {
        s.rounded_box(Vec3::new(0.0, 0.1, z), Vec3::new(0.7, 0.05, 0.12), 0.02);
    }
    s.color = LIGHT_WOOD;
    s.tube(&curve(10, |t| (Vec3::new(0.4 + 0.02 * (t * 7.0).sin(), 0.13, 0.9 - 1.7 * t), 0.022)));
    (s.color, s.grain) = (IRON, false);
    for (x, z) in [(-0.2, -0.72), (0.2, -0.72), (-0.2, 0.78), (0.2, 0.78)] {
        s.tube(&[(Vec3::new(x, 0.12, z), 0.02), (Vec3::new(x, 0.135, z), 0.012)]);
    }
    s.build()
}

/// Much too much luggage: a bag with a rolled plan and a bed roll, a kettle, a cog wheel and a ladder. Stands on its
/// origin; the back of the one who carries it is at -z.
pub fn pack() -> Mesh {
    let mut s = Shape::new();
    s.grain = false;
    s.color = Color::srgb(0.5, 0.34, 0.2);
    s.rounded_box(Vec3::new(0.0, 0.33, 0.06), Vec3::new(0.5, 0.66, 0.32), 0.1);
    s.color = Color::srgb(0.36, 0.46, 0.34);
    s.rounded_box(Vec3::new(0.0, 0.62, 0.07), Vec3::new(0.54, 0.16, 0.38), 0.07);
    s.color = Color::srgb(0.3, 0.2, 0.12);
    for x in [-0.14, 0.14] {
        s.rounded_box(Vec3::new(x, 0.4, 0.225), Vec3::new(0.05, 0.5, 0.02), 0.008);
    }
    s.color = Color::srgb(0.44, 0.3, 0.18);
    s.rounded_box(Vec3::new(0.0, 0.2, 0.25), Vec3::new(0.3, 0.22, 0.12), 0.04);
    // The bed roll across the top, its ends in spirals.
    s.color = Color::srgb(0.7, 0.3, 0.22);
    s.tube(&curve(12, |t| (Vec3::new((t - 0.5) * 0.76, 0.8, 0.06), 0.115 + 0.006 * (t * 40.0).sin())));
    s.color = Color::srgb(0.9, 0.8, 0.6);
    for x in [-0.385, 0.385f32] {
        s.tube(&[(Vec3::new(x, 0.8, 0.06), 0.085), (Vec3::new(x + 0.012 * x.signum(), 0.8, 0.06), 0.05)]);
    }
    // A plan that sticks out far too high.
    s.color = Color::srgb(0.9, 0.86, 0.72);
    s.tube(&[(Vec3::new(-0.16, 0.6, 0.0), 0.045), (Vec3::new(-0.27, 1.42, -0.03), 0.045)]);
    s.color = Color::srgb(0.25, 0.42, 0.7);
    s.tube(&[(Vec3::new(-0.222, 1.06, -0.015), 0.05), (Vec3::new(-0.23, 1.12, -0.018), 0.05)]);
    // The cog wheel at the side.
    s.color = Color::srgb(0.78, 0.58, 0.24);
    let hub = Vec3::new(0.3, 0.42, 0.06);
    s.tube(&curve(28, |t| (hub + Quat::from_rotation_x(t * TAU) * Vec3::Y * 0.15, 0.03)));
    for i in 0..10 {
        let out = Quat::from_rotation_x(i as f32 * TAU / 10.0) * Vec3::Y;
        s.tube(&[(hub + out * 0.16, 0.026), (hub + out * 0.225, 0.02)]);
    }
    for i in 0..4 {
        let out = Quat::from_rotation_x(i as f32 * TAU / 4.0 + 0.4) * Vec3::Y;
        s.tube(&[(hub, 0.02), (hub + out * 0.15, 0.016)]);
    }
    // The kettle dangles on the other side.
    s.color = Color::srgb(0.22, 0.22, 0.25);
    let pot = [(0.1, 0.05), (0.12, 0.1), (0.2, 0.13), (0.29, 0.11), (0.31, 0.12), (0.32, 0.1), (0.35, 0.03)];
    s.tube(&pot.map(|(y, r)| (Vec3::new(-0.37, y, 0.08), r)));
    s.tube(&curve(12, |t| {
        let a = t * PI;
        (Vec3::new(-0.37, 0.3 + 0.13 * a.sin(), 0.08 + 0.11 * a.cos()), 0.01)
    }));
    s.grain = true;
    // A ladder, higher than its owner.
    s.color = LIGHT_WOOD;
    for x in [0.02, 0.26] {
        s.tube(&[(Vec3::new(x, 0.3, 0.27), 0.02), (Vec3::new(x + 0.06, 1.62, 0.2), 0.018)]);
    }
    for i in 0..6 {
        let t = 0.08 + 0.17 * i as f32;
        let at = Vec3::new(0.02 + 0.06 * t, 0.3 + 1.32 * t, 0.27 - 0.07 * t);
        s.tube(&[(at, 0.014), (at + Vec3::X * 0.24, 0.014)]);
    }
    s.build()
}

/// Workbench standing in the cell 0..1.
pub fn workbench(level: usize) -> Shape {
    let mut s = Shape::at_level(level);
    s.color = LIGHT_WOOD;
    for i in 0..3 {
        let z = 0.18 + 0.32 * i as f32;
        s.rounded_box(Vec3::new(0.5, 0.9, z), Vec3::new(1.0, 0.11, 0.312), 0.03);
    }
    s.color = WOOD;
    // Turned legs.
    for (x, z) in [(0.14, 0.14), (0.86, 0.14), (0.14, 0.86), (0.86, 0.86)] {
        let lean = Vec3::new((x - 0.5) * 0.1, 0.0, (z - 0.5) * 0.1);
        s.tube(&curve(26, |t| {
            let belly = 0.02 * (t * PI * 3.0).sin().abs() + 0.012 * (t * PI).sin();
            let foot = if t < 0.08 { 0.018 } else { 0.0 };
            (Vec3::new(x, t * 0.86, z) + lean * (1.0 - t), 0.038 + belly + foot)
        }));
    }
    s.color = DARK_WOOD;
    // Arched braces under the top, and a shelf.
    for z in [0.14, 0.86] {
        s.tube(&curve(16, |t| (Vec3::new(0.14 + 0.72 * t, 0.62 + 0.2 * (t * PI).sin(), z), 0.028)));
    }
    s.color = WOOD;
    s.rounded_box(Vec3::new(0.5, 0.24, 0.5), Vec3::new(0.78, 0.05, 0.72), 0.022);
    // A vise at the front and a mallet on top.
    s.color = DARK_WOOD;
    s.rounded_box(Vec3::new(0.3, 0.86, 1.0), Vec3::new(0.34, 0.16, 0.06), 0.028);
    s.color = IRON;
    s.grain = false;
    s.tube(&[(Vec3::new(0.3, 0.84, 0.9), 0.02), (Vec3::new(0.3, 0.84, 1.08), 0.02)]);
    s.tube(&[(Vec3::new(0.2, 0.84, 1.08), 0.011), (Vec3::new(0.4, 0.84, 1.08), 0.011)]);
    s.grain = true;
    s.color = LIGHT_WOOD;
    s.tube(&[(Vec3::new(0.48, 0.98, 0.3), 0.017), (Vec3::new(0.8, 0.98, 0.52), 0.02)]);
    s.color = DARK_WOOD;
    s.tube(&curve(6, |t| {
        let along = Vec3::new(-0.56, 0.0, 0.83) * (t - 0.5) * 0.2;
        (Vec3::new(0.48, 1.0, 0.3) + along, 0.046 + 0.008 * (t * PI).sin())
    }));
    s
}

/// The builder's hammer, held like the tools.
pub fn hammer() -> Mesh {
    let mut s = Shape::new();
    s.tube(&[(Vec3::Y * -0.12, 0.02), (Vec3::Y * 0.42, 0.017)]);
    (s.color, s.grain) = (STONE, false);
    s.rounded_box(Vec3::new(0.0, 0.4, 0.0), Vec3::new(0.05, 0.055, 0.15), 0.01);
    s.rounded_box(Vec3::new(0.0, 0.4, -0.08), Vec3::new(0.07, 0.07, 0.04), 0.012);
    s.build()
}

/// The hunting knife: a short grip of wood and a broad blade.
pub fn knife() -> Mesh {
    let mut s = Shape::new();
    s.color = DARK_WOOD;
    s.tube(&[(Vec3::Y * -0.1, 0.022), (Vec3::Y * -0.02, 0.018), (Vec3::Y * 0.08, 0.021)]);
    (s.color, s.grain) = (STONE, false);
    s.rounded_box(Vec3::Y * 0.09, Vec3::new(0.035, 0.018, 0.085), 0.006);
    for side in [-1.0, 1.0] {
        s.surface(14, 7, |i, j| {
            let (t, u) = (i as f32 / 13.0, j as f32 / 3.0 - 1.0);
            // The back is straight, the edge runs up to the point.
            let half = 0.033 * (1.0 - t.powf(3.0)).max(0.02);
            Vec3::new(side * 0.008 * (1.0 - u * u), 0.1 + 0.3 * t, u * half + 0.033 - half)
        });
    }
    s.build()
}

/// The rake: a long handle, a bar across and iron teeth.
pub fn rake() -> Mesh {
    let mut s = Shape::new();
    s.tube(&[(Vec3::Y * -0.16, 0.018), (Vec3::Y * 0.52, 0.015)]);
    s.rounded_box(Vec3::new(0.0, 0.52, 0.0), Vec3::new(0.3, 0.035, 0.035), 0.01);
    (s.color, s.grain) = (STONE, false);
    for i in 0..6 {
        let x = -0.125 + 0.05 * i as f32;
        s.tube(&[
            (Vec3::new(x, 0.52, 0.0), 0.007),
            (Vec3::new(x, 0.515, -0.05), 0.007),
            (Vec3::new(x, 0.49, -0.1), 0.003),
        ]);
    }
    s.build()
}

/// A round shield, seen from behind by whoever carries it: boards, a rim, two bands and a boss.
pub fn shield(stuff: Stuff) -> Mesh {
    const WIDE: f32 = 0.25;
    let mut s = Shape::new();
    let bulge = |r: f32| -0.07 * (1.0 - (r / WIDE).powi(2));
    for (side, color) in [(1.0, WOOD), (-1.0, LIGHT_WOOD)] {
        (s.color, s.grain) = (color, true);
        s.surface(9, 41, |i, j| {
            let (r, a) = (WIDE * i as f32 / 8.0, -side * j as f32 / 40.0 * TAU);
            Vec3::new(r * a.sin(), r * a.cos(), bulge(r) + side * 0.008)
        });
    }
    // The grip behind it, held like the handle of a tool.
    s.color = DARK_WOOD;
    s.tube(&curve(12, |t| {
        let y = t * 2.0 - 1.0;
        (Vec3::new(0.0, 0.13 * y, -0.045 * y.abs().powi(4)), 0.02)
    }));
    let metal = stuff.shine().map_or(Color::srgb(0.3, 0.2, 0.13), Color::srgb_from_array);
    (s.color, s.grain) = (metal, false);
    let ring = |r: f32, thick: f32| {
        curve(33, move |t| {
            let (sin, cos) = (t * TAU).sin_cos();
            (Vec3::new(r * sin, r * cos, bulge(r)), thick)
        })
    };
    s.tube(&ring(WIDE, 0.016));
    for x in [-0.09, 0.09f32] {
        let half = (WIDE * WIDE - x * x).sqrt();
        s.tube(&curve(9, |t| {
            let y = (t * 2.0 - 1.0) * half;
            (Vec3::new(x, y, bulge(x.hypot(y))), 0.012)
        }));
    }
    s.surface(7, 21, |i, j| {
        let (t, a) = (i as f32 / 6.0, j as f32 / 20.0 * TAU);
        Vec3::new(0.06 * t * a.sin(), 0.06 * t * a.cos(), -0.072 - 0.035 * (1.0 - t * t).sqrt())
    });
    s.build()
}

/// Made from a fallen star, held like the tools: a heavy head with a star on both cheeks.
pub fn star_hammer() -> Mesh {
    let mut s = Shape::new();
    (s.color, s.grain) = (Color::srgb(0.2, 0.17, 0.3), false);
    s.tube(&[(Vec3::Y * -0.16, 0.022), (Vec3::Y * 0.46, 0.019)]);
    // Gold where the hand holds it, and at the end.
    s.color = Color::srgb(0.95, 0.72, 0.3);
    for y in [-0.17, -0.08, -0.04, 0.0, 0.04, 0.33] {
        s.tube(&[(Vec3::Y * (y - 0.008), 0.027), (Vec3::Y * (y + 0.008), 0.027)]);
    }
    s.color = Color::srgb_from_array(Stuff::Star.shine().unwrap_or([0.7; 3]));
    let head = |z: f32| Vec3::new(0.0, 0.42, z);
    s.rounded_box(head(0.0), Vec3::new(0.1, 0.11, 0.24), 0.02);
    for side in [-1.0, 1.0] {
        s.rounded_box(head(side * 0.13), Vec3::new(0.145, 0.155, 0.1), 0.028);
        s.rounded_box(head(side * 0.185), Vec3::new(0.11, 0.12, 0.03), 0.012);
    }
    s.color = Color::srgb(1.0, 0.9, 0.6);
    for side in [-1.0, 1.0] {
        for i in 0..4 {
            let a = i as f32 * PI / 4.0;
            let ray = Vec3::new(0.0, a.sin(), a.cos()) * if i % 2 == 0 { 0.075 } else { 0.045 };
            let middle = head(0.0) + Vec3::X * side * 0.05;
            s.tube(&[(middle - ray, 0.002), (middle, 0.013), (middle + ray, 0.002)]);
        }
    }
    s.outward().build()
}

/// A tool; the hand holds it at the origin, the handle points up, the working end to -z.
pub fn tool(tool: Tool, stuff: Stuff) -> Mesh {
    let mut s = Shape::new();
    s.color = WOOD;
    s.tube(&curve(12, |t| {
        // Slightly curved, thicker at the end of the grip.
        (Vec3::new(0.0, t * 0.62 - 0.12, 0.02 * (t * PI).sin()), 0.017 + 0.007 * (1.0 - t).powf(3.0))
    }));
    (s.color, s.grain) = match stuff {
        Stuff::Wood => (LIGHT_WOOD, true),
        Stuff::Stone => (STONE, false),
        Stuff::Granite => (GRANITE, false),
        metal => (Color::srgb_from_array(metal.shine().unwrap_or([0.5; 3])), false),
    };
    match tool {
        Tool::Sword => {
            s.tube(&curve(8, |t| (Vec3::new(0.0, 0.08, (t - 0.5) * 0.22), 0.018 + 0.006 * (t * PI).sin())));
            for side in [-1.0, 1.0] {
                s.surface(18, 7, |i, j| {
                    let t = i as f32 / 17.0;
                    let u = j as f32 / 3.0 - 1.0;
                    // Slightly bellied blade that runs into a point.
                    let half = 0.036 * (1.0 + 0.25 * (t * PI).sin()) * (1.0 - t.powf(6.0)).max(0.02);
                    Vec3::new(side * 0.014 * (1.0 - u * u) * (1.0 - t * 0.6), 0.1 + 0.62 * t, u * half)
                });
            }
        }
        Tool::Pickaxe => s.tube(&curve(20, |t| {
            let a = (t * 2.0 - 1.0) * 0.62;
            let thick = 0.008 + 0.028 * (1.0 - (t * 2.0 - 1.0).abs().powf(1.6));
            (Vec3::new(0.0, 0.05 + 0.43 * a.cos(), 0.43 * a.sin()), thick)
        })),
        Tool::Axe => {
            for side in [-1.0, 1.0] {
                s.surface(12, 11, |i, j| {
                    let t = i as f32 / 11.0;
                    let u = j as f32 / 5.0 - 1.0;
                    let half = 0.045 + 0.075 * t.powf(1.7);
                    let edge = 0.2 * t - 0.035 * t * u * u;
                    let thick = 0.026 * (1.0 - t.powf(1.5)) * (1.0 - 0.3 * u * u) + 0.001;
                    Vec3::new(side * thick, 0.42 + u * half, 0.035 - edge)
                });
            }
        }
        Tool::Shovel => {
            for back in [0.0, 0.012] {
                s.surface(14, 11, |i, j| {
                    let t = i as f32 / 13.0;
                    let u = j as f32 / 5.0 - 1.0;
                    let half = 0.085 * (1.0 - (2.0 * t - 0.85).abs().powf(4.0) * 0.55).max(0.05);
                    let hollow = 0.03 * (1.0 - u * u) * (t * PI).sin() + back;
                    Vec3::new(u * half, 0.46 + 0.25 * t, hollow)
                });
            }
        }
    }
    s.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_models_have_far_fewer_corners() {
        for model in [torch, bed, workbench, glowcap_stems, |level| bush(true, level)] {
            let [near, middle, far] = [0, 1, 2].map(|level| model(level).indices.len());
            assert!(middle * 2 < near && far * 3 < middle * 2, "{near} {middle} {far}");
        }
    }

    #[test]
    fn numerals_stay_on_the_glass_and_are_not_flat() {
        for text in ["I", "XIV", "MDCCLXXXVIII", "∞"] {
            let mesh = numerals(&[(text.into(), Vec2::new(0.0, 0.06), 0.19)]);
            let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            let [w, _] = LANTERN_GLASS;
            assert!(points.iter().all(|p| p[0].abs() < w / 2.0 && (-0.04..0.16).contains(&p[1])), "{text}");
            let depth = points.iter().map(|p| p[2].abs());
            let [edge, ridge] = [depth.clone().fold(1.0, f32::min), depth.fold(0.0, f32::max)];
            assert!(edge > w / 2.0 && ridge > edge + 2e-4, "{text}: {edge} {ridge}");
        }
    }
}
