//! Creatures of the worlds below home: when they appear, how they move and look, and what happens
//! when the player dies. Their behaviour is in `bricks_world::creatures`, fighting in `mining.rs`.

use std::collections::HashMap;
use std::f32::consts::PI;

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::{Indices, MeshTag, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bricks_world::Skill;
use bricks_world::combat::{ATTACKERS, Missile, Move, Shot, pack};
use bricks_world::creatures::{Around, Creature, Habitat, Home, Kind, awake, density, is_strong, pick};
use bricks_world::guard::{Blow, Caught};
use bricks_world::noise::hash2;
use bricks_world::physics::raycast;
use bricks_world::sound::{Sound, Stuff};
use bricks_world::story::{Goal, Quest};

pub mod moves;
pub mod shots;

use self::shots::{Looks, Shake};
use crate::console::Console;
use crate::fire::Flicker;
use crate::guard::Parry;
use crate::inventory::Bag;
use crate::needs::Condition;
use crate::player::Mode;
use crate::quests::Tale;
use crate::residents::Residents;
use crate::sky::{DayTime, sun_direction};
use crate::sound::Sounds;
use crate::testhook::SimClock;
use crate::voice::Voice;
use crate::world::{Blocks, Travel};
use crate::wreck::{is_shadowed, shadow};

/// The land around the player is looked at this often.
const SETTLE_SECONDS: f32 = 1.5;
/// Never more than this at once.
const MOST: usize = 12;
/// Creatures further away are forgotten; they come back with their land.
const FORGET: f32 = 80.0;
const LIGHT_REACH: f32 = 9.0;
const FADE_SECONDS: f32 = 0.8;
const FLASH_SECONDS: f32 = 0.2;
const CHIP_SECONDS: f32 = 0.6;

/// A creature, and the square of land it belongs to.
#[derive(Component)]
pub struct Beast(pub Creature, pub Option<Home>);

/// How the body moves right now.
#[derive(Component, Default)]
pub struct Motion {
    /// 1 right after a hit, fades fast.
    pub flash: f32,
    yaw: f32,
    /// Of the steps.
    phase: f32,
    /// 0 = stands, 1 = walks at full speed.
    walk: f32,
    air: f32,
    /// The last attack and its moment, how much of it is seen, and how far the claws are up.
    act: Option<(Move, f32)>,
    mix: f32,
    guard: f32,
    /// Dazed by a parry.
    dazed: f32,
}

/// Which land had its creatures already.
#[derive(Resource, Default)]
pub struct Land(pub Habitat);

/// Gone by day: dissolves.
#[derive(Component)]
pub struct Fading(pub f32);

/// Beaten so many seconds ago: breaks down.
#[derive(Component)]
pub struct Falling(pub Creature, pub f32);

/// Hits at the player in this step, and by whom.
#[derive(Resource, Default)]
pub struct Harm(pub Vec<(Blow, Entity)>);

/// A splinter that flies off after a hit.
#[derive(Component)]
struct Chip {
    speed: Vec3,
    age: f32,
}

/// Skin with the colours of the vertices (`beasts.wesl`).
#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct Skin {}

impl MaterialExtension for Skin {
    fn vertex_shader() -> ShaderRef {
        "embedded://bricks_game/beasts.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://bricks_game/beasts.wesl".into()
    }
}

pub type SkinMaterial = ExtendedMaterial<StandardMaterial, Skin>;

/// A body with joints, from a file made by `cargo run --release -p bricks_world --example creatures`.
pub struct Rig {
    pub mesh: Handle<Mesh>,
    /// Parent and place of every joint.
    joints: Vec<(Option<usize>, Vec3)>,
    bindposes: Handle<SkinnedMeshInverseBindposes>,
}

impl Rig {
    pub fn new(
        file: &[u8],
        meshes: &mut Assets<Mesh>,
        bindposes: &mut Assets<SkinnedMeshInverseBindposes>,
    ) -> Self {
        let (mesh, joints) = read(file);
        let inverse: Vec<Mat4> = joints.iter().map(|&(_, at)| Mat4::from_translation(-at)).collect();
        Self { mesh: meshes.add(mesh), joints, bindposes: bindposes.add(inverse) }
    }

    /// Height of the joint of a leg.
    pub fn hip(&self) -> f32 {
        self.joints[5].1.y
    }

    /// Gives an entity this body and returns its joints.
    pub fn dress(&self, commands: &mut Commands, root: Entity, skin: &Handle<SkinMaterial>) -> Vec<Entity> {
        let mut joints: Vec<Entity> = vec![];
        for &(parent, at) in &self.joints {
            let (above, origin) = parent.map_or((root, Vec3::ZERO), |p| (joints[p], self.joints[p].1));
            joints.push(commands.spawn((Transform::from_translation(at - origin), ChildOf(above))).id());
        }
        commands.entity(root).insert((
            Mesh3d(self.mesh.clone()),
            MeshMaterial3d(skin.clone()),
            MeshTag::default(),
            SkinnedMesh { inverse_bindposes: self.bindposes.clone(), joints: joints.clone() },
        ));
        joints
    }
}

struct Model {
    rig: Rig,
    chips: Handle<StandardMaterial>,
}

#[derive(Resource)]
pub struct BeastParts {
    models: HashMap<(Kind, bool), Model>,
    pub skin: Handle<SkinMaterial>,
    chip: Handle<Mesh>,
}

impl BeastParts {
    /// Guards have no stronger version.
    fn model(&self, c: &Creature) -> &Model {
        self.models.get(&(c.kind, c.strong)).unwrap_or(&self.models[&(c.kind, false)])
    }

    pub fn spawn(&self, commands: &mut Commands, creature: Creature, home: Option<Home>) {
        let model = self.model(&creature);
        let strong = creature.strong;
        let root = commands
            .spawn((
                Transform::from_translation(creature.body.pos.into()),
                Motion { yaw: creature.yaw, ..default() },
                Beast(creature, home),
            ))
            .id();
        if strong {
            commands.spawn((
                PointLight {
                    color: Color::srgb(0.35, 0.95, 1.0),
                    intensity: 45_000.0,
                    range: 8.0,
                    radius: 0.2,
                    ..default()
                },
                Transform::from_xyz(0.0, 1.0, -0.9),
                ChildOf(root),
            ));
        }
        model.rig.dress(commands, root, &self.skin);
    }

    /// The body of a shade for something that only looks like one.
    pub fn phantom(&self, commands: &mut Commands, root: Entity) {
        self.models[&(Kind::Shade, false)].rig.dress(commands, root, &self.skin);
    }

    /// Splinters fly away from a hit.
    pub fn burst(&self, commands: &mut Commands, creature: &Creature, at: Vec3, count: usize) {
        let material = &self.model(creature).chips;
        for i in 0..count as i32 {
            let r = |salt: u64| hash2(salt, i, (at.x * 977.0) as i32 ^ (at.z * 991.0) as i32) - 0.5;
            commands.spawn((
                Mesh3d(self.chip.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(at + Vec3::new(r(1), r(2), r(3)) * 0.3)
                    .with_rotation(Quat::from_euler(EulerRot::XYZ, r(4) * 6.0, r(5) * 6.0, 0.0))
                    .with_scale(Vec3::splat(1.0 + r(6))),
                Chip { speed: Vec3::new(r(7) * 6.0, 2.5 + r(8) * 4.0, r(9) * 6.0), age: 0.0 },
                NotShadowCaster,
            ));
        }
    }
}

pub struct BeastsPlugin;

impl Plugin for BeastsPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "beasts.wesl");
        app.init_resource::<Land>()
            .init_resource::<Harm>()
            .add_plugins((MaterialPlugin::<SkinMaterial>::default(), shots::ShotsPlugin))
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (appear, live.after(crate::player::move_player), suffer, pose, fall, fade, fly).chain(),
            );
    }
}

fn read(file: &[u8]) -> (Mesh, Vec<(Option<usize>, Vec3)>) {
    let word = |i: usize| [file[i], file[i + 1], file[i + 2], file[i + 3]];
    let [points, corners, bones] = [0, 4, 8].map(|i| u32::from_le_bytes(word(i)) as usize);
    let joints = (0..bones).map(|b| {
        let [parent, x, y, z] = [0, 4, 8, 12].map(|i| f32::from_le_bytes(word(12 + b * 16 + i)));
        ((parent >= 0.0).then_some(parent as usize), Vec3::new(x, y, z))
    });
    let (skin, triangles) = file[12 + bones * 16..].split_at(points * 20);
    let short = |b: &[u8]| i16::from_le_bytes([b[0], b[1]]) as f32 / 8192.0;
    let part = |b: u8| b as f32 / 255.0;
    let square = |b: u8| part(b) * part(b);
    let all = || skin.as_chunks::<20>().0.iter();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    let positions: Vec<_> = all().map(|v| [short(v), short(&v[2..]), short(&v[4..])]).collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    let normals: Vec<_> = all().map(|v| [v[6], v[7], v[8]].map(|b| b as i8 as f32 / 127.0)).collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    let colors: Vec<_> = all().map(|v| [square(v[9]), square(v[10]), square(v[11]), part(v[15])]).collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    let light: Vec<_> = all().map(|v| [square(v[12]) * 6.0, part(v[13])]).collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, light);
    let open: Vec<_> = all().map(|v| [part(v[14]), part(v[16]) * 3.0]).collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, open);
    // The third one has no weight: it is the kind of surface for `beasts.wesl`.
    let moved: Vec<_> = all().map(|v| [v[17] as u16 & 31, v[18] as u16, v[17] as u16 >> 5, 0]).collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(moved));
    let weights: Vec<_> = all().map(|v| [part(v[19]), 1.0 - part(v[19]), 0.0, 0.0]).collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights);
    let indices = triangles.as_chunks::<2>().0.iter().map(|&b| u16::from_le_bytes(b));
    mesh.insert_indices(Indices::U16(indices.take(corners).collect()));
    (mesh, joints.collect())
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut bindposes: ResMut<Assets<SkinnedMeshInverseBindposes>>,
    mut skins: ResMut<Assets<SkinMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    macro_rules! file {
        ($name:literal) => {
            &include_bytes!(concat!("../creatures/", $name, ".bin"))[..]
        };
    }
    let dust = LinearRgba::BLACK;
    let cyan = LinearRgba::rgb(0.2, 2.2, 2.8);
    let files = [
        (Kind::Toad, false, file!("toad_a"), Color::srgb(0.35, 0.36, 0.2), dust),
        (Kind::Crawler, false, file!("crawler_a"), Color::srgb(0.32, 0.23, 0.16), dust),
        (Kind::Crab, false, file!("crab_a"), Color::srgb(0.72, 0.67, 0.54), dust),
        (Kind::Shade, false, file!("shade_a"), Color::srgb(0.16, 0.14, 0.21), dust),
        (Kind::Golem, false, file!("golem_a"), Color::srgb(0.42, 0.4, 0.41), dust),
        (Kind::Hooded, false, file!("hooded"), Color::srgb(0.2, 0.32, 0.32), dust),
        (Kind::Spirit, false, file!("river_spirit"), Color::srgb(0.3, 0.55, 0.5), dust),
        (Kind::Toad, true, file!("toad_c"), Color::BLACK, cyan),
        (Kind::Crawler, true, file!("crawler_c"), Color::BLACK, LinearRgba::rgb(0.2, 2.6, 1.9)),
        (Kind::Crab, true, file!("crab_c"), Color::BLACK, cyan),
        (Kind::Shade, true, file!("shade_c"), Color::BLACK, LinearRgba::rgb(0.2, 2.6, 2.1)),
        (Kind::Golem, true, file!("golem_c"), Color::BLACK, cyan),
    ];
    let models = files.into_iter().map(|(kind, strong, file, base_color, emissive)| {
        let rig = Rig::new(file, &mut meshes, &mut bindposes);
        let chips = materials.add(StandardMaterial { base_color, emissive, ..default() });
        ((kind, strong), Model { rig, chips })
    });
    commands.insert_resource(BeastParts {
        models: models.collect(),
        skin: skins.add(SkinMaterial::default()),
        chip: meshes.add(Cuboid::from_length(0.07)),
    });
}

/// Whether a visible fire or torch shines here.
fn lit(at: Vec3, lights: &Query<(&GlobalTransform, &InheritedVisibility), With<Flicker>>) -> bool {
    lights.iter().any(|(tf, visible)| visible.get() && tf.translation().distance(at) < LIGHT_REACH)
}

/// Settles the land around the player, far enough away that nobody notices the player at once.
fn appear(
    mut commands: Commands,
    parts: Res<BeastParts>,
    clock: Res<SimClock>,
    day: Res<DayTime>,
    blocks: Res<Blocks>,
    player: Res<crate::player::Player>,
    tale: Res<Tale>,
    residents: Res<Residents>,
    mut land: ResMut<Land>,
    beasts: Query<(Entity, &Beast)>,
    lights: Query<(&GlobalTransform, &InheritedVisibility), With<Flicker>>,
    mut wait: Local<f32>,
    mut home: Local<Option<i32>>,
) {
    let world = &blocks.0;
    let number = world.generator.world;
    // Nobody follows into another world.
    if home.replace(number).is_some_and(|before| before != number) {
        for (e, _) in &beasts {
            commands.entity(e).despawn();
        }
        *land = Land::default();
        return;
    }
    let me = Vec3::from(player.body.pos);
    let night = sun_direction(day.hours).y < 0.0;
    let shadow = shadow(&tale, &residents, number);
    // Those who guard old buildings are there by day too, those at a piece of Marla's ship only at night.
    let guards = || world.ruins.iter().flat_map(|r| r.guards.iter().copied());
    for (e, Beast(c, home)) in &beasts {
        let guard = matches!(home, Some(Home::Post(post)) if guards().any(|(p, _)| p == *post));
        if me.distance(c.body.pos.into()) > FORGET {
            commands.entity(e).despawn();
            if let Some(home) = home {
                land.0.free(*home);
            }
        } else if matches!(home, Some(Home::Land(..))) && !awake(number, c.kind, night)
            || matches!(home, Some(Home::Post(_))) && !guard && !night
            || !guard && home.is_some() && is_shadowed(shadow, c.body.pos.into())
            || world.peace.depth([c.body.pos[0], c.body.pos[2]]) > 0.0
        {
            // By day, or a sky tree was planted here.
            commands.entity(e).remove::<Beast>().insert((Fading(0.0), NotShadowCaster));
        }
    }
    *wait += clock.dt;
    if *wait < SETTLE_SECONDS || number >= 0 || player.mode == Mode::Fly {
        return;
    }
    *wait = 0.0;
    let mut count = beasts.iter().len();
    let wreck = |q: &&Quest| night && matches!(q.goal, Goal::Find(_)) && !q.done && q.world == number;
    let wreck = tale.quests.iter().find(wreck).and_then(|q| q.place);
    let watch = wreck.into_iter().flat_map(|[x, z]| {
        [[7, 3], [-7, -2]].map(|[dx, dz]| {
            let (x, z) = (x.floor() as i32 + dx, z.floor() as i32 + dz);
            ([x, world.generator.height(x, z) + 1, z], Kind::Shade)
        })
    });
    for (post, kind) in guards().chain(watch) {
        let [x, y, z] = post;
        let at = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
        if world.block(x, y, z).is_none_or(|b| b.is_solid())
            || post[1] < 0
            || world.peace.depth([at[0], at[2]]) > -3.0
            || beasts.iter().any(|(_, b)| b.1 == Some(Home::Post(post)))
            || !land.0.post_due(post, [me.x, me.z], clock.seconds)
        {
            continue;
        }
        let creature = Creature::new(kind, false, at, number, clock.steps ^ count as u64);
        parts.spawn(&mut commands, creature, Some(Home::Post(post)));
        count += 1;
    }
    if !night && number == -1 {
        return;
    }
    for home in land.0.due([me.x, me.z], clock.seconds, night) {
        let Home::Land([i, j], dark) = home else { continue };
        let r = |salt: u64| hash2(world.generator.seed ^ salt, i * 7919 + j, clock.steps as i32);
        let [x, z] = Habitat::place(home, [r(1), r(2)]).map(|v| v.floor() as i32);
        let column = world.generator.column(x, z);
        let y = column.height + 1;
        let Some(ground) = world.block(x, y, z) else {
            // Not built yet.
            land.0.free(home);
            continue;
        };
        let at = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
        let free = !ground.is_solid() && world.block(x, y + 1, z).is_some_and(|b| !b.is_solid());
        let peaceful = world.peace.depth([at.x, at.z]) > -3.0;
        let settled = beasts.iter().any(|(_, b)| b.1 == Some(home));
        if y < 0
            || !free
            || settled
            || world.ruin_at([at.x, at.z]).is_some()
            || peaceful
            || is_shadowed(shadow, at)
            || count >= MOST
            || r(3) > density(number)
            || lit(at, &lights)
        {
            continue;
        }
        if let Some(kind) = pick(number, night && dark, column.biome, column.shore, r(4)) {
            let strong = is_strong(number, r(5));
            for i in 0..pack(number, kind, r(6)) as i32 {
                // The others stand beside the first one, where there is room.
                let (x, z) = (x + [0, 2, -1][i as usize], z + [0, 1, 2][i as usize]);
                let y = world.generator.height(x, z) + 1;
                let room = [y, y + 1].iter().all(|&y| world.block(x, y, z).is_some_and(|b| !b.is_solid()));
                if i > 0 && (!room || y < 0 || count >= MOST) {
                    continue;
                }
                let at = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
                let creature = Creature::new(kind, strong, at, number, clock.steps ^ count as u64);
                parts.spawn(&mut commands, creature, Some(home));
                count += 1;
            }
        }
    }
}

/// Whether neither blocks nor buildings are between two points.
fn clear(blocks: &Blocks, from: [f32; 3], to: [f32; 3]) -> bool {
    let way = Vec3::from(to) - Vec3::from(from);
    let (dir, far) = (way.normalize_or_zero().to_array(), way.length());
    raycast(from, dir, far, |x, y, z| blocks.solid(x, y, z)).is_none()
        && blocks.0.parts().hit(from, dir, far).is_none()
}

fn loudness(far: f32) -> f32 {
    (1.0 - far / 18.0).max(0.0)
}

fn live(
    mut commands: Commands,
    clock: Res<SimClock>,
    mut beasts: Query<(Entity, &mut Beast, &SkinnedMesh)>,
    lights: Query<(&GlobalTransform, &InheritedVisibility), With<Flicker>>,
    looks: Res<Looks>,
    blocks: Res<Blocks>,
    player: Res<crate::player::Player>,
    mut harm: ResMut<Harm>,
    mut shake: ResMut<Shake>,
    mut sounds: ResMut<Sounds>,
) {
    if clock.dt <= 0.0 {
        return;
    }
    // Flying is only for testing: nobody hunts then. Around sky trees everyone is safe.
    let me = player.body.pos;
    let safe = blocks.0.peace.depth([me[0], me[2]]) > 0.0;
    let prey = (player.mode != Mode::Fly && !safe).then_some(me);
    let mut busy = beasts.iter().filter(|(_, b, _)| b.0.attack.is_some()).count();
    for (e, mut beast, skin) in &mut beasts {
        let c = &mut beast.0;
        let [x, y, z] = c.body.pos;
        let depth = blocks.water_depth([x, y + 0.5, z]);
        let stood = c.body.on_ground;
        let before = c.attack.map(|(m, _)| m);
        let parts = blocks.0.parts();
        let done = c.step(
            clock.dt,
            &Around {
                prey,
                lit: lit(c.body.pos.into(), &lights),
                turn: busy < ATTACKERS,
                water_depth: if depth > 0.0 { depth + 0.5 } else { 0.0 },
                // The land around sky trees is closed to them.
                solid: &|x, y, z| {
                    blocks.solid(x, y, z) || blocks.0.peace.depth([x, z].map(|v| v as f32 + 0.5)) > -1.0
                },
                boxes: &parts.boxes_near(c.body.pos, 3.0),
                clear: &|from, to| clear(&blocks, from, to),
            },
        );
        if done.damage > 0.0 {
            harm.0.push((Blow { damage: done.damage, from: c.body.pos, ranged: false }, e));
        }
        let volume = loudness(Vec3::from(c.body.pos).distance(me.into()));
        if let (None, Some((m, _))) = (before, c.attack) {
            busy += 1;
            looks.ready(&mut commands, m, e, &skin.joints);
            // Its begin can be heard, also from behind.
            let warning = match m {
                Move::Strike => None,
                Move::Slam => Some((Sound::Step(Stuff::Stone), 0.5)),
                Move::Hurl => Some((Sound::Break(Stuff::Stone), 0.45)),
                Move::Leap => Some((Sound::Break(Stuff::Wood), 1.8)),
                Move::Pincers => Some((Sound::Tick, 0.7)),
                Move::Ambush => Some((Sound::Break(Stuff::Snow), 0.5)),
                Move::Spit => Some((Sound::Croak, 0.7)),
                Move::Cast => Some((Sound::Glass, 0.6)),
            };
            if let Some((sound, speed)) = warning {
                sounds.play_as(sound, volume, speed);
            }
        }
        if let Some(shot) = done.shot {
            looks.throw(&mut commands, shot, e, false);
            sounds.play_as(Sound::Swish, volume, 0.7);
        }
        if let Some(at) = done.thud {
            let slam = c.kind == Kind::Golem;
            let force = if slam { 1.0 } else { 0.4 };
            looks.dust(&mut commands, at.into(), force);
            if slam {
                looks.wave(&mut commands, at.into(), Move::Slam.script().reach);
            }
            shake.0 += force * volume;
            sounds.play_as(Sound::Break(Stuff::Stone), force * volume, 0.5);
        }
        if c.kind == Kind::Toad && stood && c.body.vel[1] > 3.0 {
            sounds.play_as(Sound::Hop, volume, 1.0);
        }
    }
}

/// The player takes the hits of this step, as far as sword and shield let them through.
fn suffer(
    mut commands: Commands,
    mut harm: ResMut<Harm>,
    mut parry: ResMut<Parry>,
    mut beasts: Query<&mut Beast>,
    looks: Res<Looks>,
    mut shake: ResMut<Shake>,
    mut bag: ResMut<Bag>,
    mut condition: ResMut<Condition>,
    mut console: ResMut<Console>,
    mut sounds: ResMut<Sounds>,
    mut voice: ResMut<Voice>,
    mut travel: Travel,
) {
    let (me, yaw) = (travel.player.body.pos, travel.player.yaw);
    for (blow, by) in std::mem::take(&mut harm.0) {
        let taken = parry.guard.take(&blow, me, yaw, parry.cover);
        if taken.caught != Caught::No {
            parry.caught(taken.caught);
            condition.stamina.spend(taken.breath, bag.skills.factor(Skill::Fighting));
            let shield = parry.cover.is_some_and(|c| c.shield);
            let ahead = Quat::from_rotation_y(yaw) * Vec3::new(0.0, 0.0, -1.2);
            let at = Vec3::from(me) + Vec3::Y * 1.45 + ahead;
            if taken.caught == Caught::Moment {
                bag.practise(Skill::Fighting, blow.damage / 4.0, &mut console);
                looks.sparks(&mut commands, at);
                shake.0 += 0.8;
                sounds.play_as(Sound::ShipBell, 0.5, 2.6);
                sounds.play(Sound::Blow);
                if let Ok(mut beast) = beasts.get_mut(by) {
                    if !blow.ranged {
                        beast.0.stun(me);
                    } else if shield && Move::of(beast.0.kind).1 == Some(Move::Cast) {
                        // Light flies back to where it came from.
                        let back = Shot::new(Missile::Bolt, at.into(), beast.0.body.pos, blow.damage * 2.5);
                        looks.throw(&mut commands, back, by, true);
                    }
                }
            } else {
                shake.0 += 0.35;
                sounds.play_as(Sound::Break(if shield { Stuff::Wood } else { Stuff::Stone }), 0.8, 1.5);
            }
        }
        if taken.damage > 0.0 && condition.needs.hit(taken.damage) {
            // Dying only ends a bad dream; what was carried stays in the world of the dream.
            condition.needs.wake();
            condition.eyelids = 1.0;
            travel.go_home();
            sounds.play(Sound::Dream);
            console.say("Du schreckst hoch. Es war nur ein böser Traum ...".into());
            voice.say("traum");
            break;
        }
    }
}

/// 0..1..0: rising until `top`, falling until `end`.
fn peak(t: f32, start: f32, top: f32, end: f32) -> f32 {
    let u = if t < top { (t - start) / (top - start) } else { (end - t) / (end - top) }.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// For `beasts.wesl`: bright after a hit, dissolved, turned to mist.
pub fn state(flash: f32, gone: f32, faded: f32) -> u32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u32;
    byte(flash) + (byte(gone) << 8) + (byte(faded) << 16)
}

fn set_joints<F: bevy::ecs::query::QueryFilter>(
    joints: &mut Query<&mut Transform, F>,
    skin: &SkinnedMesh,
    turn: &[Quat],
    puff: Option<(usize, f32)>,
) {
    for (i, (joint, rotation)) in skin.joints.iter().zip(turn).enumerate() {
        if let Ok(mut joint) = joints.get_mut(*joint) {
            joint.rotation = *rotation;
            joint.scale = Vec3::splat(puff.filter(|p| p.0 == i).map_or(1.0, |p| p.1));
        }
    }
}

/// The beaten break down, each in its own way, and are gone.
fn fall(
    mut commands: Commands,
    clock: Res<SimClock>,
    blocks: Res<Blocks>,
    looks: Res<Looks>,
    player: Res<crate::player::Player>,
    mut shake: ResMut<Shake>,
    mut sounds: ResMut<Sounds>,
    mut falling: Query<(Entity, &mut Falling, &Motion, &mut MeshTag, &mut Transform, &SkinnedMesh)>,
    mut joints: Query<&mut Transform, Without<Falling>>,
) {
    if clock.dt <= 0.0 {
        return;
    }
    for (e, mut f, m, mut tag, mut tf, skin) in &mut falling {
        let Falling(c, since) = &mut *f;
        let before = *since;
        *since += clock.dt;
        let Some(p) = moves::defeat(c.kind, *since) else {
            commands.entity(e).despawn();
            continue;
        };
        // One that was hit in the air still comes down.
        let boxes = blocks.0.parts().boxes_near(c.body.pos, 3.0);
        c.body.step_among(default(), clock.dt, &|x, y, z| blocks.solid(x, y, z), &boxes);
        let (at, way) = (Vec3::from(c.body.pos), Quat::from_rotation_y(m.yaw));
        // Out of the pose in which it was hit.
        let mix = (*since / 0.15).min(1.0);
        let place = at + Vec3::Y * p.up + way * Vec3::NEG_Z * p.ahead;
        tf.translation = tf.translation.lerp(place, mix);
        let turned = Quat::from_rotation_x(p.lean) * Quat::from_rotation_z(p.roll);
        tf.rotation = tf.rotation.slerp(way * turned, mix);
        tf.scale = tf.scale.lerp(p.size.unwrap_or(Vec3::ONE), mix);
        tag.value = state(0.55 * (1.0 - *since / FLASH_SECONDS), p.gone, p.faded);
        set_joints(&mut joints, skin, &p.joints, None);
        let (lands, force) = moves::drop_down(c.kind);
        if before < lands && *since >= lands {
            let volume = loudness(at.distance(player.body.pos.into()));
            looks.dust(&mut commands, at + way * Vec3::NEG_Z * force, force);
            shake.0 += force * volume;
            sounds.play_as(Sound::Step(Stuff::Stone), volume, 0.6);
        }
    }
}

fn pose(
    clock: Res<SimClock>,
    mut beasts: Query<(&Beast, &mut Motion, &mut MeshTag, &mut Transform, &SkinnedMesh)>,
    mut joints: Query<&mut Transform, Without<Beast>>,
) {
    let dt = clock.dt;
    for (Beast(c, _), mut m, mut tag, mut tf, skin) in &mut beasts {
        let t = clock.seconds + c.body.pos[1].fract() + c.max_life;
        let ease = |speed: f32| 1.0 - (-dt * speed).exp();
        let pace = c.body.vel[0].hypot(c.body.vel[2]);
        m.walk += ((pace / 1.5).min(1.0) - m.walk) * ease(8.0);
        m.air += ((!c.body.on_ground) as u8 as f32 - m.air) * ease(14.0);
        m.phase += dt * pace * if c.kind == Kind::Golem { 2.6 } else { 5.0 };
        m.flash = (m.flash - dt / FLASH_SECONDS).max(0.0);
        m.guard += (c.guards as u8 as f32 - m.guard) * ease(9.0);
        m.dazed +=
            ((c.stunned > 0.0) as u8 as f32 - m.dazed) * ease(if c.stunned > 0.0 { 20.0 } else { 6.0 });
        // An attack begins and ends softly, also when a hit breaks it off.
        let special = c.attack.filter(|(what, _)| *what != Move::Strike);
        m.act = special.or(m.act);
        m.mix += (special.is_some() as u8 as f32 - m.mix) * ease(14.0);
        if m.mix < 0.01 && special.is_none() {
            m.act = None;
        }
        if tf.translation.xz().distance(Vec3::from(c.body.pos).xz()) > 1.4 {
            // Came out of the mist somewhere else.
            m.yaw = c.yaw;
        }
        // The shorter way round.
        m.yaw += ((c.yaw - m.yaw + PI).rem_euclid(2.0 * PI) - PI) * ease(8.0);

        let hit = Move::Strike.script().lands[0];
        let since = c.attack.filter(|(what, _)| *what == Move::Strike).map_or(9.0, |(_, t)| t);
        let raise = peak(since, 0.0, hit * 0.75, hit);
        let slam = peak(since, hit * 0.75, hit, hit + 0.4);
        let hurt = c.stagger * 1.5;
        let (step, walk, air) = (m.phase, m.walk, m.air);
        let (swing, breath) = (step.sin() * walk, (t * 1.9).sin());
        let rx = Quat::from_rotation_x;
        let ry = Quat::from_rotation_y;
        let rz = Quat::from_rotation_z;
        // +x lifts what points forward and swings forward what hangs down.
        let mut lean = hurt * 0.5;
        let mut up = 0.0;
        let turn: Vec<Quat> = match c.kind {
            Kind::Golem => {
                up = (step * 2.0).cos().abs() * 0.05 * walk;
                let arm = |s: f32| rx(s * swing * 0.4 + 2.3 * raise + 0.6 * slam) * rz(s * 0.03 * breath);
                let fore = |s: f32| rx(0.12 + 0.15 * walk * s * step.sin() + 0.5 * raise);
                let leg = |s: f32| rx(-s * swing * 0.5);
                let foot = |s: f32| rx(-(s * step.cos()).max(0.0) * 0.6 * walk);
                vec![
                    rx(0.18 * raise - 0.3 * slam) * rz(swing * 0.06),
                    rx(0.05 * breath - 0.2 * slam) * ry((t * 0.6).sin() * 0.2 * (1.0 - walk)),
                    arm(1.0),
                    arm(-1.0),
                    fore(1.0),
                    fore(-1.0),
                    leg(1.0),
                    leg(-1.0),
                    foot(1.0),
                    foot(-1.0),
                ]
            }
            // Legs, chest with arms and staff, head.
            Kind::Hooded | Kind::Spirit => {
                let floats = c.kind == Kind::Spirit;
                up = if floats { 0.06 * (t * 1.6).sin() } else { 0.03 * (step * 2.0).sin().abs() * walk };
                lean -= 0.1 * walk;
                vec![
                    rz(0.05 * swing) * rx(0.08 * walk * (step * 2.0).sin()),
                    rx(0.45 * raise - 0.7 * slam + 0.02 * breath)
                        * ry(0.35 * raise - 0.45 * slam + 0.06 * swing),
                    rx(0.25 * slam - 0.2 * raise) * ry(0.25 * (t * 0.7).sin() * (1.0 - walk)),
                ]
            }
            Kind::Shade => {
                up = 0.1 + 0.07 * (t * 2.3).sin();
                lean -= 0.12 * walk;
                let arm = |s: f32| {
                    rx(0.07 * (t * 1.3 + s).sin() + 0.95 * raise - 0.45 * slam) * rz(s * 0.25 * raise)
                };
                let fore = |s: f32| rx(0.1 * (t * 1.7 + s * 2.0).sin() + 0.4 * raise);
                vec![
                    rz(0.03 * (t * 1.1).sin()),
                    rx(0.05 * breath - 0.15 * slam) * rz(0.09 * (t * 0.8).sin()),
                    arm(1.0),
                    arm(-1.0),
                    fore(1.0),
                    fore(-1.0),
                    rx(-0.22 * walk + 0.06 * (t * 1.7).sin()) * rz(0.05 * (t * 1.4).cos()),
                    rx(-0.25 * walk + 0.11 * (t * 1.7 - 0.9).sin()) * rz(0.09 * (t * 1.4 - 0.9).cos()),
                ]
            }
            Kind::Toad => {
                // Nose up while rising, down while falling.
                lean += air * (c.body.vel[1] * 0.07).clamp(-0.35, 0.35) + 0.2 * raise - 0.15 * slam;
                let croak = (t * 5.0).sin().max(0.0) * 0.06 * (1.0 - air);
                let front = rx(0.7 * air + 0.3 * raise);
                let (thigh, foot) = (rx(-0.9 * air), rx(-0.8 * air));
                let head = rx(0.5 * raise + 0.02 * breath);
                vec![Quat::IDENTITY, head, rx(-0.4 * raise - croak), front, front, thigh, thigh, foot, foot]
            }
            Kind::Crawler | Kind::Crab => {
                up = 0.02 * breath + 0.02 * (step * 2.0).sin() * walk;
                let crab = c.kind == Kind::Crab;
                let mut turn = vec![Quat::IDENTITY];
                if crab {
                    // Both claws go up and snap together.
                    turn.extend(
                        [1.0, -1.0]
                            .map(|s| rx(0.75 * m.guard + 0.06 * (t * 2.1 + s).sin()) * ry(s * 0.5 * m.guard)),
                    );
                } else {
                    lean += 0.3 * raise - 0.2 * slam;
                }
                // Three legs are always on the ground.
                let legs = (0..6).map(|i| {
                    let (row, s) = (i / 2, 1.0 - 2.0 * (i % 2) as f32);
                    let phase = step + ((row + i % 2) % 2) as f32 * PI;
                    let mut lift =
                        phase.cos().max(0.0) * 0.4 * walk + 0.02 * (t * 1.3 + i as f32 * 2.0).sin();
                    if !crab && row == 0 {
                        lift += 0.8 * raise - 0.2 * slam;
                    }
                    (s * phase.sin() * 0.3 * walk, s * (lift + 0.2 * air))
                });
                turn.extend(legs.clone().map(|(way, lift)| ry(way) * rz(lift)));
                turn.extend(legs.map(|(_, lift)| rz(-lift * 0.5)));
                turn
            }
        };
        tf.translation = Vec3::from(c.body.pos) + Vec3::Y * up;
        // Lunges at the player when it strikes.
        tf.translation += ry(m.yaw) * Vec3::NEG_Z * (0.35 * slam - 0.12 * raise);
        tf.rotation = ry(m.yaw) * rx(lean);
        // A hit squeezes the body for a moment.
        tf.scale = Vec3::new(1.0 + hurt * 0.2, 1.0 - hurt * 0.25, 1.0 + hurt * 0.2);
        let mut turn = turn;
        let (mut faded, mut puff) = (0.0, None);
        if let Some((what, since)) = m.act {
            let p = moves::attack(what, since);
            let mix = m.mix;
            tf.translation += (Vec3::Y * p.up + ry(m.yaw) * Vec3::NEG_Z * p.ahead) * mix;
            tf.rotation = tf.rotation.slerp(ry(m.yaw + p.turn) * rx(p.lean) * rz(p.roll), mix);
            tf.scale *= Vec3::ONE.lerp(p.size.unwrap_or(Vec3::ONE), mix);
            for (rest, goal) in turn.iter_mut().zip(p.joints) {
                *rest = rest.slerp(goal, mix);
            }
            faded = p.faded * mix;
            puff = p.puff.map(|(i, size)| (i, 1.0 + (size - 1.0) * mix));
        }
        if m.dazed > 0.01 {
            // Reels with hanging or outstretched arms.
            let (dazed, reel) = (m.dazed, (clock.seconds * 7.0).sin());
            tf.rotation *= rx(0.22 * dazed) * rz(0.1 * reel * dazed);
            let arms: &[usize] = match c.kind {
                Kind::Golem | Kind::Shade => &[2, 3],
                Kind::Crab => &[1, 2],
                _ => &[],
            };
            for (i, s) in arms.iter().zip([1.0, -1.0]) {
                let wide = rx(1.1 + 0.25 * s + 0.1 * reel) * rz(s * 0.6);
                turn[*i] = turn[*i].slerp(wide, dazed);
            }
        }
        tag.set_if_neq(MeshTag::new(state(m.flash * 0.55, 0.0, faded)));
        set_joints(&mut joints, skin, &turn, puff);
    }
}

fn fade(
    mut commands: Commands,
    clock: Res<SimClock>,
    mut fading: Query<(Entity, &mut Fading, &mut MeshTag)>,
) {
    for (e, mut f, mut tag) in &mut fading {
        f.0 += clock.dt;
        if f.0 >= FADE_SECONDS {
            commands.entity(e).despawn();
        }
        tag.value = state(0.0, f.0 / FADE_SECONDS, 0.0);
    }
}

fn fly(mut commands: Commands, clock: Res<SimClock>, mut chips: Query<(Entity, &mut Chip, &mut Transform)>) {
    for (e, mut chip, mut tf) in &mut chips {
        chip.age += clock.dt;
        if chip.age >= CHIP_SECONDS {
            commands.entity(e).despawn();
        }
        chip.speed.y -= 14.0 * clock.dt;
        tf.translation += chip.speed * clock.dt;
        tf.scale *= 1.0 - 2.0 * clock.dt;
    }
}
