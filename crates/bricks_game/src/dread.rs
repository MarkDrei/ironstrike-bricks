//! What unease does to eyes and ears: a dark edge that beats with the heart, whispers, and in the end shades at the
//! edge of the view that are not there. None of it harms (user decision 2027-01-01).

use bevy::light::NotShadowCaster;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bricks_world::needs::{FULL, PHANTOMS, TENSE};
use bricks_world::noise::hash2;
use bricks_world::sound::{Note, Sound};

use crate::beasts::{BeastParts, state};
use crate::needs::Condition;
use crate::player::{Mode, Player, move_player};
use crate::sound::Sounds;
use crate::testhook::SimClock;
use crate::world::Blocks;

/// A shade that is not there: its age, and since when it goes away.
#[derive(Component, Default)]
pub struct Phantom {
    age: f32,
    /// Seconds it was looked at.
    seen: f32,
    gone: f32,
}

#[derive(Component)]
struct Edge;

/// Seconds to appear and to go.
const FADE: f32 = 0.7;
/// Gone as soon as the player looks straight at it (cosine) for this long, or comes this close.
const STRAIGHT: f32 = 0.975;
const GLANCE: f32 = 0.3;
const CLOSE: f32 = 7.0;
const STAYS: f32 = 7.0;

pub struct DreadPlugin;

impl Plugin for DreadPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn).add_systems(Update, (feel, haunt).after(move_player));
    }
}

fn spawn(mut commands: Commands) {
    let size = Val::Percent(100.0);
    commands.spawn((
        Node { position_type: PositionType::Absolute, width: size, height: size, ..default() },
        BackgroundGradient::default(),
        // Behind the bars and buttons.
        GlobalZIndex(-1),
        Visibility::Hidden,
        Edge,
    ));
}

fn feel(
    clock: Res<SimClock>,
    condition: Res<Condition>,
    mut sounds: ResMut<Sounds>,
    edge: Single<(&mut BackgroundGradient, &mut Visibility), With<Edge>>,
    // Seconds since the last beat, and until the next whisper.
    mut beat: Local<f32>,
    mut whisper: Local<f32>,
) {
    // 0 where it begins, 1 at the worst.
    let much = (condition.needs.unease - TENSE) / (FULL - TENSE);
    let (mut gradient, mut visible) = edge.into_inner();
    visible.set_if_neq(if much > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
    if much <= 0.0 || clock.dt <= 0.0 {
        return;
    }
    *beat += clock.dt;
    if *beat > 1.25 - 0.6 * much {
        *beat = 0.0;
        sounds.play_as(Sound::Heart, 0.25 + 0.6 * much, 1.0);
    }
    *whisper -= clock.dt;
    if *whisper < 0.0 {
        let r = |salt: u64| hash2(salt, clock.steps as i32, 7);
        *whisper = 7.0 + 16.0 * r(1) * (1.5 - much);
        let (volume, side) = (0.15 + 0.5 * much, r(2) * 1.8 - 0.9);
        sounds.queue.push(Note { sound: Sound::Whisper, after: 0.0, speed: 0.85 + 0.3 * r(3), volume, side });
    }
    let dark = |a: f32| Color::srgba(0.015, 0.0, 0.04, a);
    let pulse = 0.12 * much * (-*beat * 5.0).exp();
    let stops = vec![
        ColorStop::percent(dark(0.0), 62.0 - 32.0 * much - 30.0 * pulse),
        ColorStop::percent(dark(0.35 + 0.6 * much), 108.0),
    ];
    *gradient = RadialGradient::new(UiPosition::CENTER, RadialGradientShape::FarthestCorner, stops).into();
}

fn haunt(
    mut commands: Commands,
    clock: Res<SimClock>,
    condition: Res<Condition>,
    player: Res<Player>,
    blocks: Res<Blocks>,
    parts: Res<BeastParts>,
    mut phantoms: Query<(Entity, &mut Phantom, &mut Transform, &mut MeshTag)>,
    mut wait: Local<f32>,
) {
    if clock.dt <= 0.0 {
        return;
    }
    let eye = Vec3::from(player.body.pos);
    let ahead = Vec2::new(-player.yaw.sin(), -player.yaw.cos());
    for (e, mut p, mut tf, mut tag) in &mut phantoms {
        let to = (tf.translation - eye).xz();
        p.age += clock.dt;
        if to.normalize_or_zero().dot(ahead) > STRAIGHT {
            p.seen += clock.dt;
        }
        if p.gone > 0.0 || p.seen > GLANCE || to.length() < CLOSE || p.age > STAYS {
            p.gone += clock.dt;
        }
        if p.gone > FADE || to.length() > 60.0 {
            commands.entity(e).despawn();
            continue;
        }
        tf.translation.y += 0.07 * clock.dt * (p.age * 2.3).cos();
        tag.value = state(0.0, 0.0, (1.0 - p.age / FADE).max(p.gone / FADE));
    }
    *wait -= clock.dt;
    if condition.needs.unease < PHANTOMS || *wait > 0.0 || player.mode == Mode::Fly || !phantoms.is_empty() {
        return;
    }
    let r = |salt: u64| hash2(salt, clock.steps as i32, 11);
    // Tries again soon where nobody can stand.
    *wait = 0.5;
    let side = if r(1) < 0.5 { -1.0 } else { 1.0 };
    let at = eye.xz() + Vec2::from_angle(side * (0.45 + 0.3 * r(2))).rotate(ahead) * (11.0 + 8.0 * r(3));
    let [x, z] = at.to_array().map(|v| v.floor() as i32);
    let y = blocks.0.generator.height(x, z) + 1;
    let free = |y| blocks.0.block(x, y, z).is_some_and(|b| !b.is_solid());
    if y < 1 || !free(y) || !free(y + 1) || (y as f32 - eye.y).abs() > 8.0 {
        return;
    }
    *wait = 9.0 + 16.0 * r(4);
    let to = eye.xz() - at;
    let tf = Transform::from_xyz(at.x, y as f32 + 0.1, at.y)
        .with_rotation(Quat::from_rotation_y((-to.x).atan2(-to.y)));
    let e = commands.spawn((tf, Visibility::default(), NotShadowCaster, Phantom::default())).id();
    parts.phantom(&mut commands, e);
}
