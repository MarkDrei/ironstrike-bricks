//! Breaking and placing blocks: aim (crosshair or touch point), hold until the block's break time
//! has passed, then it pops away; right click or a short tap places the selected block. Also draws the crosshair and the highlight on the aimed block.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bricks_world::physics::raycast;

use crate::config::Settings;
use crate::hotbar::{BLOCKS, Hotbar};
use crate::player::{Controls, MainCamera, Player};
use crate::touch::TouchState;
use crate::world::{Blocks, Terrain};

/// How far the player reaches, in metres (= blocks).
pub const REACH: f32 = 5.0;
const POP_SECONDS: f32 = 0.35;

#[derive(Resource)]
pub struct Mining {
    /// Blocks break this many times faster (console).
    pub factor: f32,
    target: Option<[i32; 3]>,
    seconds: f32,
    /// Blocks broken so far (reported to the tests).
    pub broken: u32,
    pub placed: u32,
}

impl Default for Mining {
    fn default() -> Self {
        Self { factor: 1.0, target: None, seconds: 0.0, broken: 0, placed: 0 }
    }
}

#[derive(Component)]
struct Highlight;

#[derive(Component)]
struct Crosshair;

/// A broken block hopping up and shrinking away.
#[derive(Component)]
struct Pop(f32);

pub struct MiningPlugin;

impl Plugin for MiningPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Mining>()
            .add_systems(Startup, spawn)
            .add_systems(Update, (mine.after(crate::player::move_player), pop));
    }
}

fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_length(1.01))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgba(0.0, 0.0, 0.0, 0.15),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        })),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
        Highlight,
    ));
    commands.spawn((
        Text::new("+"),
        TextFont::from_font_size(28.0),
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.8)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(50.0),
            margin: UiRect { left: Val::Px(-8.0), top: Val::Px(-18.0), ..default() },
            ..default()
        },
        Visibility::Hidden,
        Crosshair,
    ));
}

fn mine(
    mut commands: Commands,
    controls: Res<Controls>,
    settings: Res<Settings>,
    touch: Res<TouchState>,
    player: Res<Player>,
    hotbar: Res<Hotbar>,
    window: Single<&Window, With<PrimaryWindow>>,
    clock: Res<crate::testhook::SimClock>,
    mut blocks: ResMut<Blocks>,
    mut terrain: ResMut<Terrain>,
    mut state: ResMut<Mining>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut highlight: Single<
        (&mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>),
        With<Highlight>,
    >,
    mut crosshair: Single<&mut Visibility, (With<Crosshair>, Without<Highlight>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (cam, cam_tf) = *camera;
    let pc = !touch.seen && !settings.orbit_view && settings.cam.is_none();
    **crosshair = if pc { Visibility::Inherited } else { Visibility::Hidden };

    // PC aims through the screen centre all the time; touch only while a finger holds still.
    let ray = match controls.hold_at.or(controls.tap_at) {
        // The camera's picture may be smaller than the window (graphics option).
        Some(p) => cam
            .viewport_to_world(
                cam_tf,
                p / window.size() * cam.logical_viewport_size().unwrap_or(window.size()),
            )
            .ok()
            .map(|r| (r.origin, *r.direction)),
        None if pc => Some((cam_tf.translation(), *cam_tf.forward())),
        None => None,
    };
    let hit = ray.and_then(|(o, d)| {
        raycast(o.to_array(), d.to_array(), REACH, |x, y, z| {
            blocks.0.block(x, y, z).is_some_and(|b| b.is_solid())
        })
    });
    let target = hit.map(|(block, _)| block);
    let mining = controls.mine || controls.hold_at.is_some();

    if (controls.place || controls.tap_at.is_some())
        && let Some((_, free)) = hit
        && blocks.0.block(free[0], free[1], free[2]).is_some_and(|b| !b.is_solid())
        && !player.body.overlaps(free)
        && blocks.0.set(free[0], free[1], free[2], BLOCKS[hotbar.selected])
    {
        terrain.changed(free);
        state.placed += 1;
    }

    if target != state.target || !mining {
        state.seconds = 0.0;
    }
    state.target = target;
    let (tf, vis, mat) = &mut *highlight;
    let Some(t) = target else {
        **vis = Visibility::Hidden;
        return;
    };
    **vis = Visibility::Inherited;
    tf.translation = Vec3::new(t[0] as f32 + 0.5, t[1] as f32 + 0.5, t[2] as f32 + 0.5);

    let block = blocks.0.block(t[0], t[1], t[2]).unwrap_or_default();
    let need = block.break_seconds();
    if mining && need.is_some() {
        state.seconds += clock.dt * state.factor;
    }
    let progress = need.map_or(0.0, |n| (state.seconds / n).min(1.0));
    if let Some(mut m) = materials.get_mut(&mat.0) {
        m.base_color = Color::srgba(0.0, 0.0, 0.0, 0.15 + 0.5 * progress);
    }
    if progress >= 1.0 {
        for cell in blocks.0.dig(t) {
            terrain.changed(cell);
        }
        state.seconds = 0.0;
        state.broken += 1;
        let [r, g, b] = block.srgb();
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::from_length(0.6))),
            MeshMaterial3d(materials.add(Color::srgb_u8(r, g, b))),
            Transform::from_translation(tf.translation),
            NotShadowCaster,
            Pop(0.0),
        ));
    }
}

fn pop(
    mut commands: Commands,
    clock: Res<crate::testhook::SimClock>,
    mut pops: Query<(Entity, &mut Pop, &mut Transform)>,
) {
    for (e, mut p, mut tf) in &mut pops {
        p.0 += clock.dt;
        let t = p.0 / POP_SECONDS;
        if t >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        // Hop up 0.5 m and shrink to nothing.
        tf.translation.y += clock.dt * 3.0 * (1.0 - t);
        tf.scale = Vec3::splat(1.0 - t);
    }
}
