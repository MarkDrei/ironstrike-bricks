//! What is left of Marla's ship (`bricks_world::wreck`): the piece that lies on a bank, the board in Marla's home with
//! everything that was found, and the compass that points to the start.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use bricks_world::wreck::{BOARD, FINDS, find_place};

use crate::config::Settings;
use crate::player::Player;
use crate::quests::Tale;
use crate::shapes::{Shape, Wood, curve};
use crate::style::{GOLD, PANEL};
use crate::testhook::SimClock;
use crate::world::{Blocks, Start};

/// The boards are looked for this often.
const LOOK_SECONDS: f32 = 0.5;
/// Pieces on a bank are larger, to be seen from a distance.
const LYING: f32 = 1.7;

/// The piece with this number.
#[derive(Component)]
struct Lying(usize);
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
            .add_systems(Update, (lie, hang, point).after(crate::player::move_player));
    }
}

fn spawn(mut commands: Commands) {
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

/// The piece that is searched for, among splinters of the ship.
fn lie(
    mut commands: Commands,
    blocks: Res<Blocks>,
    tale: Res<Tale>,
    wood: Res<Wood>,
    mut meshes: ResMut<Assets<Mesh>>,
    lying: Query<(Entity, &Lying)>,
) {
    let g = &blocks.0.generator;
    let next = tale.story.wreck.next().filter(|n| FINDS[*n].world == g.world);
    let mut there = false;
    for (e, l) in &lying {
        there |= Some(l.0) == next;
        if Some(l.0) != next {
            commands.entity(e).despawn();
        }
    }
    let Some(n) = next.filter(|_| !there) else { return };
    let mut s = Shape::at_level(1);
    s.add(&piece(n), Transform::from_xyz(0.0, 0.08, 0.0).with_scale(Vec3::splat(LYING)));
    s.color = Color::srgb(0.42, 0.3, 0.2);
    for (x, z, turn, long) in [(-0.5, 0.1, 0.5, 1.3), (0.45, -0.3, -0.7, 1.0), (0.1, 0.5, 1.5, 0.8)] {
        s.place = Transform::from_xyz(x, 0.04, z).with_rotation(Quat::from_rotation_y(turn));
        s.rounded_box(Vec3::ZERO, Vec3::new(0.2, 0.06, long), 0.02);
    }
    let at = Vec3::from(find_place(g.seed, n).map(|v| v as f32)) + Vec3::new(0.5, 0.0, 0.5);
    commands.spawn((
        Mesh3d(meshes.add(s.outward().build())),
        MeshMaterial3d(wood.0.clone()),
        Transform::from_translation(at).with_rotation(Quat::from_rotation_y(0.4)),
        Lying(n),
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
    mut shown: Local<(usize, Vec<bricks_world::wreck::Hanging>)>,
) {
    *wait -= clock.dt;
    if *wait > 0.0 {
        return;
    }
    *wait = LOOK_SECONDS;
    let now = (tale.story.wreck.hung, blocks.0.boards());
    if *shown == now {
        return;
    }
    old.iter().for_each(|e| commands.entity(e).despawn());
    if !now.1.is_empty() {
        let mesh = meshes.add(board(now.0));
        for hanging in &now.1 {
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

/// The board on the wall at z = 0, seen from +z.
fn board(hung: usize) -> Mesh {
    let mut s = Shape::at_level(1);
    s.color = Color::srgb(0.7, 0.53, 0.35);
    for i in 0..5 {
        s.rounded_box(Vec3::new(0.0, 0.24 + 0.38 * i as f32, 0.03), Vec3::new(3.9, 0.375, 0.04), 0.01);
    }
    s.color = Color::srgb(0.34, 0.22, 0.14);
    for y in [0.05, 1.95] {
        s.rounded_box(Vec3::new(0.0, y, 0.05), Vec3::new(4.0, 0.1, 0.09), 0.02);
    }
    for x in [-1.95, 1.95] {
        s.rounded_box(Vec3::new(x, 1.0, 0.05), Vec3::new(0.1, 1.9, 0.09), 0.02);
    }
    // The river, painted from end to end.
    s.grain = false;
    s.color = Color::srgb(0.28, 0.5, 0.62);
    s.surface(2, 41, |i, j| {
        let x = (j as f32 / 40.0 - 0.5) * 3.76;
        let y = 0.92 + 0.13 * (x * 2.6).sin() + 0.05 * (x * 6.1).cos();
        Vec3::new(x, y + (0.5 - i as f32) * 0.13, 0.053)
    });
    let front = |p: Vec2, z: f32| p.extend(z);
    for (n, spot) in SPOTS.into_iter().enumerate() {
        // A pale label shows that something is still missing here.
        s.color = Color::srgb(0.9, 0.84, 0.68);
        let tilt = 0.06 * (n as f32 * 2.4).sin();
        s.place = Transform::from_translation(front(spot, 0.055)).with_rotation(Quat::from_rotation_z(tilt));
        let tall = if n == 1 { 0.62 } else { 0.42 };
        s.rounded_box(Vec3::new(0.0, tall / 2.0 - 0.17, 0.0), Vec3::new(0.38, tall, 0.008), 0.003);
        s.place = Transform::IDENTITY;
        s.color = Color::srgb(0.8, 0.2, 0.16);
        let pin = spot + Vec2::Y * (tall - 0.2);
        s.blob(front(pin, 0.075), 0.022, [6, 9], 0.0);
        if n < hung {
            s.add(&piece(n), Transform::from_translation(front(spot - Vec2::Y * 0.12, 0.15)));
        }
        // The thread from find to find.
        if n > 0 && n < hung {
            let last = SPOTS[n - 1] + Vec2::Y * if n == 2 { 0.42 } else { 0.22 };
            s.tube(&curve(9, |t| {
                let sag = 0.05 * (t * PI).sin();
                (front(last.lerp(pin, t) - Vec2::Y * sag, 0.08), 0.006)
            }));
        }
    }
    // Trude's message.
    if hung > FINDS.len() {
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

/// One of `FINDS`, about 30 cm tall; stands on its origin and is seen from +z.
fn piece(n: usize) -> Shape {
    let mut s = Shape::at_level(1);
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
        1 => {
            // Berta: a wooden woman with a blue dress, golden hair and a very innocent look.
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
            s.color = brass;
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
            s.color = rgb(0.13, 0.12, 0.2);
            for side in [-1.0, 1.0] {
                s.blob(Vec3::new(0.026 * side, 0.515, 0.074), 0.011, [6, 9], 0.0);
            }
            s.color = rgb(0.78, 0.25, 0.25);
            s.tube(&curve(7, |t| {
                let x = (t - 0.5) * 0.04;
                (Vec3::new(x, 0.478 + 9.0 * x * x, 0.072), 0.005)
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
