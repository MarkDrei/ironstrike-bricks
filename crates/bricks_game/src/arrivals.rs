//! How the travellers come to the fire for the first time: Marla drifts in on a plank, Bolko walks out of the wood with too
//! much luggage, Nimm only watches from the dark until there is light enough or somebody stays calm. The ways are in
//! `bricks_world::arrival`; who comes when is decided in `guests.rs`.

use std::collections::VecDeque;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bricks_world::Block;
use bricks_world::arrival::{GRUMBLES, LOST};
use bricks_world::residents::Who;

use crate::console::Console;
use crate::guests::{BENCH, Evening};
use crate::guide::veil;
use crate::player::{MainCamera, Player};
use crate::quests::Tale;
use crate::residents::{Bodies, Neighbour, Stop};
use crate::shapes::{self, Wood};
use crate::testhook::SimClock;
use crate::voice::Voice;
use crate::world::Blocks;

/// The ways are looked for this far around the fire.
const REACH: u32 = 40;
const DRIFT_SPEED: f32 = 1.9;
/// Nimm disappears when somebody comes this close, and comes out after this many calm seconds or with these torches.
const SHY: f32 = 8.0;
const CALM: f32 = 12.0;
const TORCHES: usize = 2;
/// The eyes are seen for so long at least.
const LOOK: f32 = 4.0;

#[derive(Resource, Default)]
pub struct Arrivals {
    /// The way of the plank and how far it is; it stays where it ends.
    path: Vec<Vec2>,
    pub at: f32,
    /// The state of the world where no way for the plank was found.
    tried: Option<u64>,
    /// Where Nimm hides, for how long, and how long it has been calm.
    pub eyes: Option<([i32; 3], f32, f32)>,
}

#[derive(Component)]
struct Raft;
#[derive(Component)]
struct Pack;
#[derive(Component)]
struct Eyes;

pub struct ArrivalsPlugin;

impl Plugin for ArrivalsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Arrivals>().add_systems(Startup, spawn).add_systems(
            Update,
            (arrive, drift, watch, speak, carry)
                .chain()
                .after(crate::guests::evening)
                .after(crate::residents::stroll),
        );
    }
}

fn spawn(
    mut commands: Commands,
    wood: Res<Wood>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let hidden = || (Transform::default(), Visibility::Hidden);
    commands.spawn((Mesh3d(meshes.add(shapes::raft())), MeshMaterial3d(wood.0.clone()), hidden(), Raft));
    commands.spawn((Mesh3d(meshes.add(shapes::pack())), MeshMaterial3d(wood.0.clone()), hidden(), Pack));
    let eye = meshes.add(veil(6, 17, |r, a| {
        let (sin, cos) = (a * std::f32::consts::TAU).sin_cos();
        let bright = if r < 0.55 { 1.0 } else { ((1.0 - r) / 0.45).powi(2) };
        (Vec3::new(0.12 * r * cos, 0.16 * r * sin, 0.0), bright)
    }));
    let glow = materials.add(StandardMaterial {
        base_color: Color::linear_rgb(0.9, 6.0, 5.4),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        cull_mode: None,
        ..default()
    });
    commands.spawn((hidden(), Eyes)).with_children(|both| {
        for x in [-0.15, 0.15] {
            let look = (Mesh3d(eye.clone()), MeshMaterial3d(glow.clone()), NotShadowCaster);
            both.spawn((look, Transform::from_xyz(x, 0.0, 0.0)));
        }
    });
}

fn middle([x, y, z]: [i32; 3]) -> Vec3 {
    Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5)
}

fn stops(trail: &[[i32; 3]]) -> VecDeque<Stop> {
    trail.iter().map(|c| Stop { at: middle(*c), rest: 0.0, say: None }).collect()
}

/// Somebody new is expected at the fire: begin.
fn arrive(
    mut commands: Commands,
    blocks: Res<Blocks>,
    bodies: Res<Bodies>,
    player: Res<Player>,
    mut now: ResMut<Evening>,
    mut all: ResMut<Arrivals>,
    mut tale: ResMut<Tale>,
) {
    let world = &blocks.0;
    // After loading a game the plank lies where it was left.
    let left = tale.story.arrived & Who::Marla.bit() != 0 && all.path.is_empty() && now.is_near;
    if left && all.tried != Some(world.changes) {
        all.tried = Some(world.changes);
        if let Some(&seat) = now.place.seats.first() {
            let ways = world.ways(now.place.front(seat), REACH);
            let path = ways.drift(world).map_or(vec![], |(p, _)| p);
            all.path = path.into_iter().map(Vec2::from).collect();
            all.at = all.path.len() as f32;
        }
    }
    let Some((who, seat)) = now.expected else {
        all.eyes = None;
        return;
    };
    if who == Who::Nimm && all.eyes.is_some() {
        return;
    }
    let ways = world.ways(now.place.front(seat), REACH);
    let place = now.seat(&bodies, who, seat);
    let mut body = Neighbour::new(who, [0; 3], None, Some(place));
    match who {
        Who::Marla => {
            if let Some((path, bank)) = ways.drift(world) {
                all.path = path.into_iter().map(Vec2::from).collect();
                all.at = 0.0;
                body.trail = stops(&ways.trail(bank));
                body.ride = Some(ride(&all, bodies.hip(who)));
            }
        }
        Who::Bolko => {
            if let Some(from) = ways.inland(world) {
                let trail = ways.trail(from);
                let (turn, back) = (trail.len() / 2, trail.len() / 2 - (trail.len() / 2).min(4));
                let mut way = stops(&trail[..turn]);
                let mut returns: VecDeque<_> = stops(&trail[back..turn]).into_iter().rev().collect();
                if let Some(last) = way.back_mut() {
                    (last.rest, last.say) = (2.5, Some(LOST[0]));
                }
                if let Some(last) = returns.back_mut() {
                    (last.rest, last.say) = (1.5, Some(LOST[1]));
                }
                way.append(&mut returns);
                way.append(&mut stops(&trail[back..]));
                body.trail = way;
            }
        }
        Who::Nimm => {
            let hideouts = ways.hideouts(world);
            let me = Vec3::from(player.body.pos);
            // Not next to the player, but in front of him if possible.
            let ahead = Vec3::new(-player.yaw.sin(), 0.0, -player.yaw.cos());
            let best = hideouts.into_iter().max_by(|a, b| {
                let worth = |c: &[i32; 3]| {
                    let to = middle(*c) - me;
                    (to.length() > SHY + 3.0) as i32 as f32 * 3.0 + to.normalize_or_zero().dot(ahead)
                };
                worth(a).total_cmp(&worth(b))
            });
            if let Some(cell) = best {
                all.eyes = Some((cell, 0.0, 0.0));
                return;
            }
        }
        // Never comes to this fire.
        Who::Lumm | Who::Fenn | Who::Ilk | Who::Mirror | Who::Iron => {}
        Who::Korbin | Who::Hunter | Who::Smuggler | Who::Pirate => {}
    }
    now.expected = None;
    tale.story.arrived |= who.bit();
    bodies.spawn(&mut commands, body);
}

/// Where somebody sits on the plank, and the direction.
fn ride(all: &Arrivals, hip: f32) -> (Vec3, f32) {
    let last = all.path.len().saturating_sub(1);
    let i = (all.at as usize).min(last.saturating_sub(1));
    let (a, b) = (all.path[i], all.path[(i + 1).min(last)]);
    let at = a.lerp(b, (all.at - i as f32).clamp(0.0, 1.0));
    let way = if a == b { Vec2::Y } else { b - a };
    (Vec3::new(at.x, 0.21 - hip, at.y), (-way.x).atan2(-way.y))
}

fn drift(
    clock: Res<SimClock>,
    blocks: Res<Blocks>,
    bodies: Res<Bodies>,
    player: Res<Player>,
    mut all: ResMut<Arrivals>,
    mut console: ResMut<Console>,
    mut voice: ResMut<Voice>,
    mut present: Query<&mut Neighbour>,
    raft: Single<(&mut Transform, &mut Visibility), With<Raft>>,
) {
    let (mut tf, mut visible) = raft.into_inner();
    let shown = !all.path.is_empty() && blocks.0.generator.world == 0;
    visible.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    if !shown {
        return;
    }
    let end = (all.path.len() - 1) as f32;
    let hip = bodies.hip(Who::Marla);
    let before = all.at / end.max(1.0);
    let rides = all.at < end;
    if rides {
        all.at = (all.at + DRIFT_SPEED * clock.dt).min(end);
    }
    let (at, yaw) = ride(&all, hip);
    let me = Vec3::from(player.body.pos);
    for mut n in present.iter_mut().filter(|n| n.ride.is_some()) {
        n.ride = (all.at < end).then_some((at, yaw));
        let now = all.at / end.max(1.0);
        for (when, words) in GRUMBLES {
            if before < when && when <= now && me.distance(at) < 45.0 {
                console.say(format!("Marla: „{words}“"));
                voice.say_words(words);
            }
        }
    }
    // It rocks on the water, and leans on the sand at the end.
    let t = clock.seconds;
    let rock = if all.at < end { (t * 1.7).sin() * 0.05 } else { 0.06 };
    *tf = Transform::from_xyz(at.x, 0.03 + if all.at < end { (t * 2.1).sin() * 0.02 } else { 0.04 }, at.z)
        .with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(rock));
}

/// Nimm in the dark.
fn watch(
    mut commands: Commands,
    clock: Res<SimClock>,
    blocks: Res<Blocks>,
    bodies: Res<Bodies>,
    player: Res<Player>,
    camera: Single<&GlobalTransform, With<MainCamera>>,
    mut now: ResMut<Evening>,
    mut all: ResMut<Arrivals>,
    mut tale: ResMut<Tale>,
    eyes: Single<(&mut Transform, &mut Visibility), With<Eyes>>,
    // Torches at the fire, and the state of the world when they were counted.
    mut torches: Local<(u64, usize)>,
) {
    let (mut tf, mut visible) = eyes.into_inner();
    let Some((cell, age, calm)) = all.eyes else {
        visible.set_if_neq(Visibility::Hidden);
        return;
    };
    let me = Vec3::from(player.body.pos);
    let at = middle(cell) + Vec3::Y * 1.12;
    if me.distance(at) < SHY {
        // Another hideout, away from here.
        all.eyes = None;
        visible.set_if_neq(Visibility::Hidden);
        return;
    }
    let world = &blocks.0;
    let fire @ [x, y, z] = now.place.fire;
    if torches.0 != world.changes {
        let cells = (0..13 * 13 * 5).map(|i| [x + i % 13 - 6, y + i / 169 - 1, z + i / 13 % 13 - 6]);
        *torches =
            (world.changes, cells.filter(|[x, y, z]| world.block(*x, *y, *z) == Some(Block::Torch)).count());
    }
    let still = Vec3::from(player.body.vel).length() < 0.3 && me.distance(middle(fire)) < 25.0;
    let calm = if still { calm + clock.dt } else { 0.0 };
    let age = age + clock.dt;
    all.eyes = Some((cell, age, calm));
    if let Some((who, seat)) = now.expected
        && age > LOOK
        && (calm > CALM || torches.1 >= TORCHES)
    {
        let ways = world.ways(now.place.front(seat), REACH);
        let mut body = Neighbour::new(who, [0; 3], None, Some(now.seat(&bodies, who, seat)));
        body.trail = stops(&ways.trail(cell));
        bodies.spawn(&mut commands, body);
        (now.expected, all.eyes) = (None, None);
        tale.story.arrived |= who.bit();
    }
    visible.set_if_neq(Visibility::Inherited);
    // Opens slowly, blinks now and then.
    let blink = if (clock.seconds * 0.31).fract() < 0.04 { 0.08 } else { 1.0 };
    let to = camera.translation() - at;
    *tf = Transform::from_translation(at)
        .with_rotation(Quat::from_rotation_y(to.x.atan2(to.z)))
        .with_scale(Vec3::new(1.0, blink * (age * 1.5).min(1.0), 1.0) * (0.8 + to.length() * 0.03));
}

fn speak(
    player: Res<Player>,
    mut console: ResMut<Console>,
    mut voice: ResMut<Voice>,
    mut present: Query<(&mut Neighbour, &Transform)>,
) {
    for (mut n, tf) in present.iter_mut().filter(|(n, _)| n.said.is_some()) {
        if let Some(words) = n.said.take()
            && tf.translation.distance(player.body.pos.into()) < 45.0
        {
            console.say(format!("{}: „{words}“", n.who.person().name));
            voice.say_words(words);
        }
    }
}

/// Bolko's luggage: on his back, behind the bench, or in a corner of his home.
fn carry(
    bodies: Res<Bodies>,
    present: Query<(&Neighbour, &Transform), Without<Pack>>,
    pack: Single<(&mut Transform, &mut Visibility), With<Pack>>,
) {
    let (mut tf, mut visible) = pack.into_inner();
    let place = present.iter().find(|(n, _)| n.who == Who::Bolko).and_then(|(n, at)| {
        if let Some((seat, yaw)) = n.seat {
            let turn = Quat::from_rotation_y(yaw);
            if !n.sits() {
                let sway = Quat::from_rotation_z((n.phase * 0.5).sin() * 0.06 * n.walk);
                return Some(*at * Transform::from_xyz(0.0, 0.62, 0.3).with_rotation(sway));
            }
            let ground = seat + Vec3::Y * (bodies.hip(n.who) - BENCH);
            return Some(Transform::from_translation(ground + turn * Vec3::Z * 0.95).with_rotation(turn));
        }
        let place = n.place.as_ref()?;
        // Where the fewest ways lead through.
        let (cell, (floor, _)) = place
            .floor
            .iter()
            .filter(|(c, _)| Some(**c) != place.entry)
            .min_by_key(|(c, (_, ways))| (ways.len(), **c))?;
        Some(Transform::from_translation(middle(*cell).with_y(*floor)))
    });
    visible.set_if_neq(if place.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some(place) = place {
        tf.set_if_neq(place);
    }
}
