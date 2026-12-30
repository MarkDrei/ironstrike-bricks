//! What flutters close to the player: butterflies over flowers by day, fireflies in dark woods and between
//! crystals at night, and petals that fall from cherry trees.

use std::f32::consts::{PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bricks_world::noise::hash2;
use bricks_world::{Biome, Block};

use crate::player::Player;
use crate::shapes::Shape;
use crate::sky::{DayTime, sun_direction};
use crate::testhook::SimClock;
use crate::world::Blocks;

const BUTTERFLIES: usize = 36;
const FIREFLIES: usize = 40;
const PETALS: usize = 60;
/// How long a petal falls, and from how high.
const PETAL_SECONDS: f32 = 7.0;
const PETAL_HEIGHT: f32 = 5.0;
/// They live this close to the player.
const NEAR: f32 = 13.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Butterfly,
    Firefly,
    Petal,
}

#[derive(Component)]
pub struct Flyer {
    pub kind: Kind,
    number: i32,
    /// The place it flies around (a petal lands there) in this world, and how often it got a new one.
    home: Vec3,
    world: i32,
    moves: u64,
    here: bool,
}

/// Wing on this side (-1 left, 1 right).
#[derive(Component)]
struct Wing(f32);

pub struct FlutterPlugin;

impl Plugin for FlutterPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, (settle, fly).chain());
    }
}

/// One pair of wings, seen from above, in rings from light to dark.
fn wing([inner, outer]: [Color; 2], side: f32) -> Mesh {
    let mut s = Shape::new();
    s.grain = false;
    let dark = Color::srgb(0.1, 0.07, 0.1);
    for (from, to, color) in [(0.0, 0.45, inner), (0.45, 0.8, outer), (0.8, 1.0, dark)] {
        s.color = color;
        s.surface(3, 21, |i, j| {
            let a = (j as f32 / 20.0 - 0.5) * 2.7;
            // The front wing is long and pointed, the one behind it round.
            let front = 0.15 * (-((a - 0.62) / 0.55).powi(2)).exp();
            let back = 0.115 * (-((a + 0.6) / 0.5).powi(2)).exp();
            let r = 1.3 * (0.02 + front + back) * (from + (to - from) * i as f32 / 2.0);
            Vec3::new(side * r * a.cos(), 0.0, -r * a.sin())
        });
    }
    s.build()
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let kinds = [
        [Color::srgb(1.0, 0.86, 0.4), Color::srgb(0.98, 0.52, 0.12)],
        [Color::srgb(0.7, 0.9, 1.0), Color::srgb(0.2, 0.5, 0.96)],
        [Color::srgb(1.0, 1.0, 0.94), Color::srgb(1.0, 0.86, 0.3)],
    ];
    let wings = kinds.map(|k| [-1.0, 1.0].map(|side| (side, meshes.add(wing(k, side)))));
    let mut body = Shape::new();
    body.grain = false;
    body.color = Color::srgb(0.13, 0.1, 0.1);
    body.tube(&[
        (Vec3::Z * 0.06, 0.003),
        (Vec3::Z * 0.01, 0.008),
        (Vec3::Z * -0.045, 0.007),
        (Vec3::Z * -0.055, 0.002),
    ]);
    let body = meshes.add(body.build());
    let plain = materials.add(StandardMaterial {
        cull_mode: None,
        double_sided: true,
        perceptual_roughness: 0.8,
        ..default()
    });
    let spark = meshes.add(Sphere::new(0.022).mesh().ico(2).unwrap());
    let glow = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::rgb(9.0, 11.0, 1.6),
        ..default()
    });
    let petal = meshes.add(Cuboid::new(0.1, 0.008, 0.07));
    let pink = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.66, 0.8),
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        ..default()
    });
    for number in 0..(BUTTERFLIES + FIREFLIES + PETALS) {
        let kind = match number {
            n if n < BUTTERFLIES => Kind::Butterfly,
            n if n < BUTTERFLIES + FIREFLIES => Kind::Firefly,
            _ => Kind::Petal,
        };
        let flyer =
            Flyer { kind, number: number as i32, home: Vec3::INFINITY, world: 0, moves: 0, here: false };
        let mut e = commands.spawn((Transform::default(), Visibility::Hidden, NotShadowCaster, flyer));
        let simple = match kind {
            Kind::Butterfly => None,
            Kind::Firefly => Some((&spark, &glow)),
            Kind::Petal => Some((&petal, &pink)),
        };
        if let Some((mesh, material)) = simple {
            e.insert((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
            continue;
        }
        e.insert((Mesh3d(body.clone()), MeshMaterial3d(plain.clone()))).with_children(|e| {
            for (side, mesh) in &wings[number % 3] {
                let mesh = (Mesh3d(mesh.clone()), MeshMaterial3d(plain.clone()));
                e.spawn((mesh, Transform::default(), Wing(*side), NotShadowCaster));
            }
        });
    }
}

/// Those that are too far away get a new place.
fn settle(
    blocks: Res<Blocks>,
    day: Res<DayTime>,
    player: Res<Player>,
    mut flyers: Query<(&mut Flyer, &mut Visibility)>,
) {
    let me = Vec3::from(player.body.pos);
    let light = sun_direction(day.hours).y;
    let world = &blocks.0;
    for (mut f, mut visible) in &mut flyers {
        if f.home.xz().distance(me.xz()) > NEAR || f.world != world.generator.world {
            f.world = world.generator.world;
            f.moves += 1;
            let r = |salt: u64| hash2(f.moves * 8 + salt, f.number, 5);
            let (turn, far) = (r(1) * TAU, NEAR * r(2).sqrt() * 0.98);
            let [x, z] = [me.x + far * turn.cos(), me.z + far * turn.sin()];
            let (cx, cz) = (x.floor() as i32, z.floor() as i32);
            let ground = world.generator.height(cx, cz).max(-1) + 1;
            let up = match f.kind {
                Kind::Butterfly => 0.75 + 0.7 * r(3),
                Kind::Firefly => 0.5 + 1.8 * r(3),
                Kind::Petal => 0.0,
            };
            let biome = world.land(cx, cz).1;
            let likes = match f.kind {
                Kind::Butterfly => matches!(biome, Biome::Lavender | Biome::Cherry),
                Kind::Firefly => matches!(biome, Biome::Giants | Biome::Crystal),
                Kind::Petal => biome == Biome::Cherry,
            };
            // Not in houses: only trees may be above.
            let mut above = (ground..ground + 32).filter_map(|y| world.block(cx, y, cz));
            f.here = likes
                && above.all(|b| !b.is_solid() || b.is_leaves() || b == Block::Wood)
                && !world.parts().covers([x, ground as f32, z]);
            f.home = Vec3::new(x, ground as f32 + up, z);
        }
        let awake = match f.kind {
            Kind::Butterfly => light > 0.05,
            Kind::Firefly => light < 0.02,
            Kind::Petal => true,
        };
        visible.set_if_neq(if f.here && awake { Visibility::Inherited } else { Visibility::Hidden });
    }
}

fn fly(
    clock: Res<SimClock>,
    mut flyers: Query<(&Flyer, &Visibility, &mut Transform, Option<&Children>)>,
    mut wings: Query<(&Wing, &mut Transform), Without<Flyer>>,
) {
    for (f, visible, mut tf, children) in &mut flyers {
        if *visible == Visibility::Hidden {
            continue;
        }
        let own = f.number as f32 * 7.3;
        let t = clock.seconds + own;
        if f.kind == Kind::Petal {
            let fall = (t / PETAL_SECONDS).fract();
            let swing = t * 2.4;
            let aside = Vec3::new(0.5 * swing.sin() + 1.2 * (1.0 - fall), 0.0, 0.35 * (swing * 0.7).cos());
            tf.translation = f.home + aside + Vec3::Y * (PETAL_HEIGHT * (1.0 - fall) + 0.02);
            tf.rotation = Quat::from_euler(EulerRot::YXZ, t * 0.9, 0.9 * swing.cos(), 0.7 * swing.sin());
            // Grows and shrinks instead of popping up.
            tf.scale = Vec3::splat((fall * 12.0).min((1.0 - fall) * 12.0).min(1.0));
            continue;
        }
        let speed = if f.kind == Kind::Firefly { 0.35 } else { 0.8 };
        let at = |t: f32| {
            let (a, b) = (t * speed, own);
            Vec3::new(
                (a + b).sin() + 0.4 * (a * 2.3).sin(),
                0.25 * (a * 1.7 + b).sin(),
                (a * 0.8).cos() + 0.4 * (a * 1.9 + b).cos(),
            )
        };
        let (here, ahead) = (at(t), at(t + 0.05));
        if f.kind == Kind::Firefly {
            tf.translation = f.home + here;
            let pulse = (t * 1.3).sin().max(0.0).powf(0.6);
            tf.scale = Vec3::splat(0.25 + 0.9 * pulse);
            continue;
        }
        let beat = (t * 19.0).sin();
        *tf = Transform::from_translation(f.home + here + Vec3::Y * 0.02 * beat)
            .looking_to((ahead - here).with_y(0.0).normalize_or(Vec3::NEG_Z), Vec3::Y);
        for &child in children.into_iter().flatten() {
            if let Ok((wing, mut tf)) = wings.get_mut(child) {
                tf.rotation = Quat::from_rotation_z(wing.0 * (0.35 + 0.75 * beat * (PI * 0.3).cos()));
            }
        }
    }
}
