//! Ilk in world -4 (`bricks_world::song`): the humming over the whole land that gets louder towards the hall of ice, notes in
//! the air for those who play without sound, and the five crystals that the player plays after Ilk.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bricks_world::residents::Who;
use bricks_world::ruins::Site;
use bricks_world::song::{Heard, SONG, Song, heard, speed};
use bricks_world::sound::{Note, Sound, Stuff};
use bricks_world::story::{Deed, SINGING};

use crate::console::Console;
use crate::player::Player;
use crate::quests::Tale;
use crate::shapes;
use crate::sound::Sounds;
use crate::testhook::SimClock;
use crate::voice::Voice;
use crate::world::{Blocks, Terrain};

/// From one note to the next, and from one time to the next.
const BEAT: f32 = 0.46;
const REST: f32 = 4.5;
/// In the hall Ilk waits this long for the player.
const PATIENCE: f32 = 9.0;
/// The hall begins this far from its middle.
const INSIDE: f32 = 12.0;
/// How long a crystal shines, and a note flies.
const SHINE: f32 = 0.5;
const FLIGHT: f32 = 4.0;
/// Rose, gold, mint, blue and violet.
const COLOURS: [[f32; 3]; 5] =
    [[1.0, 0.28, 0.5], [1.0, 0.68, 0.18], [0.25, 1.0, 0.6], [0.25, 0.6, 1.0], [0.7, 0.38, 1.0]];

#[derive(Resource, Default)]
pub struct Choir {
    song: Song,
    /// The crystal that the player just touched.
    pub struck: Option<usize>,
    /// Notes still to come from Ilk: seconds until then and the crystal.
    notes: Vec<(f32, usize)>,
    rest: f32,
    /// Shining now, and for how long.
    lit: Option<(usize, f32)>,
}

#[derive(Component)]
struct Crystal(usize, Vec3);

#[derive(Component)]
struct Glow;

/// Light that stays: at Ilk's place, so that Ilk is seen through the gap, and under the roof of the hall.
#[derive(Component)]
struct Lamp;

/// A note on its way: where it goes, and its age.
#[derive(Component)]
struct Flying(Vec3, f32);

#[derive(Resource)]
struct SongParts {
    crystal: Handle<Mesh>,
    /// Dim and shining.
    colours: Vec<[Handle<StandardMaterial>; 2]>,
    note: (Handle<Mesh>, Handle<StandardMaterial>),
}

pub struct IlkPlugin;

impl Plugin for IlkPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Choir>()
            .add_systems(Startup, prepare)
            .add_systems(Update, (put_up, sing, shine, fly).chain().after(crate::player::move_player));
    }
}

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut colour = |[r, g, b]: [f32; 3], power: f32| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.35 + 0.65 * r, 0.35 + 0.65 * g, 0.35 + 0.65 * b),
            emissive: LinearRgba::rgb(r * r * power, g * g * power, b * b * power),
            perceptual_roughness: 0.15,
            ..default()
        })
    };
    let colours = COLOURS.map(|c| [0.35, 6.0].map(|power| colour(c, power))).into();
    let light = materials.add(StandardMaterial {
        base_color: Color::linear_rgb(1.1, 2.6, 2.4),
        unlit: true,
        cull_mode: None,
        ..default()
    });
    let note = (meshes.add(shapes::note()), light);
    commands.insert_resource(SongParts { crystal: meshes.add(shapes::song_crystal()), colours, note });
}

/// The crystals are there as long as the world is.
fn put_up(
    mut commands: Commands,
    blocks: Res<Blocks>,
    parts: Res<SongParts>,
    mut choir: ResMut<Choir>,
    all: Query<Entity, Or<(With<Crystal>, With<Glow>, With<Lamp>, With<Flying>)>>,
    mut seen: Local<Option<i32>>,
) {
    let world = &blocks.0;
    if seen.replace(world.generator.world) == Some(world.generator.world) {
        return;
    }
    *choir = Choir::default();
    all.iter().for_each(|e| commands.entity(e).despawn());
    for (i, c) in world.ruins.iter().flat_map(|r| &r.crystals).enumerate() {
        let at = Vec3::from(c.map(|v| v as f32)) + Vec3::new(0.5, 2.0, 0.5);
        // The deeper the note, the larger.
        let size = 1.15 - 0.08 * i as f32;
        commands.spawn((
            Mesh3d(parts.crystal.clone()),
            MeshMaterial3d(parts.colours[i][0].clone()),
            Transform::from_translation(at).with_scale(Vec3::splat(size)),
            Crystal(i, at),
        ));
        if i == 0 {
            // One light for all of them, without shadows.
            let light = PointLight { intensity: 0.0, range: 14.0, ..default() };
            commands.spawn((light, Transform::from_translation(at), Glow));
            let hall = Vec3::from(world.ruins[0].at.map(|v| v as f32)) + Vec3::new(0.5, 0.0, 0.5);
            for (place, color, intensity, range) in [
                (Vec3::new(0.0, 5.6, -31.8), Color::srgb(1.0, 0.8, 0.55), 90_000.0, 7.0),
                (Vec3::new(0.0, 8.0, -20.0), Color::srgb(0.6, 0.85, 1.0), 260_000.0, 18.0),
            ] {
                let light = PointLight { color, intensity, range, ..default() };
                commands.spawn((light, Transform::from_translation(hall + place), Lamp));
            }
        }
    }
}

/// Ilk hums from afar and sings in the hall; the player answers on the crystals.
fn sing(
    mut commands: Commands,
    clock: Res<SimClock>,
    player: Res<Player>,
    parts: Res<SongParts>,
    mut choir: ResMut<Choir>,
    mut blocks: ResMut<Blocks>,
    mut terrain: ResMut<Terrain>,
    mut tale: ResMut<Tale>,
    mut sounds: ResMut<Sounds>,
    mut console: ResMut<Console>,
    mut voice: ResMut<Voice>,
) {
    let struck = choir.struck.take();
    let Some(ruin) = blocks.0.ruins.iter().find(|r| r.site == Site::Hall) else { return };
    let (free, sung, led) = (tale.story.is_free(Who::Ilk), tale.story.is_sung(), tale.story.led);
    let me = Vec3::from(player.body.pos);
    let Some((_, [ilk, _])) = blocks.0.sibling() else { return };
    let to = Vec3::from(ilk.map(|v| v as f32)) + 0.5 - me;
    let middle = Vec3::from(ruin.at.map(|v| v as f32)) + Vec3::new(0.5, 1.0, -19.5);
    let inside = me.distance(middle) < INSIDE;
    let singing = inside && !sung;
    if let Some(i) = struck {
        choir.notes.clear();
        choir.lit = Some((i, SHINE));
        sounds.play_as(Sound::Glass, 1.0, speed(i));
        choir.rest = PATIENCE;
        if !sung {
            match choir.song.hit(i) {
                Heard::Right => {}
                Heard::Wrong => {
                    choir.rest = 1.6;
                    console.say(format!("Ilk: „{}“", SINGING[3]));
                    voice.say_words(SINGING[3]);
                }
                Heard::Round => {
                    choir.rest = 2.0;
                    sounds.play(Sound::Pick);
                    console.say(format!("Ilk: „{}“", SINGING[4]));
                    voice.say_words(SINGING[4]);
                }
                Heard::Done => {
                    tale.deeds.push(Deed::Song);
                    sounds.play_as(Sound::Break(Stuff::Stone), 1.0, 1.4);
                    sounds.play(Sound::LevelUp);
                    blocks.0.break_wall().into_iter().for_each(|c| terrain.changed(c));
                    console.say("Das Lied ist zu Ende gesungen, und die Wand vor Ilk zerspringt.".into());
                }
            }
        }
    }
    // Once free Ilk only hums in company, and between the song and the talk the hall is quiet.
    if free || sung && inside && !led {
        choir.notes.clear();
        return;
    }
    choir.rest -= clock.dt;
    if choir.rest <= 0.0 && choir.notes.is_empty() {
        let song = if singing { choir.song.now() } else { &SONG[..] };
        choir.notes = song.iter().enumerate().map(|(k, &i)| (k as f32 * BEAT, i)).collect();
        choir.rest = song.len() as f32 * BEAT + if singing { PATIENCE } else { REST };
        if !singing && !led {
            let way = Vec3::new(to.x, 0.0, to.z).normalize_or_zero();
            let side = way.cross(Vec3::Y);
            for k in 0..3 {
                let at = me
                    + way * (3.0 + 1.3 * k as f32)
                    + side * (k as f32 - 1.0) * 0.9
                    + Vec3::Y * (1.5 + 0.3 * k as f32);
                commands.spawn((
                    Mesh3d(parts.note.0.clone()),
                    MeshMaterial3d(parts.note.1.clone()),
                    Transform::from_translation(at).with_scale(Vec3::ZERO),
                    NotShadowCaster,
                    Flying(way, -0.3 * k as f32),
                ));
            }
        }
    }
    let [volume, side] = if led { [0.35, 0.0] } else { heard([to.x, to.z], player.yaw) };
    for (after, i) in std::mem::take(&mut choir.notes) {
        if after > clock.dt {
            choir.notes.push((after - clock.dt, i));
            continue;
        }
        sounds.queue.push(Note { sound: Sound::Hum, after: 0.0, speed: speed(i), volume, side });
        if singing {
            sounds.play_as(Sound::Glass, 0.6, speed(i));
            choir.lit = Some((i, SHINE));
        }
    }
}

/// The crystals hover, and the one that rings shines.
fn shine(
    clock: Res<SimClock>,
    parts: Res<SongParts>,
    mut choir: ResMut<Choir>,
    mut all: Query<(&Crystal, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>,
    mut glow: Query<(&mut PointLight, &mut Transform), (With<Glow>, Without<Crystal>)>,
) {
    if all.is_empty() {
        return;
    }
    choir.lit = choir.lit.map(|(i, left)| (i, left - clock.dt)).filter(|l| l.1 > 0.0);
    for (crystal, mut tf, mut material) in &mut all {
        let &Crystal(i, at) = crystal;
        let lit = choir.lit.filter(|l| l.0 == i);
        tf.translation = at + Vec3::Y * 0.07 * (clock.seconds * 1.1 + i as f32 * 1.3).sin();
        tf.rotation = Quat::from_rotation_y(clock.seconds * 0.15 + i as f32);
        let wanted = &parts.colours[i][lit.is_some() as usize];
        if material.0 != *wanted {
            material.0 = wanted.clone();
        }
        if let (Some((_, left)), Ok((mut light, mut place))) = (lit, glow.single_mut()) {
            light.color = Color::srgb_from_array(COLOURS[i]);
            light.intensity = 500_000.0 * left / SHINE;
            place.translation = at;
        }
    }
    if choir.lit.is_none()
        && let Ok((mut light, _)) = glow.single_mut()
        && light.intensity != 0.0
    {
        light.intensity = 0.0;
    }
}

fn fly(
    mut commands: Commands,
    clock: Res<SimClock>,
    player: Res<Player>,
    mut all: Query<(Entity, &mut Flying, &mut Transform)>,
) {
    for (e, mut note, mut tf) in &mut all {
        note.1 += clock.dt;
        let u = note.1 / FLIGHT;
        if u >= 1.0 {
            commands.entity(e).despawn();
        } else if u > 0.0 {
            tf.translation +=
                (note.0 * (1.5 + 3.5 * u) + Vec3::Y * (0.25 + 0.6 * (note.1 * 4.0).cos())) * clock.dt;
            tf.scale = Vec3::splat(1.7 * (u * std::f32::consts::PI).sin().sqrt());
            // Its flat side looks at the player.
            tf.rotation = Quat::from_rotation_y(player.yaw + 0.25 * (note.1 * 3.0).sin());
        }
    }
}
