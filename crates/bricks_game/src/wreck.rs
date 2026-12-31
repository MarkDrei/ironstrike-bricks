//! What is left of Marla's ship (`bricks_world::wreck`): the piece that lies on a bank, the board in Marla's home with
//! everything that was found, and the compass that points to the start.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use bricks_world::residents::Who;
use bricks_world::sound::Sound;
use bricks_world::wreck::{BOARD, DEEP, FINDS, SHIP, find_place};

use crate::beasts::Beast;
use crate::config::Settings;
use crate::console::Console;
use crate::player::{Mode, Player};
use crate::quests::Tale;
use crate::residents::Residents;
use crate::shapes::{Shape, Wood, curve};
use crate::sky::DayTime;
use crate::sound::Sounds;
use crate::style::{GOLD, Icon, PANEL, Style};
use crate::testhook::SimClock;
use crate::ui::{Clickable, UiClick};
use crate::world::{Blocks, Start, Travel};

/// The boards are looked for this often.
const LOOK_SECONDS: f32 = 0.5;
/// Pieces on a bank are larger, to be seen from a distance.
const LYING: f32 = 1.7;

/// The clock of the ship hears enemies from this far, and the faster it ticks the closer they are.
const HEARS: f32 = 25.0;
/// Berta's shadow keeps them this far away from Marla's bed below.
const SHADOW: f32 = 80.0;

/// The piece with this number, or without it what is left of the wreck around it.
#[derive(Component, Clone, Copy, PartialEq)]
struct Lying(usize, bool);
#[derive(Component)]
struct Anchor;
#[derive(Component)]
struct Board;
#[derive(Component)]
struct Compass;
#[derive(Component)]
struct Needle;

pub struct WreckPlugin;

impl Plugin for WreckPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn)
            .add_systems(Update, (lie, hang, point, tick, throw).after(crate::player::move_player));
    }
}

fn spawn(mut commands: Commands, style: Res<Style>) {
    let below = Node { top: Val::Px(104.0), ..style.corner_node(0) };
    commands.spawn((
        below,
        style.icon(Icon::Anchor, false),
        Clickable,
        Name::new("anchor"),
        Visibility::Hidden,
        Anchor,
    ));
    let round = |size: f32| Node {
        position_type: PositionType::Absolute,
        width: Val::Px(size),
        height: Val::Px(size),
        border: UiRect::all(Val::Px(2.0)),
        border_radius: BorderRadius::MAX,
        ..default()
    };
    let case = Node { top: Val::Px(56.0), right: Val::Px(8.0), ..round(40.0) };
    commands
        .spawn((case, BackgroundColor(PANEL), BorderColor::all(GOLD), Visibility::Hidden, Compass))
        .with_children(|c| {
            let needle = Node {
                position_type: PositionType::Absolute,
                left: Val::Px(16.0),
                top: Val::Px(4.0),
                width: Val::Px(4.0),
                height: Val::Px(28.0),
                flex_direction: FlexDirection::Column,
                ..default()
            };
            c.spawn((needle, UiTransform::default(), Needle)).with_children(|n| {
                for color in [Color::srgb(0.95, 0.3, 0.22), Color::srgb(0.85, 0.87, 0.9)] {
                    let half = Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(50.0),
                        border_radius: BorderRadius::all(Val::Px(2.0)),
                        ..default()
                    };
                    n.spawn((half, BackgroundColor(color)));
                }
            });
        });
}

fn point(
    settings: Res<Settings>,
    tale: Res<Tale>,
    player: Res<Player>,
    start: Res<Start>,
    mut compass: Single<&mut Visibility, With<Compass>>,
    mut needle: Single<&mut UiTransform, With<Needle>>,
) {
    let shown = tale.story.wreck.has_compass() && !settings.orbit_view;
    compass.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    let way = start.0 - Vec3::from(player.body.pos);
    let (sin, cos) = player.yaw.sin_cos();
    let (right, ahead) = (way.x * cos - way.z * sin, -way.x * sin - way.z * cos);
    needle.rotation = Rot2::radians(right.atan2(ahead));
}

/// Where Marla's mirror image sleeps in this world, once Berta's shadow hangs there.
pub fn shadow(tale: &Tale, residents: &Residents, world: i32) -> Option<Vec3> {
    let marla = residents.0.iter().find(|r| r.who == Who::Mirror && !r.away && r.world == world);
    let bed = marla.filter(|_| tale.story.has_shadow())?.bed;
    Some(Vec3::from(bed.map(|v| v as f32)))
}

/// Whether it keeps enemies away from here.
pub fn is_shadowed(shadow: Option<Vec3>, at: Vec3) -> bool {
    shadow.is_some_and(|s| s.xz().distance(at.xz()) < SHADOW)
}

fn tick(
    clock: Res<SimClock>,
    tale: Res<Tale>,
    player: Res<Player>,
    beasts: Query<&Beast>,
    mut sounds: ResMut<Sounds>,
    mut wait: Local<f32>,
) {
    *wait -= clock.dt;
    if *wait > 0.0 || clock.dt <= 0.0 || !tale.story.has_clock() || player.mode == Mode::Fly {
        return;
    }
    let me = Vec3::from(player.body.pos);
    let near = beasts.iter().map(|b| me.distance(b.0.body.pos.into())).fold(HEARS, f32::min);
    if near < HEARS {
        sounds.play_as(Sound::Tick, 0.5 + 0.5 * (1.0 - near / HEARS), 1.0);
        *wait = 0.25 + 0.75 * near / HEARS;
    }
}

/// The anchor pulls the player home from below, once a day.
fn throw(
    keys: Res<ButtonInput<KeyCode>>,
    click: Res<UiClick>,
    settings: Res<Settings>,
    day: Res<DayTime>,
    anchor: Single<(Entity, &mut Visibility), With<Anchor>>,
    mut tale: ResMut<Tale>,
    mut travel: Travel,
    mut sounds: ResMut<Sounds>,
    mut console: ResMut<Console>,
    mut was_light: Local<Option<bool>>,
) {
    let light = (6.0..18.0).contains(&day.hours);
    if was_light.replace(light) == Some(false) && light && tale.story.anchored {
        tale.story.anchored = false;
    }
    let below = travel.blocks.0.generator.world < 0;
    let ready = tale.story.has_anchor() && below && !settings.orbit_view;
    let (button, mut visible) = anchor.into_inner();
    visible.set_if_neq(if ready { Visibility::Inherited } else { Visibility::Hidden });
    if ready && (keys.just_pressed(KeyCode::KeyH) || click.0 == Some(button)) {
        tale.story.anchored = true;
        travel.go_home();
        sounds.play(Sound::Splash);
        console.say("Der Anker zieht dich nach Hause. Morgen kannst du ihn wieder werfen.".into());
    }
}

/// The piece that is searched for, among splinters of the ship. Below home they are large parts of the hull, which stay.
fn lie(
    mut commands: Commands,
    blocks: Res<Blocks>,
    tale: Res<Tale>,
    wood: Res<Wood>,
    mut meshes: ResMut<Assets<Mesh>>,
    lying: Query<(Entity, &Lying)>,
) {
    let g = &blocks.0.generator;
    let here = |n: &usize| FINDS[*n].world == g.world;
    let piece_here = tale.story.sought().into_iter().flatten().find(here).map(|n| Lying(n, true));
    let hull = || (DEEP.first..DEEP.first + tale.story.deep.found).find(here).map(|n| Lying(n, false));
    let next = piece_here.or_else(hull);
    let mut there = false;
    for (e, l) in &lying {
        there |= Some(*l) == next;
        if Some(*l) != next {
            commands.entity(e).despawn();
        }
    }
    let Some(lying @ Lying(n, whole)) = next.filter(|_| !there) else { return };
    let at = Vec3::from(find_place(g.seed, n).map(|v| v as f32)) + Vec3::new(0.5, 0.0, 0.5);
    if n >= DEEP.first {
        let mut s = wreckage();
        if whole {
            s.add(&piece(n), Transform::from_xyz(0.35, 0.3, -0.1).with_scale(Vec3::splat(2.0)));
        }
        commands.spawn((
            Mesh3d(meshes.add(s.outward().build())),
            MeshMaterial3d(wood.0.clone()),
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(0.15)),
            lying,
        ));
        return;
    }
    let mut s = Shape::at_level(1);
    s.add(&piece(n), Transform::from_xyz(0.0, 0.08, 0.0).with_scale(Vec3::splat(LYING)));
    s.color = Color::srgb(0.42, 0.3, 0.2);
    for (x, z, turn, long) in [(-0.5, 0.1, 0.5, 1.3), (0.45, -0.3, -0.7, 1.0), (0.1, 0.5, 1.5, 0.8)] {
        s.place = Transform::from_xyz(x, 0.04, z).with_rotation(Quat::from_rotation_y(turn));
        s.rounded_box(Vec3::ZERO, Vec3::new(0.2, 0.06, long), 0.02);
    }
    commands.spawn((
        Mesh3d(meshes.add(s.outward().build())),
        MeshMaterial3d(wood.0.clone()),
        Transform::from_translation(at).with_rotation(Quat::from_rotation_y(0.4)),
        lying,
    ));
}

/// All boards nearby, with what Marla has got back so far.
fn hang(
    mut commands: Commands,
    clock: Res<SimClock>,
    blocks: Res<Blocks>,
    tale: Res<Tale>,
    wood: Res<Wood>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<Board>>,
    mut wait: Local<f32>,
    mut shown: Local<(bool, usize, Vec<bricks_world::wreck::Hanging>)>,
) {
    *wait -= clock.dt;
    if *wait > 0.0 {
        return;
    }
    *wait = LOOK_SECONDS;
    let deep = blocks.0.generator.world < 0;
    let state = if deep { tale.story.deep } else { tale.story.wreck };
    let now = (deep, state.hung, blocks.0.boards());
    if *shown == now {
        return;
    }
    old.iter().for_each(|e| commands.entity(e).despawn());
    if !now.2.is_empty() {
        let mesh = meshes.add(board(now.1, deep));
        for hanging in &now.2 {
            let [dx, dz] = hanging.wall.map(|v| v as f32);
            let along = Vec3::new(dz.abs(), 0.0, dx.abs()) * (BOARD[0] as f32 - 1.0) / 2.0;
            let middle = Vec3::from(hanging.corner.map(|v| v as f32)) + Vec3::new(0.5, 0.0, 0.5) + along;
            let at = middle + Vec3::new(dx, 0.0, dz) * hanging.far;
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(wood.0.clone()),
                Transform::from_translation(at).with_rotation(Quat::from_rotation_y((-dx).atan2(-dz))),
                Board,
            ));
        }
    }
    *shown = now;
}

/// Where the pieces hang, from the middle of the lower edge: down the river, that is from left to right.
const SPOTS: [Vec2; 8] = [
    Vec2::new(-1.62, 0.42),
    Vec2::new(-1.2, 1.12),
    Vec2::new(-0.72, 0.42),
    Vec2::new(-0.24, 1.2),
    Vec2::new(0.22, 0.5),
    Vec2::new(0.68, 1.24),
    Vec2::new(1.12, 0.46),
    Vec2::new(1.62, 1.1),
];

/// The same on the dark board below home; the last place waits for the flame of the beacon.
const DEEP_SPOTS: [Vec2; 5] = [
    Vec2::new(-1.45, 1.1),
    Vec2::new(-0.75, 0.4),
    Vec2::new(0.0, 1.0),
    Vec2::new(0.75, 0.42),
    Vec2::new(1.45, 1.08),
];

/// The board on the wall at z = 0, seen from +z. Below home it is dark, and other things hang there.
fn board(hung: usize, deep: bool) -> Mesh {
    let color = |light: [f32; 3], dark: [f32; 3]| Color::srgb_from_array(if deep { dark } else { light });
    let (spots, first, size) = if deep { (&DEEP_SPOTS[..], 8, 1.35) } else { (&SPOTS[..], 0, 1.0) };
    let mut s = Shape::at_level(1);
    s.color = color([0.7, 0.53, 0.35], [0.3, 0.25, 0.27]);
    for i in 0..5 {
        s.rounded_box(Vec3::new(0.0, 0.24 + 0.38 * i as f32, 0.03), Vec3::new(3.9, 0.375, 0.04), 0.01);
    }
    s.color = color([0.34, 0.22, 0.14], [0.13, 0.1, 0.12]);
    for y in [0.05, 1.95] {
        s.rounded_box(Vec3::new(0.0, y, 0.05), Vec3::new(4.0, 0.1, 0.09), 0.02);
    }
    for x in [-1.95, 1.95] {
        s.rounded_box(Vec3::new(x, 1.0, 0.05), Vec3::new(0.1, 1.9, 0.09), 0.02);
    }
    // The river, painted from end to end.
    s.grain = false;
    s.color = color([0.28, 0.5, 0.62], [0.05, 0.05, 0.08]);
    s.surface(2, 41, |i, j| {
        let x = (j as f32 / 40.0 - 0.5) * 3.76;
        let y = 0.92 + 0.13 * (x * 2.6).sin() + 0.05 * (x * 6.1).cos();
        Vec3::new(x, y + (0.5 - i as f32) * 0.13, 0.053)
    });
    let front = |p: Vec2, z: f32| p.extend(z);
    for (n, spot) in spots.iter().copied().enumerate() {
        // A pale label shows that something is still missing here.
        s.color = color([0.9, 0.84, 0.68], [0.47, 0.46, 0.5]);
        let tilt = 0.06 * (n as f32 * 2.4).sin();
        s.place = Transform::from_translation(front(spot, 0.055)).with_rotation(Quat::from_rotation_z(tilt));
        let figure = |n: usize| [1, 10].contains(&(first + n));
        let tall = if figure(n) { 0.62 } else { 0.42 } * size;
        s.rounded_box(Vec3::new(0.0, tall / 2.0 - 0.17, 0.0), Vec3::new(0.38 * size, tall, 0.008), 0.003);
        s.place = Transform::IDENTITY;
        s.color = color([0.8, 0.2, 0.16], [0.62, 0.64, 0.7]);
        let pin = spot + Vec2::Y * (tall - 0.2);
        s.blob(front(pin, 0.075), 0.022, [6, 9], 0.0);
        if n < hung {
            let at = Transform::from_translation(front(spot - Vec2::Y * 0.12, 0.15 * size));
            s.add(&piece(first + n), at.with_scale(Vec3::splat(size)));
        }
        // The thread from find to find.
        if n > 0 && n < hung {
            let last = spots[n - 1] + Vec2::Y * (if figure(n - 1) { 0.62 } else { 0.42 } * size - 0.2);
            s.tube(&curve(9, |t| {
                let sag = 0.05 * (t * PI).sin();
                (front(last.lerp(pin, t) - Vec2::Y * sag, 0.08), 0.006)
            }));
        }
    }
    // Trude's message.
    if !deep && hung > SHIP.finds().len() {
        s.color = Color::srgb(0.96, 0.92, 0.8);
        s.place = Transform::from_xyz(1.55, 0.52, 0.06).with_rotation(Quat::from_rotation_z(-0.09));
        s.rounded_box(Vec3::ZERO, Vec3::new(0.46, 0.34, 0.01), 0.004);
        s.color = Color::srgb(0.25, 0.22, 0.35);
        for i in 0..5 {
            let y = 0.11 - 0.055 * i as f32;
            let end = if i == 4 { 0.02 } else { 0.18 };
            s.tube(&curve(17, |t| {
                let x = -0.18 + (end + 0.18) * t;
                (Vec3::new(x, y + 0.008 * (x * 90.0 + i as f32).sin(), 0.007), 0.004)
            }));
        }
        s.place = Transform::IDENTITY;
    }
    s.outward().build()
}

/// A part of the hull that lies on its keel, broken open to +z; about 6 m long.
fn wreckage() -> Shape {
    let mut s = Shape::at_level(1);
    let ribs = 8;
    let x = |rib: f32| (rib - (ribs - 1) as f32 / 2.0) * 0.85;
    // The hull gets narrower to the bow at +x.
    let round = |rib: f32| 1.75 - 0.016 * rib * rib;
    let hull = |rib: f32, a: f32| {
        let r = round(rib);
        Vec3::new(x(rib), 0.1 + r * (1.0 - a.cos()) * 1.15, -0.4 + r * a.sin())
    };
    s.color = Color::srgb(0.13, 0.1, 0.11);
    s.tube(&curve(12, |t| (hull(t * (ribs as f32 + 0.6) - 0.6, 0.0) + Vec3::Y * (0.9 * t.powi(6)), 0.13)));
    for rib in 0..ribs {
        let uneven = (rib as f32 * 2.7).sin();
        // Behind they stand up high, in front they are broken off.
        let (back, front) = (-1.75 + 0.2 * uneven, 0.62 + 0.3 * uneven);
        s.tube(&curve(12, |t| {
            let a = back + (front - back) * t;
            (hull(rib as f32, a), 0.075 - 0.03 * (2.0 * t - 1.0).powi(4))
        }));
    }
    for row in 0..11 {
        let a = 0.3 - 0.18 * row as f32;
        for part in 0..7 {
            let chance = (row as f32 * 12.99 + part as f32 * 78.23).sin() * 43758.547;
            let chance = chance - chance.floor();
            // The higher, the more boards are gone.
            if chance < 0.08 + 0.045 * row as f32 {
                continue;
            }
            let dark = 0.75 + 0.5 * (chance * 7.0).fract();
            s.color = Color::srgb(0.2 * dark, 0.165 * dark, 0.175 * dark);
            let (from, to) = (hull(part as f32, a), hull(part as f32 + 1.0, a));
            let inside = Vec3::new(0.0, a.cos(), -a.sin()) * -0.07;
            let turn = Quat::from_rotation_arc(Vec3::X, (to - from).normalize()) * Quat::from_rotation_x(-a);
            let droop = Quat::from_rotation_z(0.05 * (chance * 31.0).sin());
            s.place = Transform::from_translation((from + to) / 2.0 + inside).with_rotation(turn * droop);
            s.rounded_box(Vec3::ZERO, Vec3::new(0.87 - 0.1 * (chance * 13.0).fract(), 0.05, 0.31), 0.012);
        }
    }
    s.place = Transform::IDENTITY;
    // The mast is broken, a rag of the sail hangs from it.
    s.color = Color::srgb(0.16, 0.13, 0.13);
    let foot = Vec3::new(-0.5, 0.15, -0.5);
    let top = foot + Vec3::new(-1.3, 3.3, -0.3);
    s.tube(&[(foot, 0.13), (top, 0.09), (top + Vec3::new(-0.02, 0.22, 0.05), 0.02)]);
    let yard = |t: f32| foot.lerp(top, 0.86) + Vec3::new(2.3 * t - 0.75, 0.35 - 0.7 * t, 0.16);
    s.tube(&[(yard(0.0), 0.045), (yard(1.0), 0.05)]);
    s.grain = false;
    s.color = Color::srgb(0.32, 0.32, 0.36);
    for face in [1.0, -1.0] {
        s.surface(9, 21, |i, j| {
            let t = if face > 0.0 { j as f32 / 20.0 } else { 1.0 - j as f32 / 20.0 };
            let long = 0.75 + 0.45 * (t * 17.0).sin() * (t * 5.0).cos() + 0.3 * (t * 43.0).sin().abs();
            let down = i as f32 / 8.0;
            let wave = 0.12 * down * (t * 9.0 + down * 2.0).sin();
            yard(0.06 + 0.88 * t) + Vec3::new(0.1 * down * down, -long * down, wave + 0.004 * face)
        });
    }
    s
}

/// One of `FINDS`, about 30 cm tall; stands on its origin and is seen from +z.
fn piece(n: usize) -> Shape {
    // Round things seen from close by.
    let mut s = Shape::at_level(if matches!(n, 8 | 9 | 11) { 0 } else { 1 });
    s.grain = false;
    let rgb = Color::srgb;
    let brass = rgb(0.85, 0.64, 0.27);
    match n {
        0 | 7 => {
            // Shoes from the side, one of them with the toe to the left.
            let side = if n == 0 { -1.0 } else { 1.0 };
            let leather = if n == 0 { rgb(0.5, 0.29, 0.17) } else { rgb(0.62, 0.22, 0.17) };
            s.color = rgb(0.2, 0.14, 0.1);
            s.rounded_box(Vec3::new(0.02 * side, 0.02, 0.0), Vec3::new(0.32, 0.035, 0.11), 0.016);
            s.rounded_box(Vec3::new(-0.1 * side, 0.005, 0.0), Vec3::new(0.09, 0.04, 0.1), 0.01);
            s.color = leather;
            let sole =
                [(-0.13, 0.04), (-0.1, 0.055), (0.0, 0.055), (0.08, 0.05), (0.13, 0.045), (0.165, 0.025)];
            s.tube(&sole.map(|(x, r)| (Vec3::new(x * side, 0.03 + r, 0.0), r)));
            s.tube(&[
                (Vec3::new(-0.08 * side, 0.08, 0.0), 0.056),
                (Vec3::new(-0.085 * side, 0.16, 0.0), 0.05),
                (Vec3::new(-0.095 * side, 0.25, 0.0), 0.058),
            ]);
            s.color = rgb(0.93, 0.87, 0.7);
            for i in 0..4 {
                let at = Vec3::new((-0.045 + 0.028 * i as f32) * side, 0.17 - 0.017 * i as f32, 0.0);
                s.tube(&[(at - Vec3::Z * 0.035, 0.007), (at + Vec3::new(0.01 * side, 0.004, 0.045), 0.007)]);
            }
            s.color = brass;
            s.rounded_box(Vec3::new(-0.092 * side, 0.225, 0.054), Vec3::new(0.045, 0.035, 0.012), 0.005);
        }
        1 | 10 => {
            // Berta: a wooden woman with a blue dress, golden hair and a very innocent look. Her shadow has closed eyes.
            let shadow = n == 10;
            let rgb = |r: f32, g: f32, b: f32| {
                let l = 0.05 + 0.23 * (0.3 * r + 0.6 * g + 0.1 * b);
                if shadow { rgb(l, l * 0.95, l * 1.25) } else { rgb(r, g, b) }
            };
            s.color = rgb(0.45, 0.3, 0.18);
            s.tube(&curve(18, |t| {
                let a = t * TAU * 1.1;
                let r = 0.075 * (1.0 - 0.8 * t);
                (Vec3::new(r * a.cos(), 0.075 + r * a.sin(), 0.0), 0.024 - 0.008 * t)
            }));
            s.color = rgb(0.18, 0.4, 0.66);
            let dress =
                [(0.1, 0.05), (0.13, 0.095), (0.22, 0.085), (0.3, 0.055), (0.36, 0.072), (0.41, 0.05)];
            s.tube(&dress.map(|(y, r)| (Vec3::new(0.0, y, 0.0), r)));
            s.color = rgb(0.85, 0.64, 0.27);
            s.tube(&curve(17, |t| {
                let (sin, cos) = (t * TAU).sin_cos();
                (Vec3::new(0.058 * cos, 0.3, 0.058 * sin), 0.01)
            }));
            s.color = rgb(0.93, 0.74, 0.6);
            s.tube(&[(Vec3::Y * 0.39, 0.03), (Vec3::Y * 0.46, 0.026)]);
            s.blob(Vec3::new(0.0, 0.505, 0.01), 0.07, [10, 15], 0.0);
            for side in [-1.0, 1.0] {
                // Hands folded in front of her.
                s.tube(&[
                    (Vec3::new(0.068 * side, 0.375, 0.0), 0.024),
                    (Vec3::new(0.105 * side, 0.27, 0.04), 0.02),
                    (Vec3::new(0.01 * side, 0.25, 0.1), 0.017),
                ]);
            }
            s.color = rgb(0.96, 0.78, 0.33);
            s.blob(Vec3::new(0.0, 0.53, -0.022), 0.078, [10, 15], 0.04);
            for side in [-1.0, 1.0] {
                s.tube(&curve(9, |t| {
                    let x = (0.066 + 0.02 * (t * 7.0).sin()) * side;
                    (Vec3::new(x, 0.52 - 0.2 * t, 0.0), 0.024 - 0.012 * t)
                }));
            }
            s.color = if shadow { Color::srgb(0.62, 0.66, 0.85) } else { rgb(0.13, 0.12, 0.2) };
            for side in [-1.0, 1.0] {
                if shadow {
                    s.tube(&curve(7, |t| {
                        let x = (t - 0.5) * 0.034;
                        (Vec3::new(0.027 * side + x, 0.509 + 22.0 * x * x, 0.078), 0.004)
                    }));
                } else {
                    s.blob(Vec3::new(0.026 * side, 0.515, 0.074), 0.011, [6, 9], 0.0);
                }
            }
            s.color = if shadow { s.color } else { rgb(0.78, 0.25, 0.25) };
            let bent = if shadow { -5.0 } else { 9.0 };
            s.tube(&curve(7, |t| {
                let x = (t - 0.5) * 0.04;
                (Vec3::new(x, 0.478 + bent * x * x, 0.074), 0.005)
            }));
        }
        2 => {
            s.color = rgb(0.93, 0.9, 0.82);
            let pot = [(0.0, 0.06), (0.015, 0.075), (0.05, 0.105), (0.1, 0.12), (0.15, 0.1), (0.185, 0.06)];
            s.tube(&pot.map(|(y, r)| (Vec3::Y * y, r)));
            s.tube(&[
                (Vec3::new(0.09, 0.07, 0.0), 0.03),
                (Vec3::new(0.15, 0.11, 0.0), 0.02),
                (Vec3::new(0.19, 0.185, 0.0), 0.015),
            ]);
            s.color = rgb(0.2, 0.42, 0.68);
            s.tube(&[(Vec3::Y * 0.09, 0.1215), (Vec3::Y * 0.112, 0.1215)]);
            s.tube(&curve(12, |t| {
                let a = (t - 0.5) * PI;
                (Vec3::new(-0.1 - 0.08 * a.cos(), 0.1 + 0.06 * a.sin(), 0.0), 0.012)
            }));
            s.tube(&[(Vec3::Y * 0.18, 0.066), (Vec3::Y * 0.2, 0.045), (Vec3::Y * 0.205, 0.01)]);
            s.blob(Vec3::Y * 0.22, 0.018, [6, 9], 0.0);
        }
        3 => {
            s.color = brass;
            let bell = [
                (0.02, 0.128),
                (0.03, 0.13),
                (0.06, 0.1),
                (0.12, 0.078),
                (0.18, 0.07),
                (0.22, 0.045),
                (0.235, 0.012),
            ];
            s.tube(&bell.map(|(y, r)| (Vec3::Y * y, r)));
            s.tube(&curve(13, |t| {
                let a = t * TAU;
                (Vec3::new(0.026 * a.cos(), 0.258 + 0.026 * a.sin(), 0.0), 0.008)
            }));
            s.color = rgb(0.56, 0.38, 0.14);
            s.tube(&[(Vec3::Y * 0.07, 0.0975), (Vec3::Y * 0.082, 0.0945)]);
            s.blob(Vec3::Y * 0.005, 0.03, [7, 11], 0.0);
        }
        4 | 5 => {
            // Round and flat, its face to +z.
            let middle = Vec3::new(0.0, 0.14, 0.0);
            let ring = |s: &mut Shape, r: f32, z: f32, thick: f32| {
                s.tube(&curve(29, |t| {
                    let (sin, cos) = (t * TAU).sin_cos();
                    (middle + Vec3::new(r * cos, r * sin, z), thick)
                }));
            };
            let disc = |s: &mut Shape, r: f32, z: f32| {
                s.tube(&[(middle, r), (middle + Vec3::Z * z, r)]);
            };
            s.color = brass;
            ring(&mut s, 0.12, 0.02, 0.018);
            if n == 4 {
                s.color = rgb(0.95, 0.93, 0.86);
                disc(&mut s, 0.115, 0.016);
                s.color = rgb(0.25, 0.22, 0.2);
                for i in 0..8 {
                    let out = Quat::from_rotation_z(i as f32 * TAU / 8.0) * Vec3::Y;
                    let long = if i % 2 == 0 { 0.03 } else { 0.015 };
                    let at = middle + Vec3::Z * 0.017;
                    s.tube(&[(at + out * (0.1 - long), 0.004), (at + out * 0.1, 0.004)]);
                }
                let tip = Quat::from_rotation_z(-0.7) * Vec3::Y * 0.075;
                for (tip, color) in [(tip, rgb(0.88, 0.2, 0.14)), (-tip, rgb(0.3, 0.32, 0.38))] {
                    s.color = color;
                    let at = middle + Vec3::Z * 0.026;
                    s.tube(&[(at, 0.013), (at + tip, 0.002)]);
                }
            } else {
                s.color = rgb(0.62, 0.85, 0.92);
                disc(&mut s, 0.115, 0.014);
                s.color = rgb(0.84, 0.96, 1.0);
                for r in [0.032, 0.06, 0.088] {
                    ring(&mut s, r, 0.015, 0.009);
                }
                s.blob(middle + Vec3::Z * 0.01, 0.02, [7, 11], 0.0);
            }
        }
        8 => {
            // The clock of the ship, stopped at seven minutes past three, its glass cracked.
            let middle = Vec3::new(0.0, 0.16, 0.0);
            let front = |x: f32, y: f32, z: f32| middle + Vec3::new(x, y, z);
            let tarnished = rgb(0.45, 0.4, 0.27);
            s.color = rgb(0.2, 0.14, 0.12);
            s.tube(&[(middle - Vec3::Z * 0.03, 0.165), (middle, 0.165)]);
            s.color = tarnished;
            s.tube(&curve(29, |t| {
                let (sin, cos) = (t * TAU).sin_cos();
                (front(0.135 * cos, 0.135 * sin, 0.02), 0.02)
            }));
            s.color = rgb(0.74, 0.74, 0.68);
            s.tube(&[(middle, 0.13), (front(0.0, 0.0, 0.018), 0.13)]);
            s.color = rgb(0.12, 0.11, 0.13);
            let out = |turn: f32| Quat::from_rotation_z(-turn * TAU) * Vec3::Y;
            for i in 0..12 {
                let long = if i % 3 == 0 { 0.032 } else { 0.016 };
                let (at, out) = (front(0.0, 0.0, 0.019), out(i as f32 / 12.0));
                s.tube(&[(at + out * (0.11 - long), 0.004), (at + out * 0.11, 0.004)]);
            }
            for (turn, long, thick) in [(3.12 / 12.0, 0.06, 0.008), (7.0 / 60.0, 0.095, 0.006)] {
                let at = front(0.0, 0.0, 0.028);
                s.tube(&[(at - out(turn) * 0.02, thick), (at + out(turn) * long, thick * 0.6)]);
            }
            s.blob(front(0.0, 0.0, 0.03), 0.011, [6, 9], 0.0);
            s.color = rgb(0.93, 0.96, 1.0);
            let crack = |s: &mut Shape, path: &[(f32, f32)]| {
                s.tube(&path.iter().map(|(x, y)| (front(*x, *y, 0.034), 0.0022)).collect::<Vec<_>>());
            };
            crack(&mut s, &[(-0.12, 0.03), (-0.07, 0.035), (-0.04, 0.0), (0.0, -0.05), (0.02, -0.115)]);
            crack(&mut s, &[(-0.04, 0.0), (-0.07, -0.04), (-0.09, -0.08)]);
            crack(&mut s, &[(-0.07, 0.035), (-0.05, 0.08), (-0.055, 0.11)]);
        }
        9 => {
            // The anchor with a torn rope, overgrown.
            s.color = rgb(0.23, 0.24, 0.28);
            s.tube(&[(Vec3::Y * 0.02, 0.022), (Vec3::Y * 0.33, 0.016)]);
            s.tube(&[(Vec3::new(-0.11, 0.28, 0.0), 0.014), (Vec3::new(0.11, 0.28, 0.0), 0.014)]);
            for side in [-1.0, 1.0] {
                s.blob(Vec3::new(0.115 * side, 0.28, 0.0), 0.02, [7, 11], 0.0);
                let (sin, cos) = (0.35f32).sin_cos();
                let tip = Vec3::new(0.16 * cos * side, 0.17 - 0.16 * sin, 0.0);
                s.tube(&[
                    (tip - Vec3::new(0.05 * side, 0.005, 0.0), 0.004),
                    (tip, 0.024),
                    (tip + Vec3::Y * 0.05, 0.003),
                ]);
            }
            s.tube(&curve(21, |t| {
                let a = PI + 0.35 + t * (PI - 0.7);
                (Vec3::new(0.16 * a.cos(), 0.17 + 0.16 * a.sin(), 0.0), 0.012 + 0.01 * (t * PI).sin())
            }));
            s.tube(&curve(17, |t| {
                let (sin, cos) = (t * TAU).sin_cos();
                (Vec3::new(0.03 * cos, 0.36 + 0.03 * sin, 0.0), 0.009)
            }));
            // Rust.
            s.color = rgb(0.46, 0.23, 0.13);
            for (x, y, r) in
                [(0.0, 0.2, 0.0215), (0.07, 0.28, 0.018), (0.0, 0.06, 0.025), (-0.1, 0.05, 0.024)]
            {
                s.blob(Vec3::new(x, y, 0.0), r, [8, 13], 0.2);
            }
            s.color = rgb(0.52, 0.47, 0.36);
            s.tube(&curve(17, |t| {
                let x = 0.02 + 0.13 * t;
                (Vec3::new(x, 0.35 - 0.16 * t * t, 0.03 * (t * PI).sin()), 0.011)
            }));
            s.color = rgb(0.13, 0.27, 0.2);
            for (x, y, long) in [(-0.075, 0.28, 0.13), (-0.05, 0.28, 0.08), (0.12, 0.06, 0.06)] {
                s.tube(&curve(13, |t| {
                    let sway = 0.01 * (t * 9.0 + x * 40.0).sin();
                    (Vec3::new(x + sway, y - long * t, 0.02), 0.009 * (1.0 - 0.7 * t))
                }));
            }
        }
        11 => {
            // The snuffer that put out the beacon: a sooty cone on a long handle.
            s.color = rgb(0.5, 0.42, 0.26);
            s.tube(&curve(21, |t| {
                let at = Vec3::new(-0.05 + 0.2 * t, 0.17 + 0.17 * t, 0.0);
                (at, 0.0105 + 0.002 * (t * 40.0).sin())
            }));
            s.tube(&curve(17, |t| {
                let (sin, cos) = (t * TAU).sin_cos();
                (Vec3::new(0.172 + 0.026 * cos, 0.362 + 0.026 * sin, 0.0), 0.008)
            }));
            // Black with soot at the rim, brass towards the tip.
            let cone = |s: &mut Shape, dark: f32, from: f32, to: f32| {
                s.color = rgb(0.5 * dark, 0.42 * dark, 0.26 * dark + 0.03);
                let at = |t: f32| (Vec3::new(-0.07, 0.04 + 0.19 * t, 0.0), 0.1 * (1.0 - t).powf(0.8) + 0.008);
                s.tube(&curve(6, |t| at(from + (to - from) * t)));
            };
            for (i, dark) in [0.1, 0.16, 0.3, 0.55, 0.85].into_iter().enumerate() {
                cone(&mut s, dark, i as f32 * 0.13, (i + 1) as f32 * 0.13);
            }
            cone(&mut s, 1.0, 0.65, 1.0);
            s.tube(&[(Vec3::new(-0.07, 0.17, 0.0), 0.016), (Vec3::new(-0.03, 0.19, 0.0), 0.013)]);
        }
        12 => {
            // The flame of the beacon in its cage: grey, but warm inside.
            s.color = rgb(0.2, 0.2, 0.24);
            for y in [0.012, 0.3] {
                s.tube(&[(Vec3::Y * (y - 0.012), 0.1), (Vec3::Y * (y + 0.012), 0.1)]);
            }
            s.tube(&[(Vec3::Y * 0.31, 0.085), (Vec3::Y * 0.36, 0.02)]);
            s.tube(&curve(17, |t| {
                let (sin, cos) = (t * TAU).sin_cos();
                (Vec3::new(0.028 * cos, 0.385 + 0.028 * sin, 0.0), 0.007)
            }));
            for i in 0..6 {
                let a = (i as f32 + 0.5) * TAU / 6.0;
                let at = Vec3::new(0.088 * a.cos(), 0.0, 0.088 * a.sin());
                s.tube(&[(at + Vec3::Y * 0.01, 0.007), (at + Vec3::Y * 0.3, 0.007)]);
            }
            let flame = |s: &mut Shape, size: f32, z: f32| {
                s.tube(&curve(17, |t| {
                    let r = 0.058 * (t * PI).sin().powf(0.7) * (1.0 - 0.55 * t) + 0.002;
                    (Vec3::new(0.012 * (t * 5.0).sin() * t, 0.04 + 0.2 * size * t, z), r * size)
                }));
            };
            s.color = rgb(0.42, 0.45, 0.56);
            flame(&mut s, 1.0, 0.0);
            s.color = rgb(1.0, 0.5, 0.16);
            flame(&mut s, 0.55, 0.035);
        }
        _ => {
            s.color = rgb(0.93, 0.88, 0.74);
            s.rounded_box(Vec3::new(0.008, 0.15, 0.0), Vec3::new(0.2, 0.26, 0.045), 0.008);
            s.color = rgb(0.3, 0.24, 0.42);
            for z in [-0.028, 0.028] {
                s.rounded_box(Vec3::new(0.0, 0.15, z), Vec3::new(0.215, 0.285, 0.014), 0.005);
            }
            s.tube(&[(Vec3::new(-0.105, 0.01, 0.0), 0.033), (Vec3::new(-0.105, 0.29, 0.0), 0.033)]);
            s.color = brass;
            for (x, y) in [(0.09, 0.03), (0.09, 0.27)] {
                s.rounded_box(Vec3::new(x, y, 0.036), Vec3::new(0.035, 0.035, 0.006), 0.002);
            }
            // An anchor on the cover.
            let at = |x: f32, y: f32| Vec3::new(x, 0.15 + y, 0.037);
            s.tube(&[(at(0.0, -0.06), 0.007), (at(0.0, 0.05), 0.007)]);
            s.tube(&[(at(-0.03, 0.03), 0.006), (at(0.03, 0.03), 0.006)]);
            s.tube(&curve(11, |t| {
                let a = PI * (1.1 + 0.8 * t);
                (at(0.055 * a.cos(), -0.005 + 0.055 * a.sin()), 0.006)
            }));
        }
    }
    s
}
