//! Spoken texts from `docs/story.md`: put the text id into [`Voice`] to hear `assets/voice/<id>.ogg`.
//! One voice at a time, a new one cuts off the old one. It is silent while the game is paused.
//! On the web the browser plays the file and loads it only then; the exe contains the recordings.

use bevy::prelude::*;

use crate::pause::Pause;

/// The next text to speak.
#[derive(Resource, Default)]
pub struct Voice(pub Option<&'static str>);

pub struct VoicePlugin;

impl Plugin for VoicePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Voice>().add_systems(PostUpdate, speak);
    }
}

#[cfg(target_arch = "wasm32")]
fn speak(mut voice: ResMut<Voice>, pause: Res<Pause>) {
    use std::cell::RefCell;
    thread_local!(static NOW: RefCell<Option<web_sys::HtmlAudioElement>> = const { RefCell::new(None) });
    NOW.with_borrow_mut(|now| {
        if voice.0.is_some()
            && let Some(id) = voice.0.take()
        {
            if let Some(old) = now.take() {
                let _ = old.pause();
            }
            *now = web_sys::HtmlAudioElement::new_with_src(&format!("voice/{id}.ogg")).ok();
            // Before the first click or key the browser refuses; unlike `play()` this stays quiet then.
            if let Some(new) = now {
                new.set_autoplay(true);
            }
        } else if pause.is_changed()
            && let Some(now) = now.as_ref().filter(|a| !a.ended())
        {
            let _ = if pause.0 { now.pause() } else { now.play().map(drop) };
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn speak(
    mut commands: Commands,
    mut voice: ResMut<Voice>,
    pause: Res<Pause>,
    mut sources: ResMut<Assets<AudioSource>>,
    now: Query<(Entity, Option<&AudioSink>), With<AudioPlayer>>,
) {
    if voice.0.is_some()
        && let Some(id) = voice.0.take()
    {
        for (old, _) in &now {
            commands.entity(old).despawn();
        }
        let source = sources.add(AudioSource { bytes: recording(id).into() });
        commands.spawn((AudioPlayer(source), PlaybackSettings::DESPAWN));
    } else if pause.is_changed() {
        for sink in now.iter().filter_map(|(_, sink)| sink) {
            if pause.0 { sink.pause() } else { sink.play() }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
macro_rules! recordings {
    ($($id:literal)*) => {
        fn recording(id: &str) -> &'static [u8] {
            match id {
                $($id => include_bytes!(concat!("../../../assets/voice/", $id, ".ogg")),)*
                _ => unreachable!("no recording {id}"),
            }
        }
    };
}
#[cfg(not(target_arch = "wasm32"))]
recordings!("brief_1" "brief_2" "brief_3" "brief_4" "brief_5" "brief_6"
    "faehrmann_1" "faehrmann_2" "faehrmann_3" "faehrmann_4" "traum");
