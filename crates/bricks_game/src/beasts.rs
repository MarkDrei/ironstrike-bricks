//! Creatures of the worlds below home: when they appear, how they move and look, and what happens
//! when the player dies. Their behaviour is in `bricks_world::creatures`, fighting in `mining.rs`.

use std::collections::HashMap;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bricks_world::creatures::{Creature, Kind, limit, pick};
use bricks_world::noise::hash2;
use bricks_world::sound::Sound;

use crate::console::Console;
use crate::fire::Flicker;
use crate::needs::Condition;
use crate::player::Mode;
use crate::shapes::{self, Wood};
use crate::sky::{DayTime, sun_direction};
use crate::sound::Sounds;
use crate::testhook::SimClock;
use crate::voice::Voice;
use crate::world::{Blocks, Travel};

/// One tries to appear this often.
const SPAWN_SECONDS: f32 = 1.5;
/// Creatures appear at this distance, never in the light of a fire.
const NEAREST: f32 = 14.0;
const FURTHEST: f32 = 28.0;
const FORGET: f32 = 55.0;
const LIGHT_REACH: f32 = 9.0;
const FADE_SECONDS: f32 = 0.5;

#[derive(Component)]
pub struct Beast(pub Creature);

/// Defeated: shrinks away.
#[derive(Component)]
pub struct Fading(pub f32);

#[derive(Resource)]
pub struct BeastParts {
    bodies: HashMap<Kind, (Mesh3d, MeshMaterial3d<StandardMaterial>)>,
    eyes: HashMap<Kind, (Mesh3d, MeshMaterial3d<StandardMaterial>)>,
}

impl BeastParts {
    pub fn spawn(&self, commands: &mut Commands, creature: Creature) {
        let kind = creature.kind;
        commands
            .spawn((
                self.bodies[&kind].clone(),
                Transform::from_translation(creature.body.pos.into()),
                Beast(creature),
            ))
            .with_children(|b| {
                b.spawn((self.eyes[&kind].clone(), NotShadowCaster));
            });
    }
}

pub struct BeastsPlugin;

impl Plugin for BeastsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(Update, (appear, live.after(crate::player::move_player), pose, fade).chain());
    }
}

fn setup(
    mut commands: Commands,
    wood: Res<Wood>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let jelly = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 1.0, 1.0, 0.82),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.15,
        reflectance: 0.6,
        ..default()
    });
    let mut glow =
        |r, g, b| materials.add(StandardMaterial { emissive: LinearRgba::rgb(r, g, b), ..default() });
    let eyes = [
        (Kind::Slime, glow(0.02, 0.02, 0.02), shapes::eyes(0.42, 0.33, 0.13, 0.055)),
        (Kind::Shade, glow(9.0, 1.2, 1.6), shapes::eyes(1.52, 0.2, 0.08, 0.035)),
        (Kind::Golem, glow(8.0, 3.6, 0.6), shapes::eyes(1.55, 0.27, 0.11, 0.05)),
    ];
    let bodies = [
        (Kind::Slime, jelly, shapes::slime()),
        (Kind::Shade, wood.0.clone(), shapes::shade()),
        (Kind::Golem, wood.0.clone(), shapes::golem()),
    ];
    let mut part = |(kind, material, mesh)| (kind, (Mesh3d(meshes.add(mesh)), MeshMaterial3d(material)));
    commands.insert_resource(BeastParts {
        bodies: bodies.into_iter().map(&mut part).collect(),
        eyes: eyes.into_iter().map(&mut part).collect(),
    });
}

/// Whether a visible fire or torch shines here.
fn lit(at: Vec3, lights: &Query<(&GlobalTransform, &InheritedVisibility), With<Flicker>>) -> bool {
    lights.iter().any(|(tf, visible)| visible.get() && tf.translation().distance(at) < LIGHT_REACH)
}

fn appear(
    mut commands: Commands,
    parts: Res<BeastParts>,
    clock: Res<SimClock>,
    day: Res<DayTime>,
    blocks: Res<Blocks>,
    player: Res<crate::player::Player>,
    beasts: Query<(Entity, &Beast)>,
    lights: Query<(&GlobalTransform, &InheritedVisibility), With<Flicker>>,
    mut wait: Local<f32>,
    mut tries: Local<i32>,
    mut home: Local<Option<i32>>,
) {
    let world = &blocks.0;
    let number = world.generator.world;
    // Nobody follows into another world.
    if home.replace(number).is_some_and(|before| before != number) {
        for (e, _) in &beasts {
            commands.entity(e).despawn();
        }
        return;
    }
    let me = Vec3::from(player.body.pos);
    for (e, b) in &beasts {
        if me.distance(b.0.body.pos.into()) > FORGET {
            commands.entity(e).despawn();
        }
    }
    *wait += clock.dt;
    let night = sun_direction(day.hours).y < 0.0;
    if *wait < SPAWN_SECONDS || beasts.iter().len() >= limit(number, night) || player.mode == Mode::Fly {
        return;
    }
    *wait = 0.0;
    *tries += 1;
    let r = |salt: u64| hash2(world.generator.seed ^ salt, *tries, clock.steps as i32);
    let (angle, far) = (r(1) * 6.3, NEAREST + r(2) * (FURTHEST - NEAREST));
    let (x, z) = ((me.x + angle.sin() * far).floor() as i32, (me.z + angle.cos() * far).floor() as i32);
    let y = world.generator.height(x, z) + 1;
    let at = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
    let free = (0..2).all(|up| world.block(x, y + up, z).is_some_and(|b| !b.is_solid()));
    if y < 0 || !free || lit(at, &lights) {
        return;
    }
    if let Some(kind) = pick(number, night, r(3)) {
        parts.spawn(&mut commands, Creature::new(kind, at.to_array(), number, *tries as u64));
    }
}

fn live(
    clock: Res<SimClock>,
    mut beasts: Query<&mut Beast>,
    lights: Query<(&GlobalTransform, &InheritedVisibility), With<Flicker>>,
    mut condition: ResMut<Condition>,
    mut console: ResMut<Console>,
    mut sounds: ResMut<Sounds>,
    mut voice: ResMut<Voice>,
    mut travel: Travel,
) {
    if clock.dt <= 0.0 {
        return;
    }
    // Flying is only for testing: nobody hunts then.
    let prey = (travel.player.mode != Mode::Fly).then_some(travel.player.body.pos);
    let mut damage = 0.0;
    for mut beast in &mut beasts {
        let c = &mut beast.0;
        let lit = lit(c.body.pos.into(), &lights);
        let [x, y, z] = c.body.pos;
        let depth = travel.blocks.water_depth([x, y + 0.5, z]);
        let depth = if depth > 0.0 { depth + 0.5 } else { 0.0 };
        let blocks = &travel.blocks;
        let stood = c.body.on_ground;
        damage += c.step(clock.dt, prey, lit, depth, &|x, y, z| blocks.solid(x, y, z));
        if c.kind == Kind::Slime && stood && c.body.vel[1] > 3.0 {
            let far = Vec3::from(c.body.pos).distance(travel.player.body.pos.into());
            sounds.play_as(Sound::Hop, (1.0 - far / 18.0).max(0.0), 1.0);
        }
    }
    if damage > 0.0 && condition.needs.hit(damage) {
        // Dying only ends a bad dream; the bag stays as it is.
        condition.needs.wake();
        condition.eyelids = 1.0;
        travel.go_home();
        sounds.play(Sound::Dream);
        console.say("Du schreckst hoch. Es war nur ein böser Traum ...".into());
        voice.say("traum");
    }
}

fn pose(clock: Res<SimClock>, mut beasts: Query<(&Beast, &mut Transform)>) {
    let t = clock.seconds;
    for (Beast(c), mut tf) in &mut beasts {
        tf.translation = c.body.pos.into();
        tf.rotation = tf.rotation.slerp(Quat::from_rotation_y(c.yaw), (clock.dt * 8.0).min(1.0));
        // A hit squeezes the body for a moment.
        let hurt = c.stagger * 1.2;
        tf.scale = match c.kind {
            // Long while flying up, flat after landing.
            Kind::Slime => {
                let stretch = (c.body.vel[1] * 0.04).clamp(-0.2, 0.3) + (t * 3.0).sin() * 0.04 - hurt;
                Vec3::new(1.0 - stretch * 0.5, 1.0 + stretch, 1.0 - stretch * 0.5)
            }
            _ => Vec3::new(1.0 + hurt * 0.3, 1.0 - hurt * 0.3, 1.0 + hurt * 0.3),
        };
        match c.kind {
            Kind::Shade => tf.translation.y += 0.12 + 0.08 * (t * 2.3 + c.body.pos[0]).sin(),
            Kind::Golem if c.body.vel[0].hypot(c.body.vel[2]) > 0.1 => {
                tf.rotation *= Quat::from_rotation_z((t * 6.0).sin() * 0.06);
            }
            _ => {}
        }
    }
}

fn fade(
    mut commands: Commands,
    clock: Res<SimClock>,
    mut fading: Query<(Entity, &mut Fading, &mut Transform)>,
) {
    for (e, mut f, mut tf) in &mut fading {
        f.0 += clock.dt;
        if f.0 >= FADE_SECONDS {
            commands.entity(e).despawn();
        }
        let left = (1.0 - f.0 / FADE_SECONDS).max(0.01);
        tf.scale = Vec3::new(2.0 - left, left, 2.0 - left);
    }
}
