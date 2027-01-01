//! Friendly animals: where they appear, and how they move. Their behaviour is in `bricks_world::animals`.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::{Indices, MeshTag, PrimitiveTopology};
use bevy::prelude::*;
use bricks_world::animals::{Animal, Doing, Someone, Species, TUSKS, apart, group};
use bricks_world::creatures::{Habitat, Home};
use bricks_world::guard::Blow;
use bricks_world::noise::hash2;
use bricks_world::{Block, Item};

use crate::beasts::{BeastParts, Harm, Rig, state};
use crate::hotbar::Hotbar;
use crate::inventory::Bag;
use crate::player::{MainCamera, Mode, Player};
use crate::sound::Sounds;
use crate::testhook::SimClock;
use crate::world::Blocks;

const SETTLE_SECONDS: f32 = 1.5;
/// Never more than this at once.
const MOST: usize = 14;
/// Animals further away are forgotten; they come back with their land.
const FORGET: f32 = 85.0;
/// The others of a herd run too when they are this close.
const ALARM: f32 = 15.0;
/// Large and small ones are drawn with a ninth of the triangles from here on.
const COARSE: [f32; 2] = [20.0, 12.0];
/// Their voices are heard from here.
const EARSHOT: f32 = 32.0;
const HEART_SECONDS: f32 = 1.6;
const GROW_SECONDS: f32 = 0.5;
/// Ducks lie this deep in the water.
const DRAUGHT: f32 = 0.11;

/// An animal, and the square of land it belongs to.
#[derive(Component)]
pub struct Critter(pub Animal, pub Option<Home>);

/// How the body moves right now.
#[derive(Component)]
struct Gait {
    size: f32,
    age: f32,
    yaw: f32,
    /// Of the steps.
    phase: f32,
    /// 0 = stands, 1 = moves.
    walk: f32,
    /// 0 = strolls, 1 = runs.
    run: f32,
    graze: f32,
    /// Paws the ground.
    paw: f32,
    /// Turn of the head.
    look: f32,
    afloat: f32,
    /// Its own moment, so that not all do the same.
    own: f32,
}

/// Shines for a moment after a blow.
#[derive(Component)]
pub struct Hurt(pub f32);

/// Falls over and is gone; seconds since it was hit.
#[derive(Component)]
pub struct Killed(pub f32);

/// Every body fine and coarse.
#[derive(Resource)]
pub struct CritterParts(HashMap<Species, [Rig; 2]>, (Handle<Mesh>, Handle<StandardMaterial>));

/// Rises from an animal that was fed.
#[derive(Component)]
struct Heart {
    from: Vec3,
    age: f32,
}

impl CritterParts {
    pub fn spawn(
        &self,
        commands: &mut Commands,
        beasts: &BeastParts,
        animal: Animal,
        home: Option<Home>,
        r: f32,
    ) -> Entity {
        let gait = Gait {
            size: 0.93 + 0.14 * r,
            age: 0.0,
            yaw: animal.yaw,
            phase: 0.0,
            walk: 0.0,
            run: 0.0,
            graze: 0.0,
            paw: 0.0,
            look: 0.0,
            afloat: 0.0,
            own: r * 60.0,
        };
        let at = Transform::from_translation(animal.body.pos.into()).with_scale(Vec3::splat(0.01));
        let [rig, _] = &self.0[&animal.species];
        let root = commands.spawn((at, gait, Critter(animal, home))).id();
        rig.dress(commands, root, &beasts.skin);
        root
    }

    /// Hearts rise above an animal.
    pub fn hearts(&self, commands: &mut Commands, animal: &Animal) {
        let (mesh, material) = &self.1;
        for i in 0..5 {
            let turn = i as f32 * 2.4;
            let from = Vec3::from(animal.body.pos)
                + Vec3::new(turn.sin() * 0.3, 0.45 + 0.1 * i as f32, turn.cos() * 0.3);
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(from).with_scale(Vec3::ZERO),
                Heart { from, age: -0.15 * i as f32 },
                NotShadowCaster,
            ));
        }
    }
}

pub struct CrittersPlugin;

impl Plugin for CrittersPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(
            Update,
            (appear, live.after(crate::player::move_player), pose, shine, fall, rise).chain(),
        );
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut bindposes: ResMut<Assets<SkinnedMeshInverseBindposes>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    macro_rules! files {
        ($name:literal) => {
            [
                &include_bytes!(concat!("../creatures/", $name, ".bin"))[..],
                &include_bytes!(concat!("../creatures/", $name, "_far.bin"))[..],
            ]
        };
    }
    let rigs = Species::ALL.map(|s| {
        let files = match s {
            Species::Stag => files!("stag"),
            Species::Doe => files!("doe"),
            Species::Fawn => files!("fawn"),
            Species::Reindeer => files!("reindeer"),
            Species::Hare => files!("hare"),
            Species::SnowHare => files!("snow_hare"),
            Species::Fox => files!("fox"),
            Species::Fennec => files!("fennec"),
            Species::Hedgehog => files!("hedgehog"),
            Species::Squirrel => files!("squirrel"),
            Species::Duck => files!("duck"),
            Species::Penguin => files!("penguin"),
            Species::RedPanda => files!("red_panda"),
            Species::Peacock => files!("peacock"),
            Species::Sheep => files!("sheep"),
            Species::Bear => files!("bear"),
            Species::Owl => files!("owl"),
            Species::Ibex => files!("ibex"),
            Species::Turtle => files!("turtle"),
            Species::Flamingo => files!("flamingo"),
            Species::GauntHare => files!("gaunt_hare"),
            Species::GauntStag => files!("gaunt_stag"),
            Species::Boar => files!("mire_boar"),
        };
        (s, files.map(|file| Rig::new(file, &mut meshes, &mut bindposes)))
    });
    let outline = (0..40).map(|i| {
        let (s, c) = (i as f32 / 40.0 * TAU).sin_cos();
        let y = 0.8125 * c - 0.3125 * (2.0 * c * c - 1.0) - 0.125 * (4.0 * c * c * c - 3.0 * c);
        // Turns from the top to the right, a face to the viewer needs the other way.
        [-s * s * s * 0.09, y * 0.09, 0.0]
    });
    let points: Vec<[f32; 3]> = std::iter::once([0.0; 3]).chain(outline).collect();
    let mut heart = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    heart.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; points.len()]);
    heart.insert_attribute(Mesh::ATTRIBUTE_POSITION, points);
    heart.insert_indices(Indices::U16((0..40).flat_map(|i| [0, i + 1, (i + 1) % 40 + 1]).collect()));
    let heart = meshes.add(heart);
    let red = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.2, 0.3),
        emissive: LinearRgba::rgb(0.5, 0.05, 0.1),
        ..default()
    });
    commands.insert_resource(CritterParts(HashMap::from(rigs), (heart, red)));
}

/// Settles the land around the player, far enough away that nobody sees them come.
fn appear(
    mut commands: Commands,
    (parts, beasts): (Res<CritterParts>, Res<BeastParts>),
    clock: Res<SimClock>,
    blocks: Res<Blocks>,
    player: Res<Player>,
    critters: Query<(Entity, &Critter)>,
    mut land: Local<Habitat>,
    mut wait: Local<f32>,
    mut home: Local<Option<i32>>,
) {
    let world = &blocks.0;
    let number = world.generator.world;
    if home.replace(number).is_some_and(|before| before != number) {
        for (e, _) in &critters {
            commands.entity(e).despawn();
        }
        *land = Habitat::default();
        return;
    }
    let me = Vec3::from(player.body.pos);
    *wait += clock.dt;
    if *wait < SETTLE_SECONDS {
        return;
    }
    *wait = 0.0;
    let mut count = critters.iter().len();
    for (e, Critter(a, home)) in &critters {
        if me.distance(a.body.pos.into()) > FORGET {
            commands.entity(e).despawn();
            count -= 1;
            if let Some(home) = home {
                land.free(*home);
            }
        }
    }
    for home in land.due([me.x, me.z], clock.seconds, false) {
        let seed = world.generator.seed ^ clock.steps;
        let Home::Land(square, _) = home else { continue };
        let r = |salt: u64| hash2(seed ^ (salt << 32), square[0], square[1]);
        let [x, z] = Habitat::place(home, [r(1), r(2)]).map(|v| v.floor() as i32);
        if world.ruin_at([x as f32, z as f32]).is_some() {
            continue;
        }
        if world.block(x, world.generator.height(x, z) + 1, z).is_none() {
            // Not built yet.
            land.free(home);
            continue;
        }
        // Some of a herd may still be here.
        if critters.iter().any(|(_, c)| c.1 == Some(home)) {
            continue;
        }
        let (column, (land, biome)) = (world.generator.column(x, z), world.land(x, z));
        for (i, species) in group(land, biome, column.shore, [r(3), r(4), r(5)]).iter().enumerate() {
            let r = |salt: u64| r(10 * (i as u64 + 1) + salt);
            // The herd stands around the place.
            let (turn, far) = (r(1) * TAU, (i as f32).sqrt() * (1.2 + r(2)));
            let [x, z] = [x as f32 + turn.sin() * far, z as f32 + turn.cos() * far].map(|v| v.floor() as i32);
            let column = world.generator.column(x, z);
            let y = column.height.max(-1) + 1;
            let at = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
            let air = |y| world.block(x, y, z).is_some_and(|b| !b.is_solid());
            let natural = species.swims() || !air(y - 1);
            let built = world.parts().covers(at);
            if count >= MOST || species.swims() != (column.shore < 0.0) || !natural || built {
                continue;
            }
            if air(y) && air(y + 1) {
                let animal = Animal::new(*species, at, seed ^ hash_seed(square, i));
                parts.spawn(&mut commands, &beasts, animal, Some(home), r(3));
                count += 1;
            }
        }
    }
}

fn hash_seed([x, z]: [i32; 2], i: usize) -> u64 {
    ((x as u32 as u64) << 32 | z as u32 as u64).wrapping_mul(31) + i as u64
}

fn live(
    clock: Res<SimClock>,
    blocks: Res<Blocks>,
    (player, bag, hotbar): (Res<Player>, Res<Bag>, Res<Hotbar>),
    mut sounds: ResMut<Sounds>,
    mut harm: ResMut<Harm>,
    mut critters: Query<(Entity, &mut Critter)>,
    mut before: Local<Option<Vec3>>,
) {
    if clock.dt <= 0.0 {
        return;
    }
    let me = Vec3::from(player.body.pos);
    let speed = before.replace(me).map_or(0.0, |b| (me - b).with_y(0.0).length() / clock.dt);
    // Flying is only for testing. Faster than anything is a jump to another place.
    let someone = (player.mode != Mode::Fly).then_some(Someone {
        pos: me.to_array(),
        speed: if speed < 30.0 { speed } else { 0.0 },
        berries: hotbar.held(&bag) == Some(Item::Berries),
    });
    let parts = blocks.0.parts();
    let water = |x, y, z| blocks.0.block(x, y, z) == Some(Block::Water);
    let solid = |x, y, z| blocks.solid(x, y, z);
    let mut alarms = vec![];
    let places: Vec<_> = critters.iter().map(|(_, c)| (c.0.body.pos, c.0.species.size()[0])).collect();
    for (i, (e, mut critter)) in critters.iter_mut().enumerate() {
        let Critter(a, home) = &mut *critter;
        let others = places.iter().enumerate().filter(|(j, _)| *j != i);
        let push = others.map(|(_, &other)| Vec2::from(apart(places[i], other)));
        a.shove = push.sum::<Vec2>().to_array();
        let boxes = parts.boxes_near(a.body.pos, 3.0);
        let doing = a.doing;
        if a.step(clock.dt, someone, &water, &solid, &boxes) && home.is_some() {
            alarms.push((*home, Vec3::from(a.body.pos)));
        }
        if a.rams {
            harm.0.push((Blow { damage: TUSKS, from: a.body.pos, ranged: false }, e));
        }
        // A charge can be heard coming.
        if a.calls || a.doing != doing && matches!(a.doing, Doing::Paw | Doing::Charge) {
            let (sound, speed, volume) = a.species.voice();
            let near = (1.0 - me.distance(a.body.pos.into()) / EARSHOT).max(0.0);
            sounds.play_as(sound, volume * near * near, speed * (0.94 + 0.12 * a.yaw.sin().abs()));
        }
    }
    for (herd, at) in alarms {
        for (_, mut critter) in &mut critters {
            if critter.1 == herd && at.distance(critter.0.body.pos.into()) < ALARM {
                critter.0.scare();
            }
        }
    }
}

fn yes(b: bool) -> f32 {
    b as u8 as f32
}

fn shine(mut commands: Commands, clock: Res<SimClock>, mut hurt: Query<(Entity, &mut Hurt, &mut MeshTag)>) {
    for (e, mut hurt, mut tag) in &mut hurt {
        hurt.0 -= clock.dt / 0.18;
        tag.value = state(0.55 * hurt.0, 0.0, 0.0);
        if hurt.0 <= 0.0 {
            commands.entity(e).remove::<Hurt>();
        }
    }
}

/// Onto its side, then it dissolves.
fn fall(
    mut commands: Commands,
    clock: Res<SimClock>,
    mut killed: Query<(Entity, &mut Killed, &Gait, &mut Transform, &mut MeshTag), Without<Hurt>>,
) {
    for (e, mut killed, gait, mut tf, mut tag) in &mut killed {
        killed.0 += clock.dt;
        let t = killed.0;
        let over = (t / 0.45).min(1.0).powi(2);
        tf.rotation = Quat::from_euler(EulerRot::YZX, gait.yaw, 1.45 * over, 0.0);
        tag.value = state(0.0, (t - 1.2) / 0.9, 0.0);
        if t > 2.1 {
            commands.entity(e).despawn();
        }
    }
}

fn rise(
    mut commands: Commands,
    clock: Res<SimClock>,
    camera: Single<&GlobalTransform, With<MainCamera>>,
    mut hearts: Query<(Entity, &mut Heart, &mut Transform)>,
) {
    for (e, mut heart, mut tf) in &mut hearts {
        heart.age += clock.dt;
        let u = (heart.age / HEART_SECONDS).max(0.0);
        if u >= 1.0 {
            commands.entity(e).despawn();
        }
        tf.translation = heart.from + Vec3::new(0.06 * (u * 9.0).sin(), u * 0.9, 0.0);
        tf.rotation = camera.rotation();
        tf.scale = Vec3::splat((u * PI).sin().max(0.0).sqrt());
    }
}

/// Angle between -PI and PI.
fn round(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

fn pose(
    clock: Res<SimClock>,
    (parts, player): (Res<CritterParts>, Res<Player>),
    mut critters: Query<(&Critter, &mut Gait, &mut Transform, &mut Mesh3d, &SkinnedMesh)>,
    mut joints: Query<&mut Transform, Without<Critter>>,
) {
    let dt = clock.dt;
    for (Critter(a, _), mut g, mut tf, mut mesh, skin) in &mut critters {
        let small = a.species.size()[1] < 1.2;
        let far = Vec3::from(player.body.pos).distance(a.body.pos.into()) > COARSE[small as usize];
        mesh.set_if_neq(Mesh3d(parts.0[&a.species][far as usize].mesh.clone()));
        use Species::*;
        let ease = |speed: f32| 1.0 - (-dt * speed).exp();
        g.age += dt;
        let t = clock.seconds + g.own;
        let pace = a.body.vel[0].hypot(a.body.vel[2]);
        g.walk += (yes(pace > 0.1) - g.walk) * ease(8.0);
        g.run += (((pace - 1.5) / 3.0).clamp(0.0, 1.0) - g.run) * ease(6.0);
        g.graze += (yes(a.doing == Doing::Graze && a.watch.is_none()) - g.graze) * ease(3.0);
        g.paw += (yes(a.doing == Doing::Paw) - g.paw) * ease(9.0);
        g.afloat += (yes(a.afloat) - g.afloat) * ease(6.0);
        g.yaw +=
            round(a.yaw - g.yaw) * ease(if matches!(a.doing, Doing::Flee | Doing::Paw) { 9.0 } else { 3.5 });
        let look = match a.watch {
            Some(way) => round(way - g.yaw).clamp(-1.3, 1.3),
            // Now and then a look to the side.
            None => (t * 0.45).sin().powi(3) * 0.7 * (1.0 - g.graze) * (1.0 - g.walk),
        };
        g.look += (look - g.look) * ease(5.0);
        // Steps for every metre, longer ones when running.
        let steps = match a.species {
            Stag | Doe | Reindeer | GauntStag => 4.4,
            Boar => 6.5,
            Fawn => 6.5,
            Fox => 8.0,
            Fennec => 11.0,
            Hedgehog => 26.0,
            Hare | SnowHare | GauntHare | Squirrel => 9.0,
            Duck | Penguin | Owl => 20.0,
            RedPanda | Sheep => 9.0,
            Bear => 4.0,
            Ibex => 5.5,
            Turtle => 16.0,
            Peacock => 11.0,
            Flamingo => 5.0,
        };
        g.phase = (g.phase + dt * pace * steps / (1.0 + 1.3 * g.run)) % TAU;
        let ([up, lean, roll], turns) = joints_of(a.species, &g, t);
        tf.translation = Vec3::from(a.body.pos) + Vec3::Y * up * g.size;
        tf.rotation = Quat::from_euler(EulerRot::YZX, g.yaw, roll, lean);
        tf.scale = Vec3::splat(g.size * (g.age / GROW_SECONDS).clamp(0.01, 1.0));
        for (joint, rotation) in skin.joints.iter().zip(turns) {
            if let Ok(mut joint) = joints.get_mut(*joint) {
                joint.rotation = rotation;
            }
        }
    }
}

/// How the body is lifted, leans and rolls at the time `t`, and the turn of every joint.
fn joints_of(species: Species, g: &Gait, t: f32) -> ([f32; 3], [Quat; 12]) {
    use Species::*;
    let rx = Quat::from_rotation_x;
    let ry = Quat::from_rotation_y;
    let rz = Quat::from_rotation_z;
    let (p, walk, run) = (g.phase, g.walk, g.run);

    // +x lifts what points forward and swings forward what hangs down.
    let up;
    let (mut lean, mut roll) = (0.0, 0.0);
    // Front +x, -x, hind +x, -x; the same for the lower legs.
    let mut legs = [0.0; 4];
    let mut shins = [0.0; 4];
    let mut wings = 0.0;
    let mut tail = rz(0.15 * (t * 1.7).sin());
    let bow;
    match species {
        Hare | SnowHare | GauntHare | Squirrel => {
            // Hops: hind legs push together, front legs land first.
            up = p.sin().max(0.0) * (0.07 + 0.16 * run) * walk;
            lean = p.cos() * (0.12 + 0.16 * run) * walk;
            let reach = p.cos() * (0.45 + 0.35 * run) * walk;
            legs = [reach, reach * 0.85, -reach * 1.2, -reach * 1.2];
            bow = if species == Squirrel { 0.12 } else { 0.4 };
            if species == Squirrel {
                // Nibbles at its nut.
                let nibble = 0.05 * (t * 17.0).sin() * (1.0 - walk) * yes((t * 0.6).sin() > 0.0);
                legs[0] = nibble;
                legs[1] = nibble;
                lean -= 0.2 * run;
                tail = rx(0.12 * (t * 1.9).sin() + 0.2 * run);
            }
        }
        Duck | Penguin | Owl | Peacock | Flamingo => {
            let dry = 1.0 - g.afloat;
            roll = if species == Flamingo { 0.03 } else { 0.13 } * p.sin() * walk * dry;
            up = 0.012 * (t * 1.8).sin() * g.afloat - DRAUGHT * g.afloat;
            legs = [0.0, 0.0, 0.4 * p.sin() * walk * dry, -0.4 * p.sin() * walk * dry];
            let flap = (t * 0.37).sin().max(0.93) - 0.93;
            wings = if species == Penguin {
                0.25 * walk + 0.1 * (t * 1.3).sin().max(0.0) + flap * 9.0 * (0.6 + 0.4 * (t * 16.0).sin())
            } else {
                run * (0.5 + 0.4 * (t * 22.0).sin())
            };
            bow = match species {
                Penguin => 0.35,
                Owl => 0.2,
                Flamingo => 2.1,
                Peacock => 1.5,
                _ => 0.9,
            };
            if species == Peacock {
                // The train is too large to wag, it only trembles.
                tail = rz(0.012 * (t * 9.0).sin() * (t * 0.5).sin().max(0.0));
            }
        }
        _ => {
            // Walks with crossed legs, gallops with pairs.
            let swing = (0.42 + 0.3 * run) * walk;
            let phases = [0.0, PI, PI + 0.6, 0.6];
            let pairs = [0.0, 0.5, PI, PI + 0.5];
            for i in 0..4 {
                let q = p + phases[i] + round(pairs[i] - phases[i]) * run;
                legs[i] = q.sin() * swing;
                let lift = q.cos().max(0.0) * (0.6 + 0.5 * run) * walk;
                shins[i] = if i < 2 { -lift } else { lift * 0.6 };
            }
            let k = if matches!(species, Stag | Doe | Reindeer | GauntStag | Ibex) { 1.0 } else { 0.5 };
            up = k * (0.015 * (p * 2.0).cos() * walk + 0.1 * p.sin().max(0.0) * run);
            lean = 0.1 * p.cos() * run - 0.08 * k * g.graze;
            legs[0] += g.paw * 0.55 * (t * 13.0).sin();
            bow = match species {
                Fox | Fennec | Boar => 0.6,
                Hedgehog => 0.12,
                RedPanda => 0.5,
                Turtle => 0.15,
                Bear | Sheep => 0.8,
                _ => 2.0,
            };
            if matches!(species, Fox | Fennec) {
                tail = ry(0.25 * (t * 1.4).sin()) * rx(0.25 * run);
            }
        }
    }
    // Bites off something, then chews.
    let bow = g.graze * (bow + 0.05 * (t * 5.0).sin() * (t * 0.7).sin().max(0.0))
        + 0.3 * run * yes(bow > 1.0)
        + 0.45 * g.paw;
    let turns = [
        rx(0.012 * (t * 2.1).sin()),
        ry(g.look * 0.35) * rx(-bow + 0.02 * (t * 1.3).sin()),
        ry(g.look * 0.65) * rx(bow * 0.25 - lean),
        rx(legs[0]) * rz(wings),
        rx(legs[1]) * rz(-wings),
        rx(legs[2]),
        rx(legs[3]),
        rx(shins[0]),
        rx(shins[1]),
        rx(shins[2]),
        rx(shins[3]),
        tail,
    ];
    ([up, lean, roll], turns)
}
