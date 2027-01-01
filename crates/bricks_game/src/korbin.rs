//! Korbin Moos at home in the woods (`bricks_world::korbin`): his house and its door, the signs that lead there, the hares that know
//! the last carrots. His mirror image in the same place below (`bricks_world::hunt`). Also oven and grill, made like the house.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use bricks_world::animals::{Animal, Species};
use bricks_world::hunt;
use bricks_world::korbin::{SIGNS, hares, signs, stands};
use bricks_world::residents::Who;
use bricks_world::ruins::Site;
use bricks_world::story::Deed;

use crate::beasts::{BeastParts, Rig};
use crate::console::Console;
use crate::critters::{Critter, CritterParts};
use crate::gfx::Graphics;
use crate::guests::Evening;
use crate::player::{Mode, Player};
use crate::quests::Tale;
use crate::residents::{Bodies, Chat, Neighbour, stroll};
use crate::shapes::{DARK_WOOD, Shape, WOOD, Wood};
use crate::testhook::SimClock;
use crate::world::Blocks;

/// He is there when the player is this close, and calls through the door from here.
const NEAR: f32 = 60.0;
const CALLS: f32 = 4.0;
/// A sign is read from here.
const READ: f32 = 3.5;
/// The hares come when the player is this close.
const HARES: f32 = 50.0;
/// The file of the house holds it at half its size.
const HOUSE_SCALE: f32 = 2.0;
/// Hinge of the door, from the middle of the house.
const HINGE: Vec3 = Vec3::new(-0.6, 0.0, -0.85);

/// A large model of its own, drawn finely up to this far away if the options say so.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Prop {
    House,
    Door,
    Oven,
    DarkHouse,
    Grill,
    /// Of Knut Ballast, above and below (`knut.rs`).
    Ship,
    FullShip,
}

impl Prop {
    fn fine(self) -> f32 {
        if matches!(self, Prop::Oven | Prop::Grill) { 12.0 } else { 35.0 }
    }
}

#[derive(Resource)]
struct Props([[Rig; 2]; 7]);

/// Belongs to this world and is only seen there.
#[derive(Component)]
struct Den(i32);

pub struct KorbinPlugin;

impl Plugin for KorbinPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(Update, (build, (live, live_below).after(stroll), read, lead, props));
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut bindposes: ResMut<Assets<SkinnedMeshInverseBindposes>>,
) {
    macro_rules! files {
        ($name:literal) => {
            [
                &include_bytes!(concat!("../creatures/", $name, ".bin"))[..],
                &include_bytes!(concat!("../creatures/", $name, "_far.bin"))[..],
            ]
        };
    }
    let files = [
        files!("korbin_hut"),
        files!("korbin_door"),
        files!("oven"),
        files!("korbin_hut_dark"),
        files!("grill"),
        files!("knut_ship"),
        files!("knut_ship_dark"),
    ];
    commands.insert_resource(Props(files.map(|f| f.map(|f| Rig::new(f, &mut meshes, &mut bindposes)))));
}

/// Gives new ones their body, and every one as many triangles as its distance asks for.
fn props(
    mut commands: Commands,
    props: Res<Props>,
    beasts: Res<BeastParts>,
    gfx: Res<Graphics>,
    player: Res<Player>,
    new: Query<(Entity, &Prop), Without<Mesh3d>>,
    mut all: Query<(&Prop, &GlobalTransform, &mut Mesh3d)>,
) {
    for (e, prop) in &new {
        props.0[*prop as usize][1].dress(&mut commands, e, &beasts.skin);
    }
    for (prop, tf, mut mesh) in &mut all {
        let near = tf.translation().distance(player.body.pos.into()) < prop.fine();
        let rig = &props.0[*prop as usize][!(near && gfx.fine_models()) as usize];
        mesh.set_if_neq(Mesh3d(rig.mesh.clone()));
    }
}

/// Puts up house, ship and signs on every visit of the home world, and the other house and ship below.
fn build(
    mut commands: Commands,
    blocks: Res<Blocks>,
    gfx: Res<Graphics>,
    player: Res<Player>,
    wood: Res<Wood>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut old: Query<(Entity, &Den, &Transform, &mut Visibility)>,
) {
    let g = &blocks.0.generator;
    for (e, ..) in old.iter().filter(|(_, den, ..)| den.0 != g.world) {
        commands.entity(e).despawn();
    }
    let sites = match g.world {
        0 => [(Site::Keel, Prop::Ship), (Site::Den, Prop::House)],
        -1 => [(Site::Hoard, Prop::FullShip), (Site::Burrow, Prop::DarkHouse)],
        _ => return,
    };
    // Not in the air over land that is not there yet.
    let sight = (gfx.view_chunks() * 32) as f32 - 16.0;
    for (_, _, tf, mut visible) in &mut old {
        let seen = tf.translation.distance(player.body.pos.into()) < sight;
        visible.set_if_neq(if seen { Visibility::Inherited } else { Visibility::Hidden });
    }
    if old.iter().any(|(_, den, ..)| den.0 == g.world) {
        return;
    }
    let [_, at] = sites.map(|(site, prop)| {
        let at = Vec3::from(site.place(g.seed).map(|v| v as f32)) + Vec3::new(0.5, 1.0, 0.5);
        let large = Transform::from_translation(at).with_scale(Vec3::splat(HOUSE_SCALE));
        commands.spawn((prop, Den(g.world), large, Visibility::Hidden));
        at
    });
    if g.world != 0 {
        return;
    }
    commands.spawn((Prop::Door, Den(0), Transform::from_translation(at + HINGE), Visibility::Hidden));
    let places = signs(g.seed).map(|c| Vec3::from(c.map(|v| v as f32)) + Vec3::new(0.5, 0.0, 0.5));
    let mesh = meshes.add(sign().outward().build());
    for (i, place) in places.into_iter().enumerate() {
        // Turned to where the player comes from.
        let [sx, sz] = g.start().map(|v| v as f32);
        let from = if i == 0 { Vec3::new(sx, place.y, sz) } else { places[i - 1] } - place;
        let turn = Quat::from_rotation_y((-from.x).atan2(-from.z));
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(wood.0.clone()),
            Transform::from_translation(place).with_rotation(turn),
            Visibility::Hidden,
            Den(0),
        ));
    }
}

/// He is behind the door until there is a new tree, then in front of it; at the party he sits at the fire.
fn live(
    mut commands: Commands,
    clock: Res<SimClock>,
    blocks: Res<Blocks>,
    bodies: Res<Bodies>,
    tale: Res<Tale>,
    evening: Res<Evening>,
    player: Res<Player>,
    mut chat: ResMut<Chat>,
    mut cursor: Single<&mut bevy::window::CursorOptions, With<bevy::window::PrimaryWindow>>,
    mut present: Query<(Entity, &mut Neighbour, &mut Visibility)>,
    mut doors: Query<(&Prop, &mut Transform)>,
) {
    let g = &blocks.0.generator;
    let (me, open) = (Vec3::from(player.body.pos), tale.story.has(Deed::Rake));
    let place = Vec3::from(stands(g.seed, open));
    let there = g.world == 0 && place.distance(me) < NEAR && !evening.sitting.contains(&Who::Korbin);
    let he = present.iter_mut().find(|(_, n, _)| n.who == Who::Korbin && n.post.is_some());
    match he {
        Some((e, ..)) if !there => commands.entity(e).despawn(),
        Some((_, mut n, mut visible)) => {
            if n.post != Some(place) {
                n.post = Some(place);
            }
            if !open {
                visible.set_if_neq(Visibility::Hidden);
            }
        }
        None if there => {
            let mut body = Neighbour::new(Who::Korbin, [0; 3], None, None);
            body.post = Some(place);
            bodies.spawn(&mut commands, body);
        }
        None => {}
    }
    // The first words are his.
    let knows = tale.story.met & Who::Korbin.bit() != 0;
    if there && !knows && player.mode == Mode::Walk && place.distance(me) < CALLS && chat.with.is_none() {
        chat.greet(Who::Korbin, &mut cursor);
    }
    for (_, mut tf) in doors.iter_mut().filter(|(p, _)| **p == Prop::Door) {
        let goal = Quat::from_rotation_y(if open { FRAC_PI_2 * 1.15 } else { 0.0 });
        if tf.rotation.angle_between(goal) > 0.001 {
            tf.rotation = tf.rotation.slerp(goal, (clock.dt * 3.0).min(1.0));
        }
    }
}

/// The one below sits in front of his barred door once Bolko's mirror image can be found; until then there is a note.
fn live_below(
    mut commands: Commands,
    (blocks, bodies): (Res<Blocks>, Res<Bodies>),
    (tale, player): (Res<Tale>, Res<Player>),
    mut chat: ResMut<Chat>,
    mut console: ResMut<Console>,
    mut cursor: Single<&mut bevy::window::CursorOptions, With<bevy::window::PrimaryWindow>>,
    present: Query<(Entity, &Neighbour)>,
    mut read: Local<bool>,
) {
    let g = &blocks.0.generator;
    let place = Vec3::from(hunt::stands(g.seed));
    let far = if g.world == Site::Burrow.world() { place.distance(player.body.pos.into()) } else { f32::MAX };
    let here = tale.story.has_iron();
    let he = present.iter().find(|(_, n)| n.who == Who::Hunter);
    match he {
        Some((e, _)) if far > NEAR => commands.entity(e).despawn(),
        None if far < NEAR && here => {
            let mut body = Neighbour::new(Who::Hunter, [0; 3], None, None);
            body.post = Some(place);
            bodies.spawn(&mut commands, body);
        }
        _ => {}
    }
    let close = far < CALLS && player.mode == Mode::Walk;
    if close && !here && !*read {
        console.say(format!("An der Tür hängt ein Zettel: „{}“", hunt::NOTE));
    }
    *read = close;
    if close && here && tale.story.met & Who::Hunter.bit() == 0 && chat.with.is_none() {
        chat.greet(Who::Hunter, &mut cursor);
    }
}

/// The words on a sign, every time the player comes to it.
fn read(
    blocks: Res<Blocks>,
    player: Res<Player>,
    mut tale: ResMut<Tale>,
    mut console: ResMut<Console>,
    mut at: Local<Option<usize>>,
) {
    let g = &blocks.0.generator;
    if g.world != 0 || player.mode == Mode::Fly {
        return;
    }
    let me = Vec3::from(player.body.pos);
    let near = signs(g.seed)
        .iter()
        .position(|c| (Vec3::from(c.map(|v| v as f32)) + Vec3::new(0.5, 0.0, 0.5)).distance(me) < READ);
    if *at == near {
        return;
    }
    *at = near;
    if let Some(i) = near {
        console.say(format!("Auf dem Schild steht: „{}“", SIGNS[i]));
        if tale.story.signs <= i {
            tale.story.signs = i + 1;
        }
    }
}

/// Three hares wait for somebody who follows them slowly.
fn lead(
    mut commands: Commands,
    blocks: Res<Blocks>,
    (parts, beasts): (Res<CritterParts>, Res<BeastParts>),
    tale: Res<Tale>,
    player: Res<Player>,
    critters: Query<(), With<Critter>>,
    mut mine: Local<Vec<Entity>>,
) {
    let (world, story) = (&blocks.0, &tale.story);
    if world.generator.world != Site::Carrots.world()
        || !story.has(Deed::Grain)
        || story.has(Deed::Carrots)
        || mine.iter().any(|e| critters.contains(*e))
    {
        return;
    }
    let [x, _, z] = hares(world.generator.seed);
    let me = Vec3::from(player.body.pos);
    if Vec2::new(me.x - x as f32, me.z - z as f32).length() > HARES {
        return;
    }
    let [gx, _, gz] = Site::Carrots.place(world.generator.seed).map(|v| v as f32 + 0.5);
    mine.clear();
    for i in 0..3 {
        let a = i as f32 * TAU / 3.0;
        let [x, z] = [x as f32 + 0.5 + 2.0 * a.sin(), z as f32 + 0.5 + 2.0 * a.cos()];
        let y = world.generator.height(x.floor() as i32, z.floor() as i32) + 1;
        if world.block(x.floor() as i32, y, z.floor() as i32).is_none_or(|b| b.is_solid()) {
            continue;
        }
        let mut hare = Animal::new(Species::Hare, [x, y as f32, z], i + 77);
        hare.leads = Some([gx + a.sin(), gz + a.cos()]);
        mine.push(parts.spawn(&mut commands, &beasts, hare, None, i as f32 / 3.0));
    }
}

/// A board on a post, with an apple and lines nobody can read from afar. The front is to -z.
fn sign() -> Shape {
    let mut s = Shape::at_level(1);
    s.color = DARK_WOOD;
    s.tube(&[(Vec3::Y * -0.2, 0.06), (Vec3::new(0.02, 1.35, 0.0), 0.05)]);
    for (i, (y, turn, wide)) in [(1.16, 0.05, 1.0), (0.9, -0.03, 0.92)].into_iter().enumerate() {
        s.color = if i == 0 { WOOD } else { Color::srgb(0.68, 0.48, 0.3) };
        s.place = Transform::from_xyz(0.0, y, -0.08).with_rotation(Quat::from_rotation_z(turn));
        s.rounded_box(Vec3::ZERO, Vec3::new(wide, 0.25, 0.05), 0.015);
        s.grain = false;
        s.color = Color::srgb(0.95, 0.9, 0.78);
        for (x, long) in [(0.24, 0.3), (-0.1, 0.24), (-0.34, 0.14)] {
            if i == 0 || x < 0.2 {
                s.rounded_box(
                    Vec3::new(x - 0.02, 0.03 * (x * 40.0).sin(), -0.03),
                    Vec3::new(long, 0.035, 0.012),
                    0.005,
                );
            }
        }
        if i == 1 {
            s.color = Color::srgb(0.82, 0.16, 0.14);
            s.blob(Vec3::new(0.28, -0.01, -0.03), 0.075, [6, 9], 0.0);
            s.color = Color::srgb(0.35, 0.6, 0.25);
            s.rounded_box(Vec3::new(0.25, 0.08, -0.035), Vec3::new(0.07, 0.03, 0.02), 0.008);
        }
        s.grain = true;
    }
    s.place = Transform::IDENTITY;
    s
}
