//! Evenings at the fire: travellers who look for a home, the party of the residents, and the smoke that shows from far
//! away that somebody is there. Who comes when is decided in `bricks_world::residents`, what counts as a place in
//! `bricks_world::beach`.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bricks_world::Generator;
use bricks_world::beach::{Fireside, fires};
use bricks_world::noise::hash2;
use bricks_world::residents::{Who, guest, party};

use crate::config::Settings;
use crate::console::Console;
use crate::guide::veil;
use crate::player::MainCamera;
use crate::quests::Tale;
use crate::residents::{Bodies, Neighbour, Residents};
use crate::sky::DayTime;
use crate::testhook::SimClock;
use crate::world::Blocks;

const LOOK_SECONDS: f32 = 0.5;
/// Height of the boards of a bench.
const BENCH: f32 = 0.485;
const PUFFS: usize = 28;
const SPARKS: usize = 16;
/// How opaque the smoke is on its way up.
const THICK: [f32; 5] = [0.2, 0.55, 0.42, 0.24, 0.08];

#[derive(Resource, Default)]
pub struct Evening {
    /// Evenings since the game was started.
    night: u32,
    dark: Option<bool>,
    pub party: bool,
    /// Who sits at the fire now.
    pub sitting: Vec<Who>,
    announced: bool,
    place: Fireside,
    /// State of the world that `place` was found in.
    seen: Option<u64>,
    wait: f32,
}

#[derive(Component)]
struct Puff(usize);
#[derive(Component)]
struct Spark(usize);
#[derive(Resource)]
struct Smoke([Handle<Mesh>; THICK.len()]);

pub struct GuestsPlugin;

impl Plugin for GuestsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Evening>()
            .add_systems(Startup, spawn)
            .add_systems(Update, (evening.before(crate::player::move_player), smoke));
    }
}

fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut material = |color: LinearRgba, alpha_mode| {
        let base = StandardMaterial { base_color: color.into(), alpha_mode, ..default() };
        // Seen through the fog, and drawn after the water.
        materials.add(StandardMaterial {
            unlit: true,
            fog_enabled: false,
            cull_mode: None,
            depth_bias: 200.0,
            ..base
        })
    };
    let grey = material(LinearRgba::rgb(0.2, 0.15, 0.12), AlphaMode::Blend);
    let glow = material(LinearRgba::rgb(9.0, 2.6, 0.4), AlphaMode::Add);
    let round = |thick: f32| {
        veil(6, 17, move |r, a| {
            let (sin, cos) = (a * std::f32::consts::TAU).sin_cos();
            (Vec3::new(cos, sin, 0.0) * r, thick * (1.0 - r * r).powi(2))
        })
    };
    let smoke = THICK.map(|t| meshes.add(round(t)));
    let hidden = || (Transform::default(), Visibility::Hidden, NotShadowCaster);
    for i in 0..PUFFS {
        commands.spawn((Mesh3d(smoke[0].clone()), MeshMaterial3d(grey.clone()), hidden(), Puff(i)));
    }
    let spark = meshes.add(round(1.0));
    for i in 0..SPARKS {
        commands.spawn((Mesh3d(spark.clone()), MeshMaterial3d(glow.clone()), hidden(), Spark(i)));
    }
    commands.insert_resource(Smoke(smoke));
}

/// Who comes and goes.
fn evening(
    mut commands: Commands,
    clock: Res<SimClock>,
    settings: Res<Settings>,
    day: Res<DayTime>,
    blocks: Res<Blocks>,
    bodies: Res<Bodies>,
    residents: Res<Residents>,
    mut now: ResMut<Evening>,
    mut tale: ResMut<Tale>,
    mut console: ResMut<Console>,
    present: Query<(Entity, &Neighbour)>,
) {
    now.wait -= clock.dt;
    if now.wait > 0.0 || clock.dt <= 0.0 || settings.orbit_view {
        return;
    }
    now.wait = LOOK_SECONDS;
    let world = &blocks.0;
    if now.seen != Some(world.changes) {
        (now.place, now.seen) = (world.fireside(), Some(world.changes));
    }
    let complete = now.place.lacks == 0;
    if tale.story.fire_lacks != now.place.lacks {
        tale.story.fire_lacks = now.place.lacks;
    }
    let dark = !(6.0..18.0).contains(&day.hours);
    let before = now.dark.replace(dark);
    if before != Some(dark) {
        now.announced = false;
        now.night += dark as u32;
        now.party = dark && before.is_some() && complete && party(&mut tale.story, &residents.0);
    }
    now.sitting = match () {
        _ if !dark || !complete => vec![],
        _ if now.party => Who::ALL.to_vec(),
        // The first night is number 1.
        _ => guest(now.night - 1, &tale.story, &residents.0).into_iter().collect(),
    };
    let home = world.generator.world == 0;
    if home && !now.announced && !now.sitting.is_empty() {
        now.announced = true;
        let beach = fires(&Generator::new(world.generator.seed, 0)).contains(&now.place.fire);
        let place = if beach { "Am Strand" } else { "An deinem Feuer" };
        console.say(match now.party {
            true => format!("{place} wird gefeiert"),
            false => format!("{place} sitzt jemand"),
        });
    }
    // Everybody has an own seat and looks at the fire.
    let [fx, _, fz] = now.place.fire;
    let seats: Vec<_> = now
        .sitting
        .iter()
        .zip(&now.place.seats)
        .filter(|_| home)
        .map(|(&who, &[x, y, z])| {
            let (dx, dz) = (fx - x, fz - z);
            let ahead =
                if dx.abs() > dz.abs() { Vec3::X * dx.signum() as f32 } else { Vec3::Z * dz.signum() as f32 };
            let at = Vec3::new(x as f32 + 0.5, y as f32 + BENCH - bodies.hip(who), z as f32 + 0.5);
            (who, (at + ahead * 0.08, (-ahead.x).atan2(-ahead.z)))
        })
        .collect();
    for (e, n) in present.iter().filter(|(_, n)| n.seat.is_some()) {
        if !seats.iter().any(|s| s.0 == n.who && Some(s.1) == n.seat) {
            commands.entity(e).despawn();
        }
    }
    for (who, seat) in seats {
        if !present.iter().any(|(_, n)| n.who == who && n.seat == Some(seat)) {
            bodies.seat(&mut commands, who, seat);
        }
    }
}

/// Rises while somebody is there, with sparks in its lower part.
fn smoke(
    clock: Res<SimClock>,
    now: Res<Evening>,
    blocks: Res<Blocks>,
    smoke: Res<Smoke>,
    camera: Single<&GlobalTransform, With<MainCamera>>,
    mut puffs: Query<(&Puff, &mut Transform, &mut Visibility, &mut Mesh3d), Without<Spark>>,
    mut sparks: Query<(&Spark, &mut Transform, &mut Visibility), Without<Puff>>,
) {
    let there = !now.sitting.is_empty() && blocks.0.generator.world == 0;
    let shown = if there { Visibility::Inherited } else { Visibility::Hidden };
    let (t, turn) = (clock.seconds, camera.rotation());
    let foot = Vec3::from(now.place.fire.map(|v| v as f32)) + Vec3::new(0.5, 0.6, 0.5);
    for (puff, mut tf, mut visible, mut mesh) in &mut puffs {
        visible.set_if_neq(shown);
        if !there {
            continue;
        }
        let r = |salt| hash2(salt, puff.0 as i32, 3) - 0.5;
        let up = (t / 26.0 + puff.0 as f32 / PUFFS as f32).fract();
        // The wind takes it along further up.
        let sway = Vec3::new((up * 7.0 + r(1) * 3.0 + t * 0.1).sin(), 0.0, (up * 6.0 + r(2) * 3.0).cos());
        let at = foot + Vec3::new(9.0 * up * up, 46.0 * up, 5.0 * up * up) + sway * 1.6 * up;
        *tf = Transform::from_translation(at)
            .with_rotation(turn * Quat::from_rotation_z(r(3) * 6.0))
            .with_scale(Vec3::splat(0.45 + 5.5 * up + r(4) * up));
        let stage = &smoke.0[((up * THICK.len() as f32) as usize).min(THICK.len() - 1)];
        if mesh.0 != *stage {
            mesh.0 = stage.clone();
        }
    }
    for (spark, mut tf, mut visible) in &mut sparks {
        visible.set_if_neq(shown);
        let r = |salt| hash2(salt, spark.0 as i32, 5) - 0.5;
        let up = (t / (3.5 + r(1)) + spark.0 as f32 / SPARKS as f32).fract();
        let swirl = up * 5.0 + r(2) * 9.0;
        let at = foot + Vec3::new(swirl.sin(), 0.0, swirl.cos()) * (0.12 + 1.1 * up) + Vec3::Y * 10.0 * up;
        let size = 0.05 * (1.0 - up) * (0.7 + 0.3 * (t * 11.0 + r(3) * 20.0).sin());
        *tf = Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(size));
    }
}
