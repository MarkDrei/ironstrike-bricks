//! Spoken texts from `docs/story.md`: `Voice::say` plays `assets/voice/<id>.ogg`.
//! One voice at a time, a new one cuts off the old one. It is silent while the game is paused.
//! On the web the browser plays the file and loads it only then; the exe contains the recordings.

#[cfg(all(windows, not(test)))]
use bevy::audio::Volume;
use bevy::prelude::*;

#[cfg(any(target_arch = "wasm32", all(windows, not(test))))]
use crate::gfx::Graphics;
#[cfg(target_arch = "wasm32")]
use crate::pause::Pause;

/// What to do next: speak a text, or (`Some(None)`) be silent.
#[derive(Resource, Default)]
pub struct Voice(pub Option<Option<&'static str>>);

impl Voice {
    pub fn say(&mut self, id: &'static str) {
        self.0 = Some(Some(id));
    }

    pub fn hush(&mut self) {
        self.0 = Some(None);
    }
}

pub struct VoicePlugin;

impl Plugin for VoicePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Voice>();
        // Tests are silent, they look at what is to be said.
        #[cfg(any(target_arch = "wasm32", all(windows, not(test))))]
        app.add_systems(PostUpdate, speak);
    }
}

#[cfg(target_arch = "wasm32")]
fn speak(mut voice: ResMut<Voice>, pause: Res<Pause>, gfx: Res<Graphics>) {
    use std::cell::RefCell;
    thread_local!(static NOW: RefCell<Option<web_sys::HtmlAudioElement>> = const { RefCell::new(None) });
    NOW.with_borrow_mut(|now| {
        if voice.0.is_some()
            && let Some(id) = voice.0.take()
        {
            if let Some(old) = now.take() {
                let _ = old.pause();
            }
            // New texts may still be without one.
            let id = id.filter(|id| bricks_world::console::has_voice(id));
            *now = id.and_then(|id| web_sys::HtmlAudioElement::new_with_src(&format!("voice/{id}.ogg")).ok());
            // Before the first click or key the browser refuses; unlike `play()` this stays quiet then.
            if let Some(new) = now {
                new.set_volume(gfx.effects() as f64);
                new.set_autoplay(true);
            }
        } else if pause.is_changed()
            && let Some(now) = now.as_ref().filter(|a| !a.ended())
        {
            let _ = if pause.0 { now.pause() } else { now.play().map(drop) };
        } else if gfx.is_changed()
            && let Some(now) = now
        {
            now.set_volume(gfx.effects() as f64);
        }
    });
}

/// The voice, unlike the other sounds.
#[cfg(all(windows, not(test)))]
#[derive(Component)]
struct Speaking;

#[cfg(all(windows, not(test)))]
fn speak(
    mut commands: Commands,
    mut voice: ResMut<Voice>,
    gfx: Res<Graphics>,
    mut sources: ResMut<Assets<AudioSource>>,
    mut now: Query<(Entity, Option<&mut AudioSink>), With<Speaking>>,
) {
    if voice.0.is_some()
        && let Some(id) = voice.0.take()
    {
        for (old, _) in &now {
            commands.entity(old).despawn();
        }
        // New texts may still be without one.
        if let Some(bytes) = id.and_then(recording) {
            let source = sources.add(AudioSource { bytes: bytes.into() });
            let settings = PlaybackSettings::DESPAWN.with_volume(Volume::Linear(gfx.effects()));
            commands.spawn((AudioPlayer(source), settings, Speaking));
        }
    } else if gfx.is_changed() {
        for mut sink in now.iter_mut().filter_map(|(_, sink)| sink) {
            sink.set_volume(Volume::Linear(gfx.effects()));
        }
    }
    // Pausing is done for all sounds in `sound.rs`.
}

#[cfg(all(windows, not(test)))]
macro_rules! recordings {
    ($($id:literal)*) => {
        fn recording(id: &str) -> Option<&'static [u8]> {
            match id {
                $($id => Some(include_bytes!(concat!("../../../assets/voice/", $id, ".ogg"))),)*
                _ => None,
            }
        }
    };
}
#[cfg(all(windows, not(test)))]
recordings!("brief_1" "brief_2" "brief_3" "brief_4" "brief_5" "brief_6" "brief_7" "brief_8"
    "faehrmann_1" "faehrmann_2" "faehrmann_3" "faehrmann_licht" "faehrmann_4" "faehrmann_5" "faehrmann_6"
    "faehrmann_7" "traum");
