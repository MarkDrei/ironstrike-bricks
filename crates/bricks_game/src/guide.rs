//! Shows the way to the chosen task: a compass at the top, a pillar of light at the place, and now
//! and then a swarm of lights that flies ahead. It keeps quiet while the player walks the right way.

use std::f32::consts::{FRAC_PI_4, PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bricks_world::story::Goal;

use crate::config::Settings;
use crate::gfx::Graphics;
use crate::player::{MainCamera, Player};
use crate::quests::{Button, Tale};
use crate::style::{self, DIM, GOLD, TEXT, halo};
use crate::testhook::SimClock;
use crate::ui::Clickable;
use crate::world::Blocks;

const WIDTH: f32 = 280.0;
/// Half of the directions that fit on the compass.
const SPAN: f32 = 1.35;
/// The swarm: lights, seconds of a flight, pause between flights, metres.
const LIGHTS: usize = 14;
const FLIGHT: f32 = 2.6;
const EVERY: f32 = 8.0;
const AHEAD: f32 = 15.0;
/// The pillar disappears this close to the place.
const NEAR: f32 = 5.0;
/// The ferryman is seen from further away, and the light would go right through him.
const NEAR_FERRYMAN: f32 = 14.0;

#[derive(Component)]
struct Compass;
/// A letter or tick at this bearing, clockwise from north.
#[derive(Component)]
struct Bearing(f32);
#[derive(Component)]
struct Needle;
#[derive(Component)]
struct Title;
#[derive(Component)]
struct Pillar;
#[derive(Component)]
struct Ring;
#[derive(Component)]
struct Light(usize);

pub struct GuidePlugin;

impl Plugin for GuidePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn)
            .add_systems(Update, (compass, pillar, swarm).after(crate::player::move_player));
    }
}

/// A flat mesh of rows and columns with its own brightness at every point.
fn veil(rows: usize, columns: usize, at: impl Fn(f32, f32) -> (Vec3, f32)) -> Mesh {
    let points = (0..rows).flat_map(|i| (0..columns).map(move |j| (i, j)));
    let (positions, colors): (Vec<_>, Vec<_>) = points
        .map(|(i, j)| at(i as f32 / (rows - 1) as f32, j as f32 / (columns - 1) as f32))
        .map(|(p, a)| (p.to_array(), [1.0, 1.0, 1.0, a]))
        .unzip();
    let c = columns as u32;
    let quads = (0..rows as u32 - 1).flat_map(|i| (0..c - 1).map(move |j| i * c + j));
    let indices = quads.flat_map(|a| [a, a + c, a + 1, a + 1, a + c, a + c + 1]).collect();
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut glow = |power: f32| {
        materials.add(StandardMaterial {
            base_color: Color::linear_rgb(1.0 * power, 0.55 * power, 0.14 * power),
            alpha_mode: AlphaMode::Add,
            unlit: true,
            fog_enabled: false,
            cull_mode: None,
            // Drawn after the water.
            depth_bias: 200.0,
            ..default()
        })
    };
    let soft = |x: f32| (1.0 - (x * 2.0 - 1.0).abs()).powi(2);
    // Unit width, turned towards the viewer.
    let pillar = veil(12, 9, |h, x| (Vec3::new(x - 0.5, h * 30.0, 0.0), soft(x) * (1.0 - h).powi(2)));
    let ring = veil(7, 33, |r, a| {
        let (sin, cos) = (a * TAU).sin_cos();
        (Vec3::new(cos, 0.0, sin) * (0.6 + 0.4 * r), soft(r))
    });
    let light = veil(6, 17, |r, a| {
        let (sin, cos) = (a * TAU).sin_cos();
        (Vec3::new(cos, sin, 0.0) * r, (1.0 - r).powi(3) + if r < 0.25 { 0.6 } else { 0.0 })
    });
    let hidden = || (Transform::default(), Visibility::Hidden, NotShadowCaster);
    commands.spawn((Mesh3d(meshes.add(pillar)), MeshMaterial3d(glow(0.9)), hidden(), Pillar));
    commands.spawn((Mesh3d(meshes.add(ring)), MeshMaterial3d(glow(1.6)), hidden(), Ring));
    let (light, shine) = (meshes.add(light), glow(3.5));
    for i in 0..LIGHTS {
        commands.spawn((Mesh3d(light.clone()), MeshMaterial3d(shine.clone()), hidden(), Light(i)));
    }

    let centred = Node {
        position_type: PositionType::Absolute,
        top: Val::Px(6.0),
        width: Val::Percent(100.0),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: Val::Px(2.0),
        ..default()
    };
    commands.spawn((centred, Visibility::Hidden, Compass)).with_children(|root| {
        let strip = Node { width: Val::Px(WIDTH), height: Val::Px(24.0), ..default() };
        root.spawn(strip).with_children(|strip| {
            for i in 0..8 {
                let name = ["N", "·", "O", "·", "S", "·", "W", "·"][i];
                let color = if i % 2 == 0 { TEXT } else { DIM };
                strip.spawn((
                    style::text(name, 15.0, color),
                    halo(),
                    TextLayout::justify(Justify::Center),
                    Node { position_type: PositionType::Absolute, width: Val::Px(20.0), ..default() },
                    Bearing(i as f32 * FRAC_PI_4),
                ));
            }
            strip.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(5.0),
                    width: Val::Px(11.0),
                    height: Val::Px(11.0),
                    border_radius: BorderRadius::all(Val::Px(2.5)),
                    ..default()
                },
                UiTransform::from_rotation(Rot2::degrees(45.0)),
                BackgroundColor(GOLD),
                BoxShadow::new(GOLD.with_alpha(0.7), Val::ZERO, Val::ZERO, Val::Px(1.0), Val::Px(8.0)),
                Needle,
            ));
        });
        root.spawn((
            style::text("", 13.0, GOLD),
            halo(),
            Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)), ..default() },
            Clickable,
            Name::new("quests"),
            Button::List,
            Title,
        ));
    });
}

/// Difference of two directions, -PI..PI.
fn turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// Place of the chosen task in the world where the player is.
fn goal(tale: &Tale, blocks: &Blocks) -> Option<Vec2> {
    let place = tale.quest()?.place.map(Vec2::from)?;
    (blocks.0.generator.world == 0).then_some(place)
}

fn compass(
    settings: Res<Settings>,
    gfx: Res<Graphics>,
    player: Res<Player>,
    blocks: Res<Blocks>,
    tale: Res<Tale>,
    mut root: Single<&mut Visibility, With<Compass>>,
    mut marks: Query<(&Bearing, &mut Node, &mut TextColor), Without<Needle>>,
    needle: Single<(&mut Node, &mut Visibility), (With<Needle>, Without<Compass>)>,
    mut title: Single<&mut Text, With<Title>>,
) {
    let show = !settings.orbit_view && !tale.open();
    root.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
    // Yaw turns left, bearings turn right.
    let facing = -player.yaw;
    for (mark, mut node, mut color) in &mut marks {
        let x = turn(facing, mark.0) / SPAN;
        node.left = Val::Px(WIDTH / 2.0 * (1.0 + x) - 10.0);
        // Fades out towards the ends.
        node.display = if x.abs() < 1.0 { Display::Flex } else { Display::None };
        color.0.set_alpha((1.4 - 1.4 * x.abs()).clamp(0.0, 0.95));
    }
    let here = Vec3::from(player.body.pos).xz();
    let to = goal(&tale, &blocks).map(|g| g - here);
    let (mut node, mut visible) = needle.into_inner();
    let on = to.is_some() && gfx.guide() < 2;
    visible.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    let mut line = tale.quest().map(|q| q.title.clone()).unwrap_or_default();
    if let Some(to) = to {
        let x = (turn(facing, to.x.atan2(-to.y)) / SPAN).clamp(-1.0, 1.0);
        node.left = Val::Px(WIDTH / 2.0 * (1.0 + x) - 5.5);
        line += &format!("  ·  {:.0} m", to.length());
    } else if tale.quest().is_some_and(|q| q.place.is_some()) {
        line += "  ·  in der Heimat";
    }
    title.set_if_neq(Text(line));
}

fn pillar(
    clock: Res<SimClock>,
    settings: Res<Settings>,
    gfx: Res<Graphics>,
    blocks: Res<Blocks>,
    tale: Res<Tale>,
    camera: Single<&GlobalTransform, With<MainCamera>>,
    pillar: Single<(&mut Transform, &mut Visibility), (With<Pillar>, Without<Ring>)>,
    ring: Single<(&mut Transform, &mut Visibility), With<Ring>>,
) {
    let (mut tf, mut visible) = pillar.into_inner();
    let (mut ring, mut ring_visible) = ring.into_inner();
    let eye = camera.translation();
    let place = goal(&tale, &blocks).filter(|_| gfx.guide() == 0 && !settings.orbit_view);
    let far = place.map_or(0.0, |p| p.distance(eye.xz()));
    let ferryman = tale.quest().is_some_and(|q| q.goal == Goal::Ferryman);
    let near = if ferryman { NEAR_FERRYMAN } else { NEAR };
    let now = if far > near { Visibility::Inherited } else { Visibility::Hidden };
    visible.set_if_neq(now);
    ring_visible.set_if_neq(now);
    let Some(p) = place else { return };
    let ground = blocks.0.generator.height(p.x.floor() as i32, p.y.floor() as i32) + 1;
    let foot = Vec3::new(p.x, ground.max(0) as f32 + 0.08, p.y);
    let to = eye - foot;
    // Slim nearby, never thinner than a few pixels far away.
    let grow = ((far - near) / 8.0).clamp(0.0, 1.0);
    let width = (0.9 + 0.012 * far) * grow * (1.0 + 0.08 * (clock.seconds * 1.7).sin());
    *tf = Transform::from_translation(foot)
        .with_rotation(Quat::from_rotation_y(to.x.atan2(to.z)))
        .with_scale(Vec3::new(width, 0.4 + 0.6 * grow, 1.0));
    // Rings spread on the ground.
    let t = (clock.seconds / 2.4).fract();
    let size = (0.5 + 2.2 * t) * (1.0 - t).powf(0.35);
    *ring = Transform::from_translation(foot).with_scale(Vec3::new(size, 1.0, size));
}

/// Height of the ground (or water) around a height, if there is any close by.
fn ground(blocks: &Blocks, at: Vec3) -> f32 {
    let [x, y, z] = at.to_array().map(|v| v.floor() as i32);
    let full =
        |y: i32| blocks.0.block(x, y, z).is_some_and(|b| !b.is_free() || b == bricks_world::Block::Water);
    (y - 6..=y + 4).rev().find(|&y| full(y) && !full(y + 1)).map_or(at.y, |y| y as f32 + 1.0)
}

fn swarm(
    clock: Res<SimClock>,
    settings: Res<Settings>,
    gfx: Res<Graphics>,
    player: Res<Player>,
    blocks: Res<Blocks>,
    tale: Res<Tale>,
    camera: Single<&GlobalTransform, With<MainCamera>>,
    mut lights: Query<(&Light, &mut Transform, &mut Visibility)>,
    // Start of the flight and its curve on the ground.
    mut flight: Local<(f32, [Vec2; 3])>,
) {
    let feet = Vec3::from(player.body.pos);
    let to = goal(&tale, &blocks).map(|g| g - feet.xz());
    let ahead = Vec2::new(-player.yaw.sin(), -player.yaw.cos());
    let wanted = to.filter(|to| {
        gfx.guide() == 0 && !settings.orbit_view && !tale.open() && to.length() > 9.0 && {
            // Whoever walks the right way needs no help.
            let walking = Vec2::new(player.body.vel[0], player.body.vel[2]).length() > 1.0;
            !(walking && ahead.angle_to(*to).abs() < 0.5)
        }
    });
    let mut age = clock.seconds - flight.0;
    if let Some(to) = wanted.filter(|_| age > EVERY || flight.1 == [Vec2::ZERO; 3] && age > 2.0) {
        // Starts in sight and bends towards the place.
        let end = to.normalize() * to.length().min(AHEAD);
        *flight = (clock.seconds, [ahead * 2.2, ahead * 6.0, end].map(|p| p + feet.xz()));
        age = 0.0;
    }
    let [a, b, c] = flight.1;
    for (&Light(i), mut tf, mut visible) in &mut lights {
        let t = (age - i as f32 * 0.07) / FLIGHT;
        let flying = (0.0..1.0).contains(&t) && flight.1 != [Vec2::ZERO; 3] && gfx.guide() == 0;
        visible.set_if_neq(if flying { Visibility::Inherited } else { Visibility::Hidden });
        if !flying {
            continue;
        }
        let u = t * t * (3.0 - 2.0 * t);
        let p = a.lerp(b, u).lerp(b.lerp(c, u), u);
        // Each light circles a little around the path.
        let swing = clock.seconds * 3.1 + i as f32 * 2.4;
        let p = p + Vec2::new(swing.sin(), (swing * 1.3).cos()) * 0.28;
        let place = Vec3::new(p.x, feet.y, p.y);
        let y = ground(&blocks, place) + 0.9 + 0.25 * (swing * 0.8).sin();
        let seen = tf.translation.y;
        // Glide over steps instead of jumping.
        let y = if t < 0.03 { y } else { seen + (y - seen) * (1.0 - (-clock.dt * 9.0).exp()) };
        tf.translation = place.with_y(y);
        tf.rotation = camera.rotation();
        // The first one leads, the others are its tail.
        let size = 0.17 * (1.0 - 0.05 * i as f32) * (t * PI).sin().sqrt();
        tf.scale = Vec3::splat(size.max(0.001));
    }
}
