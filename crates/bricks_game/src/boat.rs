//! The rowing boat: board it from nearby, row it, and cross into parallel worlds with it.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bricks_world::boat::engraving;
use bricks_world::{Boat, Skill, World};

use crate::console::Console;
use crate::gfx::Graphics;
use crate::inventory::Bag;
use crate::player::{Controls, Mode, Player};
use crate::quests::Tale;
use crate::save::Loaded;
use crate::shapes::{self, Wood};
use crate::sky::{DayTime, sun_direction};
use crate::testhook::SimClock;
use crate::world::{Blocks, Terrain};

/// How far away the boat can be boarded, and land can be stepped on.
const REACH: f32 = 5.0;
/// A new boat may appear this far away.
const LAUNCH_REACH: f32 = 10.0;
/// A boat further away than this may be replaced by a new one.
const LEFT_BEHIND: f32 = 40.0;
/// Standing height in the boat.
const DECK: f32 = 0.05;
/// Metres for one unit of practice.
const METRES_ROWING: f32 = 15.0;
/// Whoever swims at least this high calls the boat; divers do not.
const CALL_HEIGHT: f32 = -2.5;
/// The hull stays this far from the banks when changing worlds.
const TRAVEL_SHORE: f32 = -2.0;

#[derive(Resource, Default)]
pub struct Ship {
    pub boat: Option<Boat>,
    /// The boat button does something here.
    pub usable: bool,
    /// A change of worlds is possible here: (one down, one up).
    pub passage: [bool; 2],
    /// So many times the light did not reach far enough: the fog closes, and it is the same world.
    pub lost: u32,
}

/// An oar on this side (-1 left, 1 right).
#[derive(Component)]
struct Oar(f32);
#[derive(Component)]
struct Hull;
/// In the bow, lined by Knut Ballast.
#[derive(Component)]
struct Chest;
#[derive(Component)]
struct Lantern;
#[derive(Component)]
struct Glass;
/// The numerals in the glass, in the colour for worlds below home or for the others.
#[derive(Component)]
struct Numerals {
    below: bool,
}

impl Ship {
    /// Put the boat on the water in front of the player.
    pub fn launch(&mut self, player: &Player, world: &World) -> Result<(), String> {
        // One boat for now: the old one disappears, so nobody has to fetch it from far away.
        let near = |b: Boat| Vec2::from(b.pos).distance(Vec3::from(player.body.pos).xz()) < LEFT_BEHIND;
        if self.boat.is_some_and(near) {
            return Err("Dein Boot liegt schon im Wasser".into());
        }
        self.place(player, world)
    }

    /// Like `launch`, but moves a boat that is already there.
    pub fn place(&mut self, player: &Player, world: &World) -> Result<(), String> {
        let [x, _, z] = player.body.pos;
        let ahead = [x - player.yaw.sin() * 2.0, z - player.yaw.cos() * 2.0];
        let boat = Boat::launch(ahead, player.yaw, LAUNCH_REACH, &|x, z| world.navigable(x, z));
        self.boat = Some(boat.ok_or(format!("Kein freies Wasser im Umkreis von {LAUNCH_REACH} m"))?);
        Ok(())
    }
}

pub struct BoatPlugin;

impl Plugin for BoatPlugin {
    fn build(&self, app: &mut App) {
        let boat = app.world().resource::<Loaded>().0.boat;
        let boat = boat.map(|[x, z, yaw]| Boat { pos: [x, z], yaw, speed: 0.0 });
        app.insert_resource(Ship { boat, ..default() }).add_systems(Startup, spawn).add_systems(
            Update,
            (
                sail.after(crate::touch::read_touches).before(crate::player::move_player),
                show.after(sail),
                (engrave, line).after(sail),
            ),
        );
    }
}

fn spawn(
    mut commands: Commands,
    wood: Res<Wood>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let glass = materials.add(StandardMaterial {
        base_color: Color::srgb(0.3, 0.32, 0.36),
        cull_mode: None,
        ..default()
    });
    let hull = (Mesh3d(meshes.add(shapes::boat())), MeshMaterial3d(wood.0.clone()));
    commands.spawn((hull, Transform::default(), Visibility::Hidden, Hull)).with_children(|hull| {
        hull.spawn((
            Mesh3d(meshes.add(shapes::lantern_glass())),
            MeshMaterial3d(glass),
            Transform::from_translation(shapes::LANTERN),
            NotShadowCaster,
            Glass,
        ));
        for (below, color) in
            [(false, Color::linear_rgb(0.2, 0.18, 0.17)), (true, Color::linear_rgb(1.25, 0.012, 0.01))]
        {
            let ink = StandardMaterial { base_color: color, unlit: true, cull_mode: None, ..default() };
            let ink = materials.add(ink);
            hull.spawn((
                Mesh3d::default(),
                MeshMaterial3d(ink),
                Transform::from_translation(shapes::LANTERN),
                Visibility::Hidden,
                NotShadowCaster,
                Numerals { below },
            ));
        }
        hull.spawn((Mesh3d::default(), MeshMaterial3d(wood.0.clone()), Chest));
        let oar = meshes.add(shapes::oar());
        for side in [-1.0, 1.0] {
            hull.spawn((
                Mesh3d(oar.clone()),
                MeshMaterial3d(wood.0.clone()),
                Transform::from_xyz(side * 0.8, 0.47, 0.25),
                Oar(side),
            ));
        }
        hull.spawn((
            PointLight { color: Color::srgb(1.0, 0.7, 0.35), range: 22.0, radius: 0.1, ..default() },
            Transform::from_translation(shapes::LANTERN - Vec3::Y * 0.36),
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
    mut bag: ResMut<Bag>,
    mut console: ResMut<Console>,
    tale: Res<Tale>,
) {
    let p = &mut *player;
    let world = &mut blocks.0;
    let feet = p.body.pos;
    let here = [feet[0], feet[2]];
    let near = ship.boat.is_some_and(|b| Vec3::new(b.pos[0], 0.0, b.pos[1]).distance(feet.into()) < REACH);
    let calls = p.swimming && feet[1] > CALL_HEIGHT && ship.boat.is_some();
    ship.usable = p.mode == Mode::Boat || p.mode == Mode::Walk && (near || calls);

    if controls.boat && ship.usable {
        if p.mode == Mode::Boat {
            p.mode = Mode::Walk;
            p.body.vel = [0.0; 3];
            // Without land in reach the player jumps into the water.
            p.body.pos = world.landing(here, REACH).unwrap_or(feet);
        } else {
            // It may lie anywhere, or on land by now: whoever swims always gets it.
            let water = |x, z| world.navigable(x, z);
            if !near || !ship.boat.is_some_and(|b| b.floats(&water)) {
                match Boat::launch(here, p.yaw, LAUNCH_REACH, &water) {
                    Some(boat) => ship.boat = Some(boat),
                    None => console.say("Hier ist zu wenig freies Wasser für dein Boot".into()),
                }
            }
            if ship.boat.is_some_and(|b| b.floats(&water)) {
                p.mode = Mode::Boat;
            }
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
        let start = Vec2::from(boat.pos);
        boat.step(
            m.y * bag.skills.factor(Skill::Rowing),
            m.x,
            world.generator.current(x, z),
            clock.dt,
            &|x, z| world.navigable(x, z),
        );
        if m.y != 0.0 {
            let way = start.distance(boat.pos.into());
            bag.practise(Skill::Rowing, way / METRES_ROWING, &mut console);
        }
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
        if let Err(why) = tale.story.crosses(number, number + go) {
            console.say(why.into());
            ship.lost += 1;
            return;
        }
        world.enter(number + go);
        terrain.clear(&mut commands);
    }
}

/// The chest shows its linings.
fn line(
    tale: Res<Tale>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut chest: Single<&mut Mesh3d, With<Chest>>,
    mut shown: Local<Option<u32>>,
) {
    let now = tale.story.linings;
    if shown.replace(now) != Some(now) {
        chest.0 = meshes.add(shapes::boat_chest(now));
    }
}

/// The lantern shows the world, and below that how far its light reaches.
fn engrave(
    blocks: Res<Blocks>,
    tale: Res<Tale>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut numerals: Query<(&Numerals, &mut Mesh3d, &mut Visibility)>,
    mut shown: Local<Option<(i32, [i32; 2])>>,
) {
    let now = (blocks.0.generator.world, tale.story.reach());
    if shown.replace(now) == Some(now) {
        return;
    }
    let all = engraving(now.0, now.1);
    let both = all.iter().filter(|(_, big, _)| !big).count() == 2;
    for (n, mut mesh, mut visible) in &mut numerals {
        let mine = all.iter().filter(|(below, ..)| *below == n.below);
        let signs: Vec<_> = mine
            .map(|(below, big, text)| {
                let side = if !both {
                    0.0
                } else if *below {
                    -0.058
                } else {
                    0.058
                };
                let (at, height) =
                    if *big { (Vec2::new(0.0, 0.07), 0.19) } else { (Vec2::new(side, -0.147), 0.085) };
                (text.clone(), at, height)
            })
            .collect();
        visible.set_if_neq(if signs.is_empty() { Visibility::Hidden } else { Visibility::Inherited });
        if !signs.is_empty() {
            mesh.0 = meshes.add(shapes::numerals(&signs));
        }
    }
}

fn show(
    ship: Res<Ship>,
    clock: Res<SimClock>,
    day: Res<DayTime>,
    gfx: Res<Graphics>,
    mut hull: Single<(&mut Transform, &mut Visibility), With<Hull>>,
    mut oars: Query<(&Oar, &mut Transform), Without<Hull>>,
    mut stroke: Local<f32>,
    mut lantern: Single<&mut PointLight, With<Lantern>>,
    blocks: Res<Blocks>,
    tale: Res<Tale>,
    glass: Single<&MeshMaterial3d<StandardMaterial>, With<Glass>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut flame: Local<Option<LinearRgba>>,
) {
    let Some(boat) = ship.boat else { return };
    let (tf, vis) = &mut *hull;
    **vis = Visibility::Inherited;
    let t = clock.seconds;
    tf.translation = Vec3::new(boat.pos[0], (t * 1.7).sin() * 0.02, boat.pos[1]);
    tf.rotation = Quat::from_euler(EulerRot::YXZ, boat.yaw, (t * 1.3).sin() * 0.012, (t * 0.9).sin() * 0.02);
    // The oars dip and pull back in time with the speed; at rest they lie on the water.
    let power = (boat.speed / 4.0).clamp(-1.0, 1.0);
    *stroke += clock.dt * 4.2 * power;
    for (oar, mut tf) in &mut oars {
        let pull = stroke.sin() * 0.55 * power.abs();
        let dip = -0.27 + 0.2 * power.abs() * stroke.cos().max(0.0);
        // The left oar is the right one turned around.
        let base = if oar.0 < 0.0 { std::f32::consts::PI } else { 0.0 };
        tf.rotation = Quat::from_rotation_y(base - oar.0 * pull) * Quat::from_rotation_z(dip);
    }
    // Lit from dusk to dawn.
    let dark = sun_direction(day.hours).y < 0.15;
    // The flame shows how far the boat gets.
    let (glow, color, power) = match tale.story.reach() {
        [-4, _] if blocks.0.generator.world < 0 => ([5.4, 2.0, 4.4], [1.0, 0.74, 0.94], 240_000.0),
        [-3, _] if blocks.0.generator.world < 0 => ([1.6, 5.2, 4.6], [0.7, 1.0, 0.95], 230_000.0),
        [-2, _] if blocks.0.generator.world < 0 => ([2.0, 0.5, 6.0], [0.72, 0.5, 1.0], 200_000.0),
        [low, _] if low < 0 && blocks.0.generator.world < 0 => ([0.25, 1.6, 6.0], [0.4, 0.7, 1.0], 200_000.0),
        [_, 0] => ([0.0; 3], [0.0; 3], 0.0),
        [_, 1] => ([4.0, 1.7, 0.25], [1.0, 0.7, 0.35], 130_000.0),
        [_, 3] => ([6.0, 5.2, 3.6], [1.0, 0.88, 0.66], 210_000.0),
        _ => ([6.0, 0.8, 0.04], [1.0, 0.5, 0.2], 240_000.0),
    };
    let glow = LinearRgba::from_f32_array_no_alpha(glow);
    if *flame != Some(glow)
        && let Some(mut glass) = materials.get_mut(&glass.0)
    {
        (*flame, glass.emissive) = (Some(glow), glow);
    }
    lantern.color = Color::srgb_from_array(color);
    lantern.intensity = if dark { power } else { 0.0 };
    lantern.shadow_maps_enabled = dark && power > 0.0 && gfx.fire_shadows();
}
