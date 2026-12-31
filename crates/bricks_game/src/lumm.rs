//! Nimm's siblings where they are lost (`bricks_world::ruins`): Lumm knocks behind the rubble in the mine of world -2 and
//! follows the player out as long as there is light, Fenn hides in the painted cave of world -3 until the pictures are bright
//! again. Then they wait at the fire outside for a home. Also the rails, the wagon, the signs and the pictures.

use bevy::prelude::*;
use bricks_world::Item;
use bricks_world::residents::Who;
use bricks_world::ruins::{MEMORIES, Picture, Sign};
use bricks_world::sound::{Sound, Stuff};
use bricks_world::story::{Deed, HIDING, RESCUE, SINGING};
use std::collections::VecDeque;
use std::f32::consts::PI;

use crate::console::Console;
use crate::fire::Flicker;
use crate::guests::Evening;
use crate::inventory::Bag;
use crate::player::Player;
use crate::quests::Tale;
use crate::residents::{Bodies, Neighbour, Residents};
use crate::shapes::{self, Wood};
use crate::sound::Sounds;
use crate::testhook::SimClock;
use crate::voice::Voice;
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

/// Something that belongs to an old building: the block that carries it, and whether it is seen before or after these
/// memories (bits) are painted.
#[derive(Component)]
struct Decor(Option<[i32; 3]>, Option<(u32, bool)>);

/// The hammer in the fallen star, seen while the player has none.
#[derive(Component)]
struct Stuck;

pub struct LummPlugin;

impl Plugin for LummPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (wait_and_follow.after(crate::residents::settle), decorate, stuck));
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
    mut voice: ResMut<Voice>,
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
    let lost = world.sibling();
    let who = lost.map_or(Who::Lumm, |l| l.0);
    let mut lumm = present
        .iter_mut()
        .find(|(_, n, _)| Who::SIBLINGS.contains(&n.who) && (n.post.is_some() || n.seat.is_some()));
    let housed = residents.0.iter().any(|r| r.who == who && !r.away);
    let place = lost.map(|l| l.1).filter(|_| !housed);
    let free = tale.story.is_free(who);
    // The place where they are now, if the player can see it.
    let home =
        place.map(|p| p[free as usize].map(|v| v as f32)).map(|c| Vec3::from(c) + Vec3::new(0.5, 0.0, 0.5));
    let near = home.is_some_and(|h| h.distance(me) < 60.0) || tale.story.led;
    // The one of another world is still there.
    let stale = lumm.as_ref().is_some_and(|(_, n, _)| n.who != who);
    let Some(home) = home.filter(|_| near && !stale) else {
        if let Some((e, ..)) = lumm {
            commands.entity(e).despawn();
        }
        if tale.story.led {
            tale.story.led = false;
        }
        return;
    };
    let seat = place.filter(|_| free).map(|[_, bench]| Evening::bench(&bodies, who, bench, Vec3::NEG_Z));
    let Some((e, n, tf)) = &mut lumm else {
        let mut body = Neighbour::new(who, [0; 3], None, seat);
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
        // Behind the rubble or in hiding, until spoken to.
        way.wait -= clock.dt;
        if way.wait <= 0.0 && far < HEARD && who == Who::Lumm {
            way.wait = KNOCKS[way.knock % 4];
            way.knock += 1;
            if way.knock % 4 != 0 {
                sounds.play_as(Sound::Step(Stuff::Wood), (1.0 - far / HEARD).powi(2) * 1.6, 0.6);
            }
        }
        // Ilk is seen from the middle of the hall.
        if far < if who == Who::Ilk { 2.4 * CALLS } else { CALLS } && !way.called {
            way.called = true;
            let words = match who {
                Who::Fenn => HIDING[0],
                Who::Ilk => SINGING[0],
                _ => RESCUE[0],
            };
            console.say(format!("{}: „{words}“", who.person().name));
            voice.say_words(words);
        }
        return;
    }
    if far > LEFT {
        tale.story.led = false;
        commands.entity(*e).despawn();
        console.say(format!("{} hat dich verloren und ist zurückgegangen", who.person().name));
        return;
    }
    if way.steps.back().is_none_or(|last| last.distance(me) > STEP) && player.body.on_ground {
        way.steps.push_back(me);
    }
    let goal = n.post.unwrap_or(home);
    if tf.translation.distance(goal) < 0.1 && way.steps.len() > BEHIND {
        let next = way.steps[0];
        let lit = who != Who::Lumm
            || lights.iter().any(|l| l.translation().distance(next) < LIGHT)
            || !world.has_roof(next.into());
        if lit {
            n.post = way.steps.pop_front();
            way.warned = false;
        } else if !way.warned {
            way.warned = true;
            console.say(format!("Lumm: „{}“", RESCUE[3]));
            voice.say_words(RESCUE[3]);
        }
    }
    // Out in the open.
    let door = place.map_or(0, |[_, bench]| bench[1]) as f32;
    if tf.translation.y > door - 0.5 && !world.has_roof(tf.translation.into()) {
        tale.story.led = false;
        tale.deeds.push(Deed::Freed(who));
        chat.greet(who, &mut cursor);
    }
}

/// Only who has none finds one in the star.
fn stuck(bag: Res<Bag>, mut all: Query<&mut Visibility, With<Stuck>>) {
    let gone = bag.items.count(Item::StarHammer) > 0;
    for mut visible in &mut all {
        visible.set_if_neq(if gone { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// Puts up what is no block, on every visit of a world, and takes signs away whose stone is gone.
fn decorate(
    mut commands: Commands,
    blocks: Res<Blocks>,
    wood: Res<Wood>,
    player: Res<Player>,
    mut tale: ResMut<Tale>,
    mut paint: Local<Option<Handle<StandardMaterial>>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut all: Query<(Entity, &Decor, &mut Visibility)>,
    mut seen: Local<Option<i32>>,
) {
    let world = &blocks.0;
    if seen.replace(world.generator.world) == Some(world.generator.world) {
        // The way to the cave goes on from the last picture that was seen.
        let me = Vec3::from(player.body.pos);
        for canvas in world.ruins.iter().flat_map(|r| &r.pictures) {
            let [x, y, z] = canvas.cell;
            if matches!(canvas.picture, Picture::Way(..))
                && me.distance(Vec3::from([x, y, z].map(|v| v as f32))) < 9.0
            {
                let seen = Some([x, z]);
                if tale.story.trail != seen {
                    tale.story.trail = seen;
                }
            }
        }
        let painted = if world.remembers(tale.story.painted) || tale.story.is_free(Who::Fenn) {
            !0
        } else {
            tale.story.painted
        };
        for (_, decor, mut visible) in &mut all {
            let there = decor.0.is_none_or(|[x, y, z]| world.block(x, y, z).is_some_and(|b| b.is_solid()))
                && decor.1.is_none_or(|(bits, bright)| (painted & bits == bits) == bright);
            visible.set_if_neq(if there { Visibility::Inherited } else { Visibility::Hidden });
        }
        return;
    }
    all.iter().for_each(|(e, ..)| commands.entity(e).despawn());
    let mut put = |mesh: Mesh, at: Transform, on| {
        commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(wood.0.clone()), at, Decor(on, None)));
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
    for cell in world.ruins.iter().filter_map(|r| r.hammer) {
        // The head is deep in the stone, the handle stands up. Larger than in the hand.
        let at = Vec3::from(cell.map(|v| v as f32)) + Vec3::new(0.5, 2.45, 0.5);
        let mesh = meshes.add(shapes::star_hammer());
        let tf = Transform::from_translation(at)
            .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.6, 0.0, PI + 0.22))
            .with_scale(Vec3::splat(2.6));
        commands.spawn((Mesh3d(mesh), MeshMaterial3d(wood.1.clone()), tf, Decor(None, None), Stuck));
        // What is left of its light; without shadows, so it costs little.
        let glow =
            PointLight { color: Color::srgb(0.72, 0.5, 1.0), intensity: 450_000.0, range: 16.0, ..default() };
        commands.spawn((glow, Transform::from_translation(at + Vec3::Y * 1.5), Decor(None, None)));
    }
    let paint = paint.get_or_insert_with(|| materials.add(StandardMaterial { unlit: true, ..default() }));
    for canvas in world.ruins.iter().flat_map(|r| &r.pictures) {
        let face = Vec3::new(canvas.face[0] as f32, 0.0, canvas.face[1] as f32);
        let at = Transform::from_translation(Vec3::from(canvas.cell.map(|v| v as f32)) + 0.5 + face * 0.5)
            .with_rotation(Quat::from_rotation_y(face.x.atan2(face.z)));
        let versions = match canvas.picture {
            Picture::Memory(i) => vec![(true, Some((1 << i, false))), (false, Some((1 << i, true)))],
            Picture::Glow(_) => vec![(false, Some(((1 << MEMORIES) - 1, true)))],
            _ => vec![(false, None)],
        };
        for (faded, when) in versions {
            let mesh = meshes.add(crate::paint::picture(canvas.picture, faded));
            commands.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(paint.clone()),
                at,
                Visibility::Hidden,
                Decor(Some(canvas.cell), when),
            ));
        }
    }
}
