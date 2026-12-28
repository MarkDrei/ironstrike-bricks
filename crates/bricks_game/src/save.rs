//! Loads the game at start and saves it by itself. Web: localStorage; Windows: a text file next to
//! the program. Test mode does neither unless started with `save`.

use bevy::prelude::*;
use bricks_world::save::{Edits, Save};

use crate::boat::Ship;
use crate::config::Settings;
use crate::inventory::Bag;
use crate::needs::Condition;
use crate::pause::Pause;
use crate::player::{Mode, Player};
use crate::sky::DayTime;
use crate::testhook::SimClock;
use crate::world::Blocks;

/// Changed blocks are saved after one second, everything else (position, time) less often.
const EDIT_SECONDS: f32 = 1.0;
const IDLE_SECONDS: f32 = 10.0;

/// What was loaded at start (or the defaults).
#[derive(Resource, Clone, Default)]
pub struct Loaded(pub Save);

#[derive(Resource, Default)]
pub struct SaveState {
    /// Number of finished saves (reported to the tests).
    pub count: u32,
    pub failed: bool,
    since: f32,
    saved_changes: u64,
}

fn enabled(settings: &Settings) -> bool {
    settings.save || !settings.test && settings.cam.is_none()
}

/// Every explicitly chosen seed has a save of its own.
fn slot(settings: &Settings) -> String {
    settings.seed.map_or("welt".into(), |s| format!("welt-{s}"))
}

pub fn load_game(settings: &Settings) -> (Save, Edits) {
    let fresh = Save {
        seed: settings.seed.unwrap_or(1234),
        world: settings.world,
        boat: settings.cam.filter(|_| settings.boat).map(|[x, _, z, yaw, _]| [x, z, yaw]),
        aboard: settings.boat,
        ..default()
    };
    let Some(text) = load(&slot(settings)).filter(|_| enabled(settings)) else {
        return (fresh, Edits::new());
    };
    Save::read(&text).unwrap_or_else(|| {
        // Keep the unreadable save instead of overwriting it with a new game.
        error!("save is damaged, kept as {}-defekt", slot(settings));
        store(&format!("{}-defekt", slot(settings)), &text);
        (fresh, Edits::new())
    })
}

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SaveState>().add_systems(Last, autosave);
    }
}

fn autosave(
    clock: Res<SimClock>,
    settings: Res<Settings>,
    blocks: Res<Blocks>,
    player: Res<Player>,
    day: Res<DayTime>,
    ship: Res<Ship>,
    pause: Res<Pause>,
    bag: Res<Bag>,
    condition: Res<Condition>,
    mut state: ResMut<SaveState>,
) {
    state.since += clock.dt;
    let edited = blocks.0.changes != state.saved_changes;
    // Also when pausing: a phone may close the page soon after.
    let paused = pause.is_changed() && pause.0;
    let wait = if edited { EDIT_SECONDS } else { IDLE_SECONDS };
    if !enabled(&settings) || !paused && state.since < wait {
        return;
    }
    let [x, y, z] = player.body.pos;
    let save = Save {
        seed: blocks.0.generator.seed,
        world: blocks.0.generator.world,
        player: Some([x, y, z, player.yaw, player.pitch]),
        hours: Some(day.hours),
        boat: ship.boat.map(|b| [b.pos[0], b.pos[1], b.yaw]),
        aboard: player.mode == Mode::Boat,
        inventory: bag.items.clone(),
        skills: bag.skills,
        needs: condition.needs,
    };
    state.failed = !store(&slot(&settings), &save.write(&blocks.0.edits));
    state.count += 1;
    state.since = 0.0;
    state.saved_changes = blocks.0.changes;
}

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[cfg(target_arch = "wasm32")]
pub fn load(name: &str) -> Option<String> {
    storage()?.get_item(name).ok()?
}

/// False if it could not be stored (private browsing, storage full).
#[cfg(target_arch = "wasm32")]
pub fn store(name: &str, text: &str) -> bool {
    storage().is_some_and(|s| s.set_item(name, text).is_ok())
}

#[cfg(not(target_arch = "wasm32"))]
fn file(name: &str) -> Option<std::path::PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name(format!("{name}.txt")))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load(name: &str) -> Option<String> {
    std::fs::read_to_string(file(name)?).ok()
}

/// Writes a new file first, so a crash never leaves half a save.
#[cfg(not(target_arch = "wasm32"))]
pub fn store(name: &str, text: &str) -> bool {
    let (Some(new), Some(to)) = (file(&format!("{name}.neu")), file(name)) else { return false };
    std::fs::write(&new, text).and_then(|()| std::fs::rename(&new, &to)).is_ok()
}
