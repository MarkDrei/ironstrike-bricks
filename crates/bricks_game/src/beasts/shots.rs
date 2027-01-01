//! What flies and shakes in a fight: mud, boulders and lights, puddles, shock waves, dust, the trembling camera.

use super::*;
use crate::player::MainCamera;
use bevy::transform::TransformSystems;
use bricks_world::combat::{Missile, Move, PUDDLE_FACTOR, PUDDLE_RADIUS, PUDDLE_SECONDS, Shot};

/// A shot, who threw it, and whether the player sent it back.
#[derive(Component)]
pub struct Flying {
    shot: Shot,
    by: Entity,
    back: bool,
}

/// Grows at a joint until it is thrown: at which moment of the attack it appears and leaves.
#[derive(Component)]
struct Held {
    by: Entity,
    size: f32,
    grows: f32,
    leaves: f32,
}

#[derive(Component)]
pub struct Puddle(f32);

/// A shock wave on the ground: how far it is, and how wide it gets.
#[derive(Component)]
struct Ring(f32, f32);

/// How much the camera trembles.
#[derive(Resource, Default)]
pub struct Shake(pub f32);

#[derive(Resource)]
pub struct Looks {
    ball: Handle<Mesh>,
    rock: Handle<Mesh>,
    ring: Handle<Mesh>,
    /// In the order of `Missile`, then earth and sparks.
    stuff: [Handle<StandardMaterial>; 5],
}

pub struct ShotsPlugin;

impl Plugin for ShotsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Shake>()
            .add_systems(Startup, setup)
            .add_systems(Update, (soak, fly, swell, spread).chain().after(super::live).before(super::suffer))
            .add_systems(PostUpdate, tremble.before(TransformSystems::Propagate));
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut stuff = |c: [f32; 3], light: f32, rough: f32| {
        materials.add(StandardMaterial {
            base_color: Color::linear_rgb(c[0], c[1], c[2]),
            emissive: LinearRgba::rgb(c[0] * light, c[1] * light, c[2] * light),
            perceptual_roughness: rough,
            ..default()
        })
    };
    // A boulder: a ball with dents and edges.
    let mut rock = Sphere::new(1.0).mesh().ico(9).unwrap();
    if let Some(VertexAttributeValues::Float32x3(points)) = rock.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for p in points {
            let v = Vec3::from(*p);
            let cut = (0..14).map(|i| {
                let r = |salt: u64| hash2(salt, i, 9) - 0.5;
                let n = Vec3::new(r(1), r(2), r(3)).normalize();
                0.88 + 0.2 * r(4) - n.dot(v).max(0.01)
            });
            let far = cut.map(|d| (1.0 + d.min(0.0)).max(0.5)).fold(1.0, f32::min);
            *p = (v * (far + 0.02 * (v.x * 23.0).sin() * (v.y * 19.0 + v.z * 27.0).sin())).into();
        }
    }
    rock.compute_smooth_normals();
    commands.insert_resource(Looks {
        rock: meshes.add(rock),
        ball: meshes.add(Sphere::new(1.0).mesh().ico(4).unwrap()),
        ring: meshes.add(Torus { minor_radius: 0.035, major_radius: 1.0 }),
        stuff: [
            stuff([0.07, 0.075, 0.02], 0.0, 0.15),
            stuff([0.16, 0.15, 0.155], 0.0, 0.95),
            stuff([0.06, 0.6, 0.5], 2.6, 0.5),
            stuff([0.13, 0.08, 0.045], 0.0, 1.0),
            stuff([1.0, 0.7, 0.25], 14.0, 0.5),
        ],
    });
}

impl Looks {
    fn body(&self, what: Missile) -> impl Bundle {
        let mesh = if what == Missile::Rock { &self.rock } else { &self.ball };
        (Mesh3d(mesh.clone()), MeshMaterial3d(self.stuff[what as usize].clone()), NotShadowCaster)
    }

    /// Drops or crumbs fly up; `stuff` as in `Looks`.
    fn splash(&self, commands: &mut Commands, stuff: usize, at: Vec3, count: i32, size: f32, force: f32) {
        for i in 0..count {
            let r = |salt: u64| hash2(salt, i, (at.x * 977.0) as i32 ^ (at.z * 991.0) as i32);
            let (sin, cos) = (r(1) * 2.0 * PI).sin_cos();
            let out = Vec3::new(cos, 0.0, sin);
            commands.spawn((
                Mesh3d(self.ball.clone()),
                MeshMaterial3d(self.stuff[stuff].clone()),
                Transform::from_translation(at + out * 0.2)
                    .with_scale(Vec3::splat(size * (0.5 + 0.5 * r(2)))),
                Chip { speed: (out * (1.0 + 3.0 * r(3)) + Vec3::Y * (1.5 + 3.0 * r(4))) * force, age: 0.0 },
                NotShadowCaster,
            ));
        }
    }

    pub fn dust(&self, commands: &mut Commands, at: Vec3, force: f32) {
        self.splash(commands, 3, at, (24.0 * force) as i32, 0.09, 0.4 + 0.6 * force);
    }

    /// Where a blade meets an attack in the right moment.
    pub fn sparks(&self, commands: &mut Commands, at: Vec3) {
        self.splash(commands, 4, at, 34, 0.014, 1.5);
    }

    pub fn wave(&self, commands: &mut Commands, at: Vec3, wide: f32) {
        commands.spawn((
            Mesh3d(self.ring.clone()),
            MeshMaterial3d(self.stuff[3].clone()),
            Transform::from_translation(at + Vec3::Y * 0.05).with_scale(Vec3::ZERO),
            Ring(0.0, wide),
            NotShadowCaster,
        ));
    }

    pub fn throw(&self, commands: &mut Commands, shot: Shot, by: Entity, back: bool) {
        let what = shot.what;
        let place = Transform::from_translation(shot.pos.into()).with_scale(Vec3::splat(shown_radius(what)));
        let e = commands.spawn((self.body(what), place, Flying { shot, by, back })).id();
        if what == Missile::Bolt {
            commands.spawn((
                PointLight {
                    color: Color::srgb(0.35, 1.0, 0.9),
                    intensity: 22_000.0,
                    range: 7.0,
                    ..default()
                },
                ChildOf(e),
            ));
        }
    }

    /// The things that an attack throws later become visible at the body.
    pub fn ready(&self, commands: &mut Commands, m: Move, by: Entity, joints: &[Entity]) {
        let script = m.script();
        let Some(what) = script.throws else { return };
        for (i, &leaves) in script.lands.iter().enumerate() {
            let (joint, at, grows) = match what {
                Missile::Mud => (by, Vec3::new(0.0, 0.42, -0.5), leaves - 0.12),
                Missile::Rock => (joints[5], Vec3::new(0.0, -0.62, -0.05), 0.7),
                Missile::Bolt => {
                    // Around the tip of the pole, seen from the shoulders.
                    let (sin, cos) = (i as f32 * 2.1).sin_cos();
                    (joints[3], Vec3::new(0.3 + 0.2 * cos, 1.2 + 0.2 * sin, -0.38), 0.5 + 0.25 * i as f32)
                }
            };
            commands.spawn((
                self.body(what),
                Transform::from_translation(at).with_scale(Vec3::splat(1e-4)),
                Held { by, size: shown_radius(what), grows, leaves },
                ChildOf(joint),
            ));
        }
    }
}

fn shown_radius(what: Missile) -> f32 {
    if what == Missile::Bolt { 0.085 } else { what.radius() }
}

/// What a creature holds grows, and leaves its hand or is dropped with the attack.
fn swell(mut commands: Commands, beasts: Query<&Beast>, mut held: Query<(Entity, &Held, &mut Transform)>) {
    for (e, h, mut tf) in &mut held {
        let since = beasts.get(h.by).ok().and_then(|b| b.0.attack).map(|(_, t)| t);
        match since.filter(|t| *t < h.leaves) {
            Some(t) => {
                let u = ((t - h.grows) / (h.leaves - h.grows).min(0.4)).clamp(0.0, 1.0);
                tf.scale = Vec3::splat((h.size * u * (2.0 - u)).max(1e-4));
            }
            None => commands.entity(e).despawn(),
        }
    }
}

fn fly(
    mut commands: Commands,
    clock: Res<SimClock>,
    looks: Res<Looks>,
    blocks: Res<Blocks>,
    player: Res<crate::player::Player>,
    mut harm: ResMut<Harm>,
    mut shake: ResMut<Shake>,
    mut sounds: ResMut<Sounds>,
    mut flying: Query<(Entity, &mut Flying, &mut Transform)>,
    mut beasts: Query<&mut Beast>,
) {
    if clock.dt <= 0.0 {
        return;
    }
    let me = Vec3::from(player.body.pos);
    let prey = (player.mode != Mode::Fly).then_some(player.body.pos);
    for (e, mut f, mut tf) in &mut flying {
        let Flying { shot, by, back } = &mut *f;
        let what = shot.what;
        let thrower = beasts.get_mut(*by).ok();
        let aim = if *back { thrower.as_ref().map(|b| b.0.body.pos) } else { prey };
        let landed = shot.step(clock.dt, aim, &|from, to| clear(&blocks, from, to));
        tf.translation = shot.pos.into();
        tf.rotation *= Quat::from_euler(EulerRot::XYZ, clock.dt * 9.0, clock.dt * 4.0, 0.0);
        let size = shown_radius(what);
        let Some(landed) = landed else {
            // A trail of drops, crumbs or sparks.
            let r = |salt: u64| hash2(salt, clock.steps as i32, e.index_u32() as i32) - 0.5;
            commands.spawn((
                Mesh3d(looks.ball.clone()),
                MeshMaterial3d(looks.stuff[what as usize].clone()),
                Transform::from_translation(tf.translation).with_scale(Vec3::splat(size * 0.4)),
                Chip { speed: Vec3::new(r(1), 1.0 + r(2), r(3)) * 0.8, age: 0.2 },
                NotShadowCaster,
            ));
            continue;
        };
        commands.entity(e).despawn();
        let at = Vec3::from(landed.at);
        let volume = loudness(at.distance(me));
        if landed.hit && *back {
            // Dazes, but the last blow is up to the player.
            if let Some(mut b) = thrower {
                b.0.life = (b.0.life - shot.damage).max(1.0);
                b.0.stun(player.body.pos);
            }
        } else if landed.hit {
            let from = (at - Vec3::from(shot.vel).normalize_or_zero()).to_array();
            harm.0.push((Blow { damage: shot.damage, from, ranged: true }, *by));
        }
        looks.splash(&mut commands, what as usize, at, 14, size * 0.5, 0.8);
        let (sound, speed) = match what {
            Missile::Mud => (Sound::Splash, 1.5),
            Missile::Rock => (Sound::Break(Stuff::Stone), 0.6),
            Missile::Bolt => (Sound::Glass, 1.8),
        };
        sounds.play_as(sound, volume, speed);
        if what == Missile::Rock {
            looks.dust(&mut commands, at, 0.8);
            shake.0 += 0.8 * volume;
        }
        if what == Missile::Mud
            && let Some((cell, _)) =
                raycast(landed.at, [0.0, -1.0, 0.0], 2.5, |x, y, z| blocks.solid(x, y, z))
        {
            let ground = Vec3::new(at.x, cell[1] as f32 + 1.02, at.z);
            commands.spawn((
                looks.body(what),
                Transform::from_translation(ground).with_scale(Vec3::new(PUDDLE_RADIUS, 0.03, PUDDLE_RADIUS)),
                Puddle(PUDDLE_SECONDS),
            ));
        }
    }
}

/// Puddles hold back whoever stands in them, and dry up.
fn soak(
    mut commands: Commands,
    clock: Res<SimClock>,
    player: Res<crate::player::Player>,
    mut condition: ResMut<Condition>,
    mut puddles: Query<(Entity, &mut Puddle, &mut Transform)>,
) {
    let me = Vec3::from(player.body.pos);
    let mut stuck = false;
    for (e, mut p, mut tf) in &mut puddles {
        p.0 -= clock.dt;
        if p.0 <= 0.0 {
            commands.entity(e).despawn();
        }
        let wide = PUDDLE_RADIUS * p.0.clamp(0.01, 1.0);
        (tf.scale.x, tf.scale.z) = (wide, wide * 0.9);
        let off = me - tf.translation;
        stuck |= off.xz().length() < wide + 0.2 && off.y.abs() < 0.4;
    }
    condition.mired = if stuck { PUDDLE_FACTOR } else { 1.0 };
}

fn spread(mut commands: Commands, clock: Res<SimClock>, mut all: Query<(Entity, &mut Ring, &mut Transform)>) {
    for (e, mut r, mut tf) in &mut all {
        r.0 += clock.dt / 0.55;
        if r.0 >= 1.0 {
            commands.entity(e).despawn();
        }
        let wide = r.1 * (1.0 - (1.0 - r.0).powi(2)) + 0.2;
        tf.scale = Vec3::new(wide, 1.6 * (1.0 - r.0).max(0.01), wide);
    }
}

fn tremble(
    clock: Res<SimClock>,
    settings: Res<crate::config::Settings>,
    mut shake: ResMut<Shake>,
    mut camera: Single<&mut Transform, With<MainCamera>>,
) {
    shake.0 = (shake.0 * (-clock.dt * 7.0).exp()).min(1.2);
    // The orbiting camera is not placed anew in every frame.
    if shake.0 < 0.01 || clock.dt <= 0.0 || settings.orbit_view {
        return;
    }
    let t = clock.seconds;
    let wave = Vec3::new((t * 61.0).sin(), (t * 83.0).cos(), (t * 47.0).sin()) * shake.0;
    camera.translation += wave * 0.045;
    camera.rotation *= Quat::from_euler(EulerRot::XYZ, wave.y * 0.012, 0.0, wave.x * 0.012);
}
