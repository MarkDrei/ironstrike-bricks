//! Plays the computed sounds of `bricks_world::sound`: effects, the noises of the place and quiet
//! music. In the browser `window.bricksAudio` (index.html) plays them, so a slow frame never makes
//! the sound stutter; on Windows Bevy does.

use bevy::prelude::*;
use bricks_world::generate::Biome;
use bricks_world::ruins::Site;
use bricks_world::skills::SKILLS;
use bricks_world::sound::{BAR_SECONDS, Composer, Note, Sound, render};

use crate::boat::Ship;
use crate::fire::Flicker;
use crate::gfx::Graphics;
use crate::inventory::Bag;
use crate::needs::Condition;
use crate::pause::Pause;
use crate::player::{Mode, Player};
use crate::sky::{DayTime, sun_direction};
use crate::testhook::SimClock;
use crate::ui::UiClick;
use crate::world::Blocks;

/// Metres between two steps, strokes of the oars, and strokes while swimming.
const STEP: f32 = 2.0;
const STROKE: f32 = 6.0;
const SWIM: f32 = 1.8;

/// Sounds waiting to be played in this frame.
#[derive(Resource, Default)]
pub struct Sounds {
    pub queue: Vec<Note>,
    /// Loudness of `Sound::LOOPS`.
    loops: [f32; Sound::LOOPS.len()],
}

impl Sounds {
    pub fn play(&mut self, sound: Sound) {
        self.play_as(sound, 1.0, 1.0);
    }

    pub fn play_as(&mut self, sound: Sound, volume: f32, speed: f32) {
        self.queue.push(Note { sound, after: 0.0, speed, volume, side: 0.0 });
    }
}

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sounds>()
            .add_systems(PostUpdate, (listen, surroundings, music, out::send).chain());
    }
}

/// What was the case in the last frame.
#[derive(Default)]
struct Before {
    pos: Vec3,
    fall: f32,
    way: f32,
    wet: bool,
    grounded: bool,
    life: f32,
    levels: u32,
    world: i32,
    started: bool,
}

/// Effects that follow from what the player does; the others are played where they happen.
fn listen(
    mut sounds: ResMut<Sounds>,
    mut before: Local<Before>,
    player: Res<Player>,
    blocks: Res<Blocks>,
    bag: Res<Bag>,
    condition: Res<Condition>,
    click: Res<UiClick>,
    ship: Res<Ship>,
) {
    let pos = Vec3::from(player.body.pos);
    let now = Before {
        pos,
        fall: -player.body.vel[1],
        way: before.way + pos.with_y(0.0).distance(before.pos.with_y(0.0)),
        wet: blocks.water_depth(player.body.pos) > 0.0,
        grounded: player.body.on_ground,
        life: condition.needs.life,
        levels: SKILLS.iter().map(|(s, ..)| bag.skills.level(*s).0).sum(),
        world: blocks.0.generator.world,
        started: true,
    };
    let b = std::mem::replace(&mut *before, now);
    if !b.started {
        return;
    }
    let pitch = 0.9 + 0.2 * (before.way * 7.7).fract();
    let ground = pos.floor().as_ivec3() - IVec3::Y * (pos.y.fract() < 0.5) as i32;
    let stuff = blocks.0.block(ground.x, ground.y, ground.z).unwrap_or_default().stuff();
    let mut every = |metres: f32, sound: Sound, volume: f32| {
        if before.way >= metres {
            before.way = 0.0;
            sounds.play_as(sound, volume, pitch);
        }
    };
    match player.mode {
        Mode::Fly => {}
        Mode::Boat if ship.boat.is_some_and(|b| b.speed.abs() > 1.0) => every(STROKE, Sound::Row, 1.0),
        Mode::Boat => {}
        Mode::Walk if player.swimming => every(SWIM, Sound::Row, 0.6),
        Mode::Walk if player.body.on_ground => every(STEP, Sound::Step(stuff), 0.8),
        Mode::Walk => {}
    }
    if player.mode == Mode::Walk {
        if player.body.on_ground && !b.grounded && b.fall > 5.0 {
            sounds.play_as(Sound::Step(stuff), 1.0, 0.75);
        }
        if before.wet && !b.wet && b.fall > 2.0 {
            sounds.play(Sound::Splash);
        }
    }
    if before.life < b.life - 1.0 {
        sounds.play(Sound::Hurt);
    }
    if before.levels > b.levels {
        sounds.play(Sound::LevelUp);
    }
    if before.world != b.world {
        sounds.play(Sound::Travel);
    }
    if click.0.is_some() {
        sounds.play(Sound::Click);
    }
}

/// River, wind, animals and fires of the place where the player is.
fn surroundings(
    mut sounds: ResMut<Sounds>,
    clock: Res<SimClock>,
    day: Res<DayTime>,
    player: Res<Player>,
    blocks: Res<Blocks>,
    fires: Query<(&GlobalTransform, &InheritedVisibility), With<Flicker>>,
    mut wait: Local<f32>,
) {
    let at = Vec3::from(player.body.pos);
    let generator = &blocks.0.generator;
    let [x, z] = [at.x, at.z].map(|v| v.floor() as i32);
    let c = generator.column(x, z);
    let (number, biome) = blocks.0.land(x, z);
    // Away from the ground, high up or deep down, the animals and the water fade.
    let level = (1.0 - (at.y - c.height as f32).abs() / 40.0).clamp(0.0, 1.0);
    let sun = sun_direction(day.hours).y;
    let night = sun < -0.05;
    let below = number < 0;
    let green = matches!(
        biome,
        Biome::Lowland
            | Biome::Forest
            | Biome::Steppe
            | Biome::River
            | Biome::Cherry
            | Biome::Lavender
            | Biome::Lagoon
    );
    let near = |reach: f32, far: f32| (1.0 - far / reach).clamp(0.0, 1.0);
    let on = |yes: bool, much: f32| if yes { much } else { 0.0 };
    let fire = fires.iter().filter(|(_, v)| v.get()).map(|(tf, _)| tf.translation().distance(at));
    let windy = match biome {
        Biome::Mountains | Biome::Ice => 0.9,
        Biome::Snow | Biome::Desert | Biome::Crystal => 0.6,
        Biome::Mire => 0.4,
        _ => 0.2,
    };
    let targets = [
        near(28.0, c.shore.max(0.0)).powi(2) * level * 0.8,
        (windy + (at.y / 90.0).clamp(0.0, 0.5)) * 0.8,
        on(night && green && !below, 0.7 * level),
        near(11.0, fire.fold(f32::MAX, f32::min)).powi(2),
        on(below, 0.5),
    ];
    let ease = 1.0 - (-clock.dt * 1.2).exp();
    for (now, target) in sounds.loops.iter_mut().zip(targets) {
        *now += (target - *now) * ease;
    }

    *wait -= clock.dt;
    if *wait > 0.0 || clock.dt <= 0.0 {
        return;
    }
    let r = |salt: u64| bricks_world::noise::hash2(salt, clock.steps as i32, (clock.seconds * 60.0) as i32);
    let birds = [Sound::BirdA, Sound::BirdB, Sound::BirdC];
    let (call, pause) = match biome {
        _ if (green || matches!(biome, Biome::Snow | Biome::Giants)) && !below && sun > 0.0 => {
            let rare = if biome == Biome::Snow { 3.0 } else { 1.0 };
            (Some(birds[(r(1) * 2.99) as usize]), rare * (1.5 + 6.0 * r(2)))
        }
        Biome::Lowland | Biome::Forest | Biome::Snow | Biome::Gloomwood | Biome::Giants if night => {
            (Some(Sound::Owl), 14.0 + 25.0 * r(2))
        }
        Biome::Mire => (Some(Sound::Croak), 2.0 + 7.0 * r(2)),
        // The crystals ring softly.
        Biome::Crystal => (Some(Sound::Pluck), 3.0 + 8.0 * r(2)),
        _ => (None, 3.0),
    };
    *wait = pause;
    if let Some(call) = call {
        let pitch = match call {
            Sound::Pluck => [2.0, 2.25, 2.5, 3.0, 3.375][(r(4) * 4.99) as usize],
            _ => 0.9 + 0.25 * r(4),
        };
        sounds.play_as(call, (0.25 + 0.6 * r(3)) * level, pitch);
    }
}

fn music(
    mut sounds: ResMut<Sounds>,
    time: Res<Time<Real>>,
    pause: Res<Pause>,
    blocks: Res<Blocks>,
    player: Res<Player>,
    gfx: Res<Graphics>,
    mut state: Local<Option<(Composer, f32)>>,
) {
    if pause.0 {
        return;
    }
    // Begins a few seconds after the start.
    let (composer, wait) = state.get_or_insert_with(|| (Composer::new(blocks.0.generator.seed as u32), 6.0));
    *wait -= time.delta_secs().min(0.5);
    if *wait > 0.0 {
        return;
    }
    *wait += BAR_SECONDS;
    // Nothing else plays where Ilk sings.
    if blocks.0.ruin_at([player.body.pos[0], player.body.pos[2]]).is_some_and(|r| r.site == Site::Hall) {
        return;
    }
    let volume = gfx.music();
    let bar = composer.bar(blocks.0.generator.world < 0);
    sounds.queue.extend(bar.into_iter().map(|n| Note { volume: n.volume * volume, ..n }));
}

/// Loudness by the options; music has already its own.
fn loudness(sound: Sound, gfx: &Graphics) -> f32 {
    if matches!(sound, Sound::Pluck | Sound::Pad) { 1.0 } else { gfx.effects() }
}

#[cfg(target_arch = "wasm32")]
mod out {
    use bricks_world::sound::RATE;
    use wasm_bindgen::prelude::*;

    use super::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = ["window", "bricksAudio"])]
        fn add(id: u32, samples: &[f32], rate: u32);
        #[wasm_bindgen(js_namespace = ["window", "bricksAudio"])]
        fn play(id: u32, volume: f32, speed: f32, after: f32, side: f32);
        #[wasm_bindgen(js_namespace = ["window", "bricksAudio"])]
        fn repeat(id: u32, volume: f32);
        #[wasm_bindgen(js_namespace = ["window", "bricksAudio"])]
        fn pause(on: bool);
    }

    pub fn send(
        mut sounds: ResMut<Sounds>,
        gfx: Res<Graphics>,
        paused: Res<Pause>,
        mut ready: Local<usize>,
        mut told: Local<[f32; Sound::LOOPS.len()]>,
    ) {
        // One sound is computed per frame, so the start does not take longer.
        if let Some(&sound) = Sound::ALL.get(*ready) {
            add(*ready as u32, &render(sound), RATE);
            *ready += 1;
        }
        for n in sounds.queue.drain(..).filter(|n| n.sound.id() < *ready) {
            play(n.sound.id() as u32, n.volume * loudness(n.sound, &gfx), n.speed, n.after, n.side);
        }
        for (i, sound) in Sound::LOOPS.into_iter().enumerate() {
            let volume = sounds.loops[i] * gfx.effects();
            if sound.id() < *ready && ((told[i] - volume).abs() > 0.01 || volume == 0.0 && told[i] > 0.0) {
                told[i] = volume;
                repeat(sound.id() as u32, volume);
            }
        }
        if paused.is_changed() {
            pause(paused.0);
        }
    }
}

#[cfg(all(windows, not(test)))]
mod out {
    use bevy::audio::{AudioPlayer, AudioSinkPlayback, AudioSource, PlaybackMode, PlaybackSettings, Volume};
    use bricks_world::sound::wav;

    use super::*;

    #[derive(Component)]
    pub struct Repeat(usize);

    pub fn send(
        mut commands: Commands,
        mut sounds: ResMut<Sounds>,
        gfx: Res<Graphics>,
        paused: Res<Pause>,
        time: Res<Time<Real>>,
        mut assets: ResMut<Assets<AudioSource>>,
        mut ready: Local<Vec<Handle<AudioSource>>>,
        mut later: Local<Vec<Note>>,
        mut repeats: Query<(&Repeat, &mut AudioSink)>,
        sinks: Query<&AudioSink, Without<Repeat>>,
    ) {
        if let Some(&sound) = Sound::ALL.get(ready.len()) {
            let handle = assets.add(AudioSource { bytes: wav(&render(sound)).into() });
            if let Some(i) = Sound::LOOPS.iter().position(|&s| s == sound) {
                let silent = PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0));
                commands.spawn((AudioPlayer(handle.clone()), silent, Repeat(i)));
            }
            ready.push(handle);
        }
        if paused.is_changed() {
            let all = repeats.iter().map(|(_, s)| s).chain(&sinks);
            all.for_each(|s| if paused.0 { s.pause() } else { s.play() });
        }
        for (r, mut sink) in &mut repeats {
            sink.set_volume(Volume::Linear(sounds.loops[r.0] * gfx.effects()));
        }
        later.append(&mut sounds.queue);
        later.retain_mut(|n| {
            n.after -= time.delta_secs();
            if n.after > 0.0 {
                return true;
            }
            if let Some(handle) = ready.get(n.sound.id()) {
                // shortcut: sides are only heard on the web, worth more once Bevy can pan without spatial audio.
                let settings = PlaybackSettings {
                    mode: PlaybackMode::Despawn,
                    volume: Volume::Linear(n.volume * loudness(n.sound, &gfx)),
                    speed: n.speed,
                    ..default()
                };
                commands.spawn((AudioPlayer(handle.clone()), settings));
            }
            false
        });
    }
}

/// Tests, and other systems that are only used for checking the code: silent.
#[cfg(not(any(target_arch = "wasm32", all(windows, not(test)))))]
mod out {
    use super::*;

    pub fn send(mut sounds: ResMut<Sounds>, gfx: Res<Graphics>) {
        for n in sounds.queue.drain(..) {
            debug!("{:?} {} {}", n.sound, n.volume * loudness(n.sound, &gfx), render(n.sound).len());
        }
    }
}
