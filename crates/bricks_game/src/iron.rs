//! Bolko's mirror image where he stands still (`bricks_world::iron`), the workshop he left with the key in it, and the key that
//! turns in his back once he is wound up.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use bricks_world::iron::{WORLD, places};
use bricks_world::residents::Who;

use crate::quests::Tale;
use crate::residents::{Bodies, Neighbour, Residents, settle};
use crate::shapes::{self, Shape, Wood, curve};
use crate::testhook::SimClock;
use crate::world::Blocks;

const BRASS: Color = Color::srgb(0.62, 0.48, 0.24);
/// He is there when the player is this close.
const NEAR: f32 = 60.0;
/// The key in his back, from the joint of the chest, and its turns per second.
const BACK: Vec3 = Vec3::new(0.0, 0.18, 0.2);
const TURNS: f32 = 0.12;

/// The workshop, with the key or without it.
#[derive(Component, PartialEq)]
struct Shop(bool);
#[derive(Component)]
struct Key;

pub struct IronPlugin;

impl Plugin for IronPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (stand.after(settle), shop, turn));
    }
}

fn stand(
    mut commands: Commands,
    blocks: Res<Blocks>,
    bodies: Res<Bodies>,
    residents: Res<Residents>,
    tale: Res<Tale>,
    player: Res<crate::player::Player>,
    mut present: Query<(Entity, &mut Neighbour)>,
) {
    let g = &blocks.0.generator;
    let housed = residents.0.iter().any(|r| r.who == Who::Iron && !r.away);
    let at = (g.world == WORLD && tale.story.has_iron() && !housed)
        .then(|| Vec3::from(places(g.seed)[0].map(|v| v as f32)) + Vec3::new(0.5, 0.0, 0.5))
        .filter(|at| at.distance(player.body.pos.into()) < NEAR);
    let he = present.iter_mut().find(|(_, n)| n.who == Who::Iron && n.post.is_some());
    let still = !tale.story.is_wound();
    match (at, he) {
        (Some(_), Some((_, mut n))) if n.still != still => n.still = still,
        (None, Some((e, _))) => commands.entity(e).despawn(),
        (Some(at), None) => {
            let mut body = Neighbour::new(Who::Iron, [0; 3], None, None);
            (body.post, body.still) = (Some(at), still);
            bodies.spawn(&mut commands, body);
        }
        _ => {}
    }
}

fn shop(
    mut commands: Commands,
    blocks: Res<Blocks>,
    tale: Res<Tale>,
    wood: Res<Wood>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<(Entity, &Shop)>,
) {
    let g = &blocks.0.generator;
    let next = (g.world == WORLD && tale.story.has_iron()).then_some(Shop(!tale.story.key));
    let mut there = false;
    for (e, s) in &old {
        there |= Some(s) == next.as_ref();
        if Some(s) != next.as_ref() {
            commands.entity(e).despawn();
        }
    }
    let Some(shop) = next.filter(|_| !there) else { return };
    let at = Vec3::from(places(g.seed)[1].map(|v| v as f32)) + Vec3::new(0.5, 0.0, 0.5);
    let mut s = workshop();
    if shop.0 {
        // On the bench, larger than in his back, to be seen from a distance.
        let lies = Transform::from_xyz(0.45, 1.2, -0.75).with_rotation(Quat::from_rotation_x(-0.35));
        s.add(&key(), lies.with_scale(Vec3::splat(1.7)));
    }
    let mesh = meshes.add(s.outward().build());
    commands.spawn((Mesh3d(mesh), MeshMaterial3d(wood.0.clone()), Transform::from_translation(at), shop));
}

fn turn(
    mut commands: Commands,
    clock: Res<SimClock>,
    tale: Res<Tale>,
    wood: Res<Wood>,
    mut meshes: ResMut<Assets<Mesh>>,
    present: Query<&Neighbour>,
    mut keys: Query<(&ChildOf, &mut Transform), With<Key>>,
) {
    for (_, mut tf) in &mut keys {
        tf.rotation = Quat::from_rotation_z(-clock.seconds * TURNS * TAU);
    }
    let Some(n) = present.iter().find(|n| n.who == Who::Iron && tale.story.is_wound()) else { return };
    let Some(&chest) = n.joints.get(1).filter(|c| !keys.iter().any(|(on, _)| on.0 == **c)) else { return };
    let mesh = Mesh3d(meshes.add(key().outward().build()));
    commands.spawn((
        mesh,
        MeshMaterial3d(wood.1.clone()),
        Transform::from_translation(BACK),
        Key,
        ChildOf(chest),
    ));
}

/// To wind him up: the shaft along +z, two rings as handle.
fn key() -> Shape {
    let mut s = Shape::at_level(1);
    s.grain = false;
    s.color = Color::srgb(0.4, 0.39, 0.38);
    s.tube(&[(Vec3::ZERO, 0.02), (Vec3::Z * 0.17, 0.02)]);
    s.color = BRASS;
    s.tube(&[(Vec3::Z * 0.13, 0.03), (Vec3::Z * 0.2, 0.03)]);
    for side in [1.0, -1.0] {
        s.tube(&curve(20, |t| {
            let a = t * TAU;
            (Vec3::new(side * (0.078 - 0.055 * a.cos()), 0.055 * a.sin(), 0.165), 0.02)
        }));
    }
    s
}

/// A wheel with teeth, flat on z = 0.
fn gear(s: &mut Shape, r: f32) {
    let ring = |r: f32, thick: f32| {
        curve(24, move |t| (Vec3::new((t * TAU).cos(), (t * TAU).sin(), 0.0) * r, thick))
    };
    s.tube(&ring(r, 0.13 * r));
    s.tube(&ring(0.2 * r, 0.09 * r));
    for i in 0..5 {
        let out = Quat::from_rotation_z(i as f32 * TAU / 5.0) * Vec3::X;
        s.tube(&[(out * 0.2 * r, 0.06 * r), (out * r, 0.07 * r)]);
    }
    let place = s.place;
    for i in 0..12 {
        s.place = place * Transform::from_rotation(Quat::from_rotation_z(i as f32 * TAU / 12.0));
        s.rounded_box(Vec3::X * 1.17 * r, Vec3::new(0.2, 0.2, 0.2) * r, 0.03 * r);
    }
    s.place = place;
}

/// Four posts, half a roof, a bench and what he no longer needed. The open side is to -z, where the player comes from.
fn workshop() -> Shape {
    let mut s = Shape::at_level(1);
    let dark = |k: f32| Color::srgb(0.27 * k, 0.21 * k, 0.18 * k);
    let posts = [(-2.5, -1.6, 2.5), (2.5, -1.6, 1.3), (-2.5, 1.5, 2.9), (2.5, 1.5, 2.9)];
    for (i, (x, z, high)) in posts.into_iter().enumerate() {
        s.color = dark(0.8);
        let lean = 0.05 * (i as f32 * 2.3).sin();
        s.tube(&[(Vec3::new(x, -0.2, z), 0.1), (Vec3::new(x + lean, high, z), 0.085)]);
    }
    s.tube(&[(Vec3::new(-2.7, 2.85, 1.5), 0.08), (Vec3::new(2.7, 2.85, 1.5), 0.08)]);
    // Roof of loose boards, the right front has come down.
    for i in 0..11 {
        let uneven = (i as f32 * 12.99).sin();
        let x = -2.6 + 0.5 * i as f32;
        if i == 6 || i == 9 {
            continue;
        }
        s.color = dark(0.95 + 0.25 * uneven);
        let long = if i > 5 { 1.5 + 0.4 * uneven } else { 3.6 + 0.2 * uneven };
        s.place = Transform::from_xyz(x, 2.98, 1.75).with_rotation(Quat::from_euler(
            EulerRot::YXZ,
            0.03 * uneven,
            -0.12 - 0.02 * uneven,
            0.0,
        ));
        s.rounded_box(Vec3::new(0.0, 0.0, -long / 2.0), Vec3::new(0.46, 0.05, long), 0.012);
    }
    for (x, z, turn) in [(1.9, -1.9, 0.5), (1.4, -1.2, -0.3), (2.3, -0.9, 1.2)] {
        s.place = Transform::from_xyz(x, 0.05, z).with_rotation(Quat::from_rotation_y(turn));
        s.rounded_box(Vec3::ZERO, Vec3::new(0.44, 0.05, 1.9), 0.012);
    }
    // Back wall, with gaps.
    for (i, y) in [0.3, 0.75, 1.2, 2.1].into_iter().enumerate() {
        let uneven = (i as f32 * 5.3).sin();
        s.color = dark(0.9 + 0.2 * uneven);
        s.place =
            Transform::from_xyz(0.1 * uneven, y, 1.5).with_rotation(Quat::from_rotation_z(0.012 * uneven));
        s.rounded_box(Vec3::ZERO, Vec3::new(5.1, 0.42, 0.05), 0.012);
    }
    s.place = Transform::IDENTITY;
    s.add(&shapes::workbench(1), Transform::from_xyz(-0.5, 0.0, -0.2));
    s.add(&shapes::workbench(1), Transform::from_xyz(0.5, 0.0, -0.2));
    s.grain = false;
    for (x, y, z, r, turn, tilt) in [
        (-1.7, 0.72, 1.25, 0.62, 0.0, -0.15),
        (-0.9, 1.62, 1.42, 0.4, 0.0, 0.0),
        (1.5, 0.42, 1.3, 0.35, 0.3, -0.2),
        (-1.6, 0.06, -0.9, 0.3, 0.0, PI / 2.0),
    ] {
        s.color = if r > 0.38 { Color::srgb(0.36, 0.27, 0.2) } else { BRASS };
        s.place =
            Transform::from_xyz(x, y, z).with_rotation(Quat::from_euler(EulerRot::YXZ, turn, tilt, 0.0));
        gear(&mut s, r);
    }
    // An arm of his that did not become good enough.
    s.place = Transform::from_xyz(-0.95, 1.02, 0.3).with_rotation(Quat::from_rotation_y(0.5));
    s.color = Color::srgb(0.4, 0.39, 0.38);
    s.tube(&[(Vec3::ZERO, 0.045), (Vec3::X * 0.36, 0.04)]);
    s.color = BRASS;
    s.tube(&[(Vec3::X * -0.03, 0.075), (Vec3::X * 0.05, 0.075)]);
    s.tube(&[(Vec3::X * 0.34, 0.055), (Vec3::X * 0.6, 0.06)]);
    s.place = Transform::IDENTITY;
    s.grain = true;
    s
}
