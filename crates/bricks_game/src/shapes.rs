//! Builds smooth 3D models (boat, workbench, tools) from curves: tubes, rounded boxes and free
//! surfaces. All parts of a model share one mesh and the wood material; colours are per vertex.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bricks_world::items::{Material as Stuff, Tool};
use bricks_world::noise::value2;

pub const LIGHT_WOOD: Color = Color::srgb(0.78, 0.58, 0.37);
pub const WOOD: Color = Color::srgb(0.6, 0.41, 0.25);
pub const DARK_WOOD: Color = Color::srgb(0.38, 0.25, 0.15);
const STONE: Color = Color::srgb(0.55, 0.56, 0.58);
const IRON: Color = Color::srgb(0.3, 0.31, 0.34);

/// Material of all models: wood grain that is tinted by the vertex colours.
#[derive(Resource, Clone)]
pub struct Wood(pub Handle<StandardMaterial>);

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
    commands.insert_resource(Wood(materials.add(StandardMaterial {
        base_color_texture: Some(images.add(image)),
        perceptual_roughness: 0.75,
        reflectance: 0.3,
        double_sided: true,
        cull_mode: None,
        ..default()
    })));
}

#[derive(Clone)]
pub struct Shape {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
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
            place: Transform::IDENTITY,
            color: WOOD,
            grain: true,
        }
    }

    /// A surface through rows of points, `at(row, column)` = (position, normal). The grain follows
    /// the rows.
    fn grid(&mut self, rows: usize, columns: usize, at: impl Fn(usize, usize) -> (Vec3, Vec3)) {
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
                self.indices.extend([a, a + c, a + 1, a + 1, a + c, a + c + 1]);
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
        const SIDES: usize = 14;
        let n = path.len();
        self.grid(n + 2, SIDES + 1, |i, j| {
            let k = i.clamp(1, n) - 1;
            let (centre, radius) = path[k];
            let ahead = (path[(k + 1).min(n - 1)].0 - path[k.saturating_sub(1)].0).normalize_or(Vec3::Y);
            let side = ahead.any_orthonormal_vector();
            let a = j as f32 / SIDES as f32 * TAU;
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
        const STEPS: usize = 4;
        let inner = size / 2.0 - round;
        // Angles run through every quarter with both ends doubled, which leaves flat faces between.
        let quarter = |k: usize| (k % (STEPS + 1)) as f32 / STEPS as f32 * FRAC_PI_2;
        let (rows, columns) = (2 * (STEPS + 1) + 2, 4 * (STEPS + 1) + 1);
        self.grid(rows, columns, |i, j| {
            if i == 0 || i == rows - 1 {
                let y = if i == 0 { -1.0 } else { 1.0 };
                return (centre + Vec3::Y * y * size.y / 2.0, Vec3::Y * y);
            }
            let up = (i - 1) / (STEPS + 1);
            let pitch = quarter(i - 1) - FRAC_PI_2 * (1 - up) as f32;
            let j = j % (columns - 1);
            let q = j / (STEPS + 1);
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
                let across = n.cross(along);
                let sign = |i: usize| i as f32 * 2.0 - 1.0;
                self.grid(2, 2, |i, j| ((n + along * sign(i) + across * sign(j)) * size / 2.0, n));
            }
        }
    }

    /// Copy another model into this one.
    pub fn add(&mut self, other: &Shape, at: Transform) {
        let first = self.positions.len() as u32;
        self.positions.extend(other.positions.iter().map(|&p| at.transform_point(p.into()).to_array()));
        self.normals.extend(other.normals.iter().map(|&n| (at.rotation * Vec3::from(n)).to_array()));
        self.uvs.extend(&other.uvs);
        self.colors.extend(&other.colors);
        self.indices.extend(other.indices.iter().map(|i| i + first));
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// A ball with a slightly uneven surface.
    fn blob(&mut self, centre: Vec3, radius: f32, [rows, columns]: [usize; 2], uneven: f32) {
        self.grid(rows, columns, |i, j| {
            let pitch = (i as f32 / (rows - 1) as f32 - 0.5) * PI;
            let yaw = (j % (columns - 1)) as f32 / (columns - 1) as f32 * TAU;
            let n = Vec3::new(yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos());
            let r =
                radius * (1.0 + uneven * (n.x * 9.0 + centre.z * 40.0).sin() * (n.y * 8.0 + n.z * 7.0).cos());
            (centre + n * r, n)
        });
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
fn curve(n: usize, f: impl Fn(f32) -> (Vec3, f32)) -> Vec<(Vec3, f32)> {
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
        (Vec3::new(0.0, 0.7 + 0.95 * t - 0.25 * bend * bend, -2.1 + 0.42 * bend.powf(1.5)), 0.022 - 0.006 * t)
    }));
    s.place = Transform::from_translation(LANTERN);
    s.tube(&[(Vec3::Y * 0.12, 0.11), (Vec3::Y * 0.15, 0.09), (Vec3::Y * 0.2, 0.03), (Vec3::Y * 0.24, 0.015)]);
    s.tube(&[(Vec3::Y * -0.15, 0.07), (Vec3::Y * -0.12, 0.1)]);
    s.build()
}

/// Centre of the lantern glass of the boat.
pub const LANTERN: Vec3 = Vec3::new(0.0, 1.18, -1.68);

/// The glowing, pear-shaped lantern glass.
pub fn lantern_glass() -> Mesh {
    let mut s = Shape::new();
    s.color = Color::WHITE;
    s.grain = false;
    s.tube(&curve(10, |t| {
        let a = t * PI;
        (Vec3::Y * (t * 0.24 - 0.12), 0.06 + 0.045 * a.sin() - 0.012 * t)
    }));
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

/// A log of a campfire along x.
pub fn log() -> Mesh {
    let mut s = Shape::new();
    s.color = DARK_WOOD;
    s.tube(&curve(6, |t| {
        (Vec3::new(t - 0.5, 0.01 * (t * 9.0).sin(), 0.0), 0.075 + 0.012 * (t * 12.0).sin())
    }));
    s.build()
}

/// Berry bush in the middle of the cell floor (origin), with or without berries.
pub fn bush(berries: bool) -> Shape {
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
        s.blob(centre, r, [8, 12], 0.1);
    }
    if berries {
        s.color = Color::srgb(0.85, 0.07, 0.13);
        for i in 0..14 {
            // Spread over the outside of the blobs.
            let (centre, r) = blobs[i % blobs.len()];
            let yaw = i as f32 * 2.4;
            let n = Vec3::new(yaw.cos(), 0.25 + 0.12 * (i % 4) as f32, yaw.sin()).normalize();
            let away = if centre.x == 0.0 { n } else { (n + centre.with_y(0.0) * 3.0).normalize() };
            s.blob(centre + away * r, 0.045, [5, 7], 0.0);
        }
    }
    s
}

/// Where the flame of an upright torch burns.
pub const TORCH_TIP: Vec3 = Vec3::new(0.0, 0.66, 0.0);

/// Torch standing on the origin.
pub fn torch() -> Shape {
    let mut s = Shape::new();
    s.color = WOOD;
    s.tube(&curve(8, |t| (Vec3::Y * t * 0.52, 0.026 + 0.012 * t)));
    s.color = DARK_WOOD;
    s.tube(&curve(8, |t| (Vec3::Y * (0.44 + 0.14 * t), 0.045 + 0.012 * (t * PI * 3.0).sin().abs())));
    s
}

/// Bottle with a cork and a rolled letter, lying around its middle.
pub fn bottle() -> Mesh {
    let mut s = Shape::new();
    s.grain = false;
    let line = |points: &[(f32, f32)]| points.iter().map(|&(y, r)| (Vec3::Y * y, r)).collect::<Vec<_>>();
    s.color = Color::srgb(0.2, 0.5, 0.34);
    s.tube(&line(&[(-0.24, 0.08), (-0.22, 0.1), (0.04, 0.1), (0.12, 0.07), (0.17, 0.04), (0.29, 0.036)]));
    s.color = Color::srgb(0.95, 0.9, 0.75);
    s.tube(&line(&[(-0.14, 0.106), (0.0, 0.106)]));
    s.color = LIGHT_WOOD;
    s.tube(&line(&[(0.28, 0.03), (0.35, 0.034)]));
    s.build()
}

/// Bed over two cells; the head is in the cell 0..1, the foot towards +z.
pub fn bed() -> Shape {
    let mut s = Shape::new();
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

/// Two eyes at height y, on the front (-z).
pub fn eyes(y: f32, front: f32, apart: f32, r: f32) -> Mesh {
    let mut s = Shape::new();
    s.grain = false;
    s.color = Color::BLACK;
    for x in [-apart, apart] {
        s.blob(Vec3::new(x, y, -front), r, [6, 9], 0.0);
    }
    s.build()
}

/// A drop of jelly.
pub fn slime() -> Mesh {
    let mut s = Shape::new();
    s.grain = false;
    s.color = Color::srgb(0.35, 0.78, 0.36);
    s.grid(14, 25, |i, j| {
        let pitch = i as f32 / 13.0 * PI - FRAC_PI_2;
        let yaw = (j % 24) as f32 / 24.0 * TAU;
        let n = Vec3::new(yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos());
        // Flat below, bulging just above the ground.
        let wide = 0.46 * (1.0 + 0.08 * (yaw * 3.0).sin() * (0.5 - pitch.sin() * 0.5));
        let y = if n.y < 0.0 { 0.2 + n.y * 0.19 } else { 0.2 + n.y * 0.5 };
        (Vec3::new(n.x * wide, y, n.z * wide), n)
    });
    s.color = Color::srgb(0.2, 0.5, 0.25);
    s.blob(Vec3::new(0.05, 0.3, 0.05), 0.15, [8, 12], 0.15);
    s.build()
}

/// A hooded cloak with nobody inside.
pub fn shade() -> Mesh {
    let mut s = Shape::new();
    s.grain = false;
    s.color = Color::srgb(0.12, 0.1, 0.17);
    s.surface(22, 33, |i, j| {
        let t = i as f32 / 21.0;
        let yaw = -(j as f32) / 32.0 * TAU;
        // From the hood over the shoulders to a wide, ragged hem.
        let r = 0.25 * (t * 9.0).min(1.0).sqrt() - 0.07 * smooth(0.12, 0.24, t)
            + 0.12 * smooth(0.24, 0.4, t)
            + 0.14 * t * t;
        let fold = 1.0 + 0.1 * t * (yaw * 7.0).sin();
        let hem = if i == 21 { 0.1 * (yaw * 5.0).sin() } else { 0.0 };
        Vec3::new(yaw.cos() * r * fold, 1.8 - 1.7 * t + hem, yaw.sin() * r * fold)
    });
    // The dark opening of the hood.
    s.color = Color::srgb(0.01, 0.01, 0.015);
    s.blob(Vec3::new(0.0, 1.53, -0.09), 0.155, [10, 16], 0.0);
    // Sleeves that reach forward.
    s.color = Color::srgb(0.15, 0.12, 0.21);
    for side in [-1.0, 1.0] {
        s.tube(&curve(12, |t| {
            let p = Vec3::new(side * (0.24 + 0.06 * (t * PI).sin()), 1.25 - 0.2 * t, -0.05 - 0.4 * t);
            (p, 0.06 + 0.05 * t * t)
        }));
    }
    s.build()
}

/// An old man in a long coat with a wide hat and a pole.
pub fn ferryman() -> Mesh {
    let mut s = Shape::new();
    s.grain = false;
    let skin = Color::srgb(0.62, 0.45, 0.34);
    s.color = Color::srgb(0.1, 0.17, 0.2);
    s.surface(20, 33, |i, j| {
        let t = i as f32 / 19.0;
        let yaw = -(j as f32) / 32.0 * TAU;
        // Neck, shoulders, a belt and a coat that widens to the floor.
        let r =
            0.09 + 0.15 * smooth(0.0, 0.16, t) - 0.04 * smooth(0.25, 0.42, t) + 0.15 * smooth(0.42, 1.0, t);
        let fold = 1.0 + 0.07 * smooth(0.45, 1.0, t) * (yaw * 9.0).sin();
        Vec3::new(yaw.cos() * r * fold * 1.12, 1.5 - 1.47 * t, yaw.sin() * r * fold)
    });
    s.color = DARK_WOOD;
    s.tube(&curve(25, |t| {
        let a = t * TAU;
        (Vec3::new(a.cos() * 0.235, 0.9, a.sin() * 0.21), 0.025)
    }));
    // Head, nose and a long beard.
    s.color = skin;
    s.blob(Vec3::new(0.0, 1.62, -0.02), 0.13, [12, 18], 0.0);
    s.blob(Vec3::new(0.0, 1.61, -0.155), 0.028, [8, 10], 0.0);
    s.color = Color::srgb(0.72, 0.73, 0.7);
    s.tube(&curve(12, |t| {
        (Vec3::new(0.0, 1.57 - 0.38 * t, -0.1 - 0.13 * (t * 2.2).sin()), 0.1 * (1.0 - t).sqrt())
    }));
    s.color = Color::srgb(0.01, 0.01, 0.015);
    for x in [-0.05, 0.05] {
        s.blob(Vec3::new(x, 1.65, -0.135), 0.016, [6, 8], 0.0);
    }
    // The brim hangs a little, the crown is dented by many years.
    s.color = Color::srgb(0.16, 0.12, 0.08);
    s.surface(16, 33, |i, j| {
        let t = i as f32 / 15.0;
        let yaw = -(j as f32) / 32.0 * TAU;
        let r = if t < 0.5 { 0.14 * (t * 2.0).powf(0.35) } else { 0.14 + 0.24 * (t * 2.0 - 1.0) };
        let y =
            1.93 - 0.2 * smooth(0.1, 0.55, t) - 0.05 * smooth(0.6, 1.0, t) + 0.015 * (yaw * 2.0).sin() * t;
        Vec3::new(yaw.cos() * r, y, yaw.sin() * r)
    });
    // One arm holds the pole, the other hangs down.
    let pole = Vec3::new(0.42, 0.0, -0.2);
    let arms = [
        (Vec3::new(0.2, 1.36, 0.0), Vec3::new(0.38, 1.02, 0.02), pole.with_y(1.2)),
        (Vec3::new(-0.2, 1.36, 0.0), Vec3::new(-0.34, 1.05, 0.03), Vec3::new(-0.27, 0.8, -0.12)),
    ];
    for (shoulder, elbow, hand) in arms {
        s.color = Color::srgb(0.12, 0.2, 0.24);
        s.tube(&curve(12, |t| {
            let p = shoulder.lerp(elbow, t).lerp(elbow.lerp(hand, t), t);
            (p, 0.075 + 0.02 * t)
        }));
        s.color = skin;
        s.blob(hand, 0.055, [8, 12], 0.0);
    }
    s.color = WOOD;
    s.grain = true;
    s.tube(&curve(16, |t| (pole + Vec3::new(0.012 * (t * 5.0).sin(), 0.04 + 2.5 * t, 0.0), 0.024)));
    s.build()
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A pile of round boulders that learnt to walk.
pub fn golem() -> Mesh {
    let mut s = Shape::new();
    s.grain = false;
    let mut stone = |light: f32, centre: [f32; 3], r: f32| {
        s.color = Color::srgb(0.42 * light, 0.41 * light, 0.43 * light);
        s.blob(centre.into(), r, [12, 18], 0.07);
    };
    stone(1.0, [0.0, 1.0, 0.0], 0.46);
    stone(0.9, [0.0, 0.66, 0.03], 0.36);
    stone(1.15, [0.0, 1.52, -0.08], 0.26);
    for side in [-1.0, 1.0] {
        stone(1.1, [side * 0.5, 1.28, 0.0], 0.23);
        stone(0.95, [side * 0.62, 0.98, -0.06], 0.16);
        stone(1.05, [side * 0.64, 0.68, -0.14], 0.2);
        stone(0.85, [side * 0.23, 0.38, 0.0], 0.19);
        stone(1.0, [side * 0.24, 0.15, -0.05], 0.19);
    }
    // Moss on head and shoulders.
    s.color = Color::srgb(0.3, 0.42, 0.2);
    s.blob(Vec3::new(0.05, 1.66, 0.0), 0.17, [8, 12], 0.12);
    s.blob(Vec3::new(-0.5, 1.4, 0.03), 0.14, [8, 12], 0.12);
    s.blob(Vec3::new(0.2, 1.3, 0.24), 0.17, [8, 12], 0.12);
    s.build()
}

/// Stems of a group of mushrooms; origin in the middle of the cell floor.
pub fn glowcap_stems() -> Shape {
    let mut s = Shape::new();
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

/// Place, height and cap radius of the mushrooms in a group.
const GLOWCAPS: [([f32; 2], f32, f32); 4] = [
    ([0.0, 0.0], 0.5, 0.2),
    ([0.24, 0.1], 0.32, 0.14),
    ([-0.2, 0.18], 0.26, 0.12),
    ([-0.05, -0.25], 0.2, 0.1),
];

/// Workbench standing in the cell 0..1.
pub fn workbench() -> Shape {
    let mut s = Shape::new();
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
