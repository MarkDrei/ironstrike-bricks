//! The rowing boat: call it to nearby water, row it, and cross into parallel worlds with it.

use bevy::prelude::*;
use bricks_world::Boat;

use crate::gfx::Graphics;
use crate::player::{Controls, Mode, Player};
use crate::save::Loaded;
use crate::sky::{DayTime, sun_direction};
use crate::testhook::SimClock;
use crate::world::{Blocks, Terrain};

/// How far away the boat can be called to the water, and land can be stepped on.
const REACH: f32 = 5.0;
/// Standing height in the boat.
const DECK: f32 = 0.05;
/// The hull stays this far from the banks when changing worlds.
const TRAVEL_SHORE: f32 = -2.0;

#[derive(Resource, Default)]
pub struct Ship {
    pub boat: Option<Boat>,
    /// The boat button does something here.
    pub usable: bool,
    /// A change of worlds is possible here: (one down, one up).
    pub passage: [bool; 2],
}

#[derive(Component)]
struct Hull;
#[derive(Component)]
struct Lantern;

pub struct BoatPlugin;

impl Plugin for BoatPlugin {
    fn build(&self, app: &mut App) {
        let boat = app.world().resource::<Loaded>().0.boat;
        let boat = boat.map(|[x, z, yaw]| Boat { pos: [x, z], yaw, speed: 0.0 });
        app.insert_resource(Ship { boat, ..default() }).add_systems(Startup, spawn).add_systems(
            Update,
            (sail.after(crate::touch::read_touches).before(crate::player::move_player), show.after(sail)),
        );
    }
}

fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let wood = materials.add(StandardMaterial {
        base_color: Color::srgb(0.42, 0.27, 0.15),
        perceptual_roughness: 0.9,
        ..default()
    });
    let dark = materials.add(StandardMaterial {
        base_color: Color::srgb(0.27, 0.17, 0.1),
        perceptual_roughness: 0.9,
        ..default()
    });
    let glow = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::rgb(14.0, 7.0, 1.6),
        ..default()
    });
    // (size, centre, material); the bow points to -z.
    let parts = [
        ([1.3, 0.12, 2.9], [0.0, -0.01, 0.0], &wood),
        ([0.14, 0.5, 2.9], [0.7, 0.12, 0.0], &dark),
        ([0.14, 0.5, 2.9], [-0.7, 0.12, 0.0], &dark),
        ([1.3, 0.5, 0.14], [0.0, 0.12, 1.42], &dark),
        ([1.1, 0.55, 0.4], [0.0, 0.15, -1.6], &dark),
        ([0.6, 0.6, 0.4], [0.0, 0.2, -1.95], &dark),
        ([1.3, 0.08, 0.35], [0.0, 0.3, 0.9], &wood),
        ([0.08, 0.9, 0.08], [0.0, 0.85, -1.95], &dark),
        ([0.2, 0.24, 0.2], [0.0, 1.4, -1.95], &glow),
    ];
    commands.spawn((Transform::default(), Visibility::Hidden, Hull)).with_children(|hull| {
        for ([x, y, z], centre, material) in parts {
            hull.spawn((
                Mesh3d(meshes.add(Cuboid::new(x, y, z))),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(centre.into()),
            ));
        }
        hull.spawn((
            PointLight { color: Color::srgb(1.0, 0.7, 0.35), range: 22.0, radius: 0.1, ..default() },
            Transform::from_xyz(0.0, 1.75, -1.95),
            Lantern,
        ));
    });
}

fn sail(
    mut commands: Commands,
    controls: Res<Controls>,
    clock: Res<SimClock>,
    mut blocks: ResMut<Blocks>,
    mut terrain: ResMut<Terrain>,
    mut player: ResMut<Player>,
    mut ship: ResMut<Ship>,
) {
    let p = &mut *player;
    let world = &mut blocks.0;
    let feet = p.body.pos;
    let here = [feet[0], feet[2]];
    let launch = || Boat::launch(here, p.yaw, REACH, &|x, z| world.navigable(x, z));
    // Only close to the water level can a boat be reached.
    ship.usable = p.mode == Mode::Boat || (p.mode == Mode::Walk && feet[1] < 4.0 && launch().is_some());

    if controls.boat && ship.usable {
        if p.mode == Mode::Boat {
            p.mode = Mode::Walk;
            p.body.vel = [0.0; 3];
            // Without land in reach the player jumps into the water.
            p.body.pos = world.landing(here, REACH).unwrap_or(feet);
        } else {
            ship.boat = launch();
            p.mode = Mode::Boat;
        }
    }
    ship.passage = [false; 2];
    if p.mode != Mode::Boat {
        return;
    }
    let Some(boat) = &mut ship.boat else {
        p.mode = Mode::Walk;
        return;
    };
    let (x, z) = (boat.pos[0].floor() as i32, boat.pos[1].floor() as i32);
    if clock.dt > 0.0 {
        let before = boat.yaw;
        let m = controls.movement.clamp(Vec2::NEG_ONE, Vec2::ONE);
        boat.step(m.y, m.x, world.generator.current(x, z), clock.dt, &|x, z| world.navigable(x, z));
        // The view turns with the boat, looking around stays free.
        p.yaw += boat.yaw - before;
    }
    p.body.pos = [boat.pos[0], DECK, boat.pos[1]];
    p.body.vel = [0.0; 3];

    let number = world.generator.world;
    let natural = world.generator.shore(x, z) < TRAVEL_SHORE;
    ship.passage = [-1, 1].map(|d| natural && world.is_clear_in(number + d, x, z));
    let go = controls.travel;
    if go != 0 && ship.passage[(go > 0) as usize] {
        world.enter(number + go);
        terrain.clear(&mut commands);
    }
}

fn show(
    ship: Res<Ship>,
    clock: Res<SimClock>,
    day: Res<DayTime>,
    gfx: Res<Graphics>,
    mut hull: Single<(&mut Transform, &mut Visibility), With<Hull>>,
    mut lantern: Single<&mut PointLight, With<Lantern>>,
) {
    let Some(boat) = ship.boat else { return };
    let (tf, vis) = &mut *hull;
    **vis = Visibility::Inherited;
    let t = clock.seconds;
    tf.translation = Vec3::new(boat.pos[0], (t * 1.7).sin() * 0.02, boat.pos[1]);
    tf.rotation = Quat::from_euler(EulerRot::YXZ, boat.yaw, (t * 1.3).sin() * 0.012, (t * 0.9).sin() * 0.02);
    // Lit from dusk to dawn.
    let dark = sun_direction(day.hours).y < 0.15;
    lantern.intensity = if dark { 160_000.0 } else { 0.0 };
    lantern.shadow_maps_enabled = dark && gfx.fire_shadows();
}
