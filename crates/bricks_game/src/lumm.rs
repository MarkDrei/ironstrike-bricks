//! Lumm in the mine of world -2 (`bricks_world::ruins`): knocks behind the rubble, follows the player out as long as there
//! is light, then waits at the fire outside for a home. Also the rails, the wagon and the signs on boulders.

use bevy::prelude::*;
use bricks_world::Block;
use bricks_world::residents::Who;
use bricks_world::ruins::Sign;
use bricks_world::sound::{Sound, Stuff};
use bricks_world::story::{Deed, RESCUE};
use std::collections::VecDeque;

use crate::console::Console;
use crate::fire::Flicker;
use crate::guests::Evening;
use crate::player::Player;
use crate::quests::Tale;
use crate::residents::{Bodies, Neighbour, Residents};
use crate::shapes::{self, Wood};
use crate::sound::Sounds;
use crate::testhook::SimClock;
use crate::world::Blocks;

/// The knocking is heard from this far away, and Lumm calls from here.
const HEARD: f32 = 34.0;
const CALLS: f32 = 7.0;
/// Three knocks, then a rest.
const KNOCKS: [f32; 4] = [0.35, 0.35, 0.35, 2.2];
/// Lumm only walks where a fire is this close.
const LIGHT: f32 = 9.0;
/// Steps of the player that Lumm remembers, and how many Lumm stays behind.
const STEP: f32 = 0.8;
const BEHIND: usize = 3;
/// Further away the player has left, and Lumm goes back to where it began.
const LEFT: f32 = 45.0;

/// Something that belongs to an old building: the block that carries it.
#[derive(Component)]
struct Decor(Option<[i32; 3]>);

pub struct LummPlugin;

impl Plugin for LummPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (wait_and_follow.after(crate::residents::settle), decorate));
    }
}

#[derive(Default)]
struct Way {
    steps: VecDeque<Vec3>,
    wait: f32,
    knock: usize,
    called: bool,
    warned: bool,
}

fn wait_and_follow(
    mut commands: Commands,
    clock: Res<SimClock>,
    blocks: Res<Blocks>,
    bodies: Res<Bodies>,
    player: Res<Player>,
    residents: Res<Residents>,
    lights: Query<&GlobalTransform, With<Flicker>>,
    mut tale: ResMut<Tale>,
    mut sounds: ResMut<Sounds>,
    mut console: ResMut<Console>,
    mut chat: ResMut<crate::residents::Chat>,
    mut cursor: Single<&mut bevy::window::CursorOptions, With<bevy::window::PrimaryWindow>>,
    mut present: Query<(Entity, &mut Neighbour, &Transform)>,
    mut way: Local<Way>,
) {
    if clock.dt <= 0.0 {
        return;
    }
    let world = &blocks.0;
    let me = Vec3::from(player.body.pos);
    let mut lumm =
        present.iter_mut().find(|(_, n, _)| n.who == Who::Lumm && (n.post.is_some() || n.seat.is_some()));
    let housed = residents.0.iter().any(|r| r.who == Who::Lumm && !r.away);
    let place = world.lumm().filter(|_| !housed);
    let free = tale.story.is_lumm_free();
    // The place where Lumm is now, if the player can see it.
    let home =
        place.map(|p| p[free as usize].map(|v| v as f32)).map(|c| Vec3::from(c) + Vec3::new(0.5, 0.0, 0.5));
    let near = home.is_some_and(|h| h.distance(me) < 60.0) || tale.story.led;
    let Some(home) = home.filter(|_| near) else {
        if let Some((e, ..)) = lumm {
            commands.entity(e).despawn();
        }
        if tale.story.led {
            tale.story.led = false;
        }
        return;
    };
    let seat =
        place.filter(|_| free).map(|[_, bench]| Evening::bench(&bodies, Who::Lumm, bench, Vec3::NEG_Z));
    let Some((e, n, tf)) = &mut lumm else {
        let mut body = Neighbour::new(Who::Lumm, [0; 3], None, seat);
        body.post = (!free).then_some(home);
        bodies.spawn(&mut commands, body);
        *way = Way::default();
        return;
    };
    if free {
        // Just came out, or was there before.
        if n.post.take().is_some() {
            n.seat = seat;
        }
        return;
    }
    let far = tf.translation.distance(me);
    if !tale.story.led {
        // Behind the rubble, until spoken to.
        way.wait -= clock.dt;
        if way.wait <= 0.0 && far < HEARD {
            way.wait = KNOCKS[way.knock % 4];
            way.knock += 1;
            if way.knock % 4 != 0 {
                sounds.play_as(Sound::Step(Stuff::Wood), (1.0 - far / HEARD).powi(2) * 1.6, 0.6);
            }
        }
        if far < CALLS && !way.called {
            way.called = true;
            console.say(format!("Lumm: „{}“", RESCUE[0]));
        }
        return;
    }
    if far > LEFT {
        tale.story.led = false;
        commands.entity(*e).despawn();
        console.say("Lumm hat dich verloren und ist zurückgegangen".into());
        return;
    }
    if way.steps.back().is_none_or(|last| last.distance(me) > STEP) && player.body.on_ground {
        way.steps.push_back(me);
    }
    let goal = n.post.unwrap_or(home);
    if tf.translation.distance(goal) < 0.1 && way.steps.len() > BEHIND {
        let next = way.steps[0];
        let lit =
            lights.iter().any(|l| l.translation().distance(next) < LIGHT) || !world.has_roof(next.into());
        if lit {
            n.post = way.steps.pop_front();
            way.warned = false;
        } else if !way.warned {
            way.warned = true;
            console.say(format!("Lumm: „{}“", RESCUE[3]));
        }
    }
    // Out in the open.
    let door = place.map_or(0, |[_, bench]| bench[1]) as f32;
    if tf.translation.y > door - 0.5 && !world.has_roof(tf.translation.into()) {
        tale.story.led = false;
        tale.deeds.push(Deed::Freed);
        chat.greet(Who::Lumm, &mut cursor);
    }
}

/// Puts up what is no block, on every visit of a world, and takes signs away whose stone is gone.
fn decorate(
    mut commands: Commands,
    blocks: Res<Blocks>,
    wood: Res<Wood>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut all: Query<(Entity, &Decor, &mut Visibility)>,
    mut seen: Local<Option<i32>>,
) {
    let world = &blocks.0;
    if seen.replace(world.generator.world) == Some(world.generator.world) {
        for (_, decor, mut visible) in &mut all {
            let there = decor.0.is_none_or(|[x, y, z]| world.block(x, y, z) == Some(Block::Slate));
            visible.set_if_neq(if there { Visibility::Inherited } else { Visibility::Hidden });
        }
        return;
    }
    all.iter().for_each(|(e, ..)| commands.entity(e).despawn());
    let mut put = |mesh: Mesh, at: Transform, on| {
        commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(wood.0.clone()), at, Decor(on)));
    };
    for ruin in &world.ruins {
        for &(cell, sign) in &ruin.signs {
            let at = Vec3::from(cell.map(|v| v as f32)) + 0.5;
            let (mesh, turn) = match sign {
                Sign::Arrow([x, z]) => (shapes::chalk_arrow(), (-z as f32).atan2(x as f32)),
                Sign::Hands => (shapes::chalk_hands(), 0.0),
            };
            put(mesh, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)), Some(cell));
        }
        for [a, b] in
            ruin.rails.iter().map(|r| r.map(|c| Vec3::from(c.map(|v| v as f32)) + Vec3::new(0.5, 0.0, 0.5)))
        {
            let turn = Quat::from_rotation_arc(Vec3::X, (b - a).normalize());
            put(shapes::rails(a.distance(b)), Transform::from_translation(a).with_rotation(turn), None);
        }
        if let Some((cell, rope)) = ruin.wheel {
            let at = Vec3::from(cell.map(|v| v as f32)) + 0.5;
            put(shapes::winding_wheel(rope as f32), Transform::from_translation(at), None);
        }
        if let Some(cell) = ruin.wagon {
            let at = Vec3::from(cell.map(|v| v as f32)) + Vec3::new(0.5, 0.0, 0.5);
            put(shapes::wagon(), Transform::from_translation(at), Some(cell));
        }
    }
}
