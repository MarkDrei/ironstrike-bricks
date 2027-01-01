//! Loads the game at start and saves it by itself, each world in a slot of its own. Web:
//! localStorage; Windows: text files in the user's folder for program data, so a new version finds them.
//! Test mode does neither unless started with `save`.

use bevy::platform::time::Instant;
use bevy::prelude::*;
use bricks_world::save::{Edits, Save};

use crate::boat::Ship;
use crate::config::Settings;
use crate::inventory::Bag;
use crate::needs::Condition;
use crate::pause::Pause;
use crate::perf::{Perf, SAVE};
use crate::player::{Mode, Player};
use crate::quests::Tale;
use crate::residents::Residents;
use crate::sky::DayTime;
use crate::testhook::SimClock;
use crate::world::Blocks;

/// Changed blocks are saved after one second, everything else (position, time) less often.
const EDIT_SECONDS: f32 = 1.0;
const IDLE_SECONDS: f32 = 10.0;

/// World of a first game: flat, green and wooded around the start (found with the example `seeds`).
const HOME_SEED: u64 = 731;

/// What was loaded at start (or the defaults).
#[derive(Resource, Clone, Default)]
pub struct Loaded(pub Save);

#[derive(Resource, Default)]
pub struct SaveState {
    /// Number of finished saves (reported to the tests).
    pub count: u32,
    pub failed: bool,
    /// Where this world is saved, and what it is called.
    pub slot: String,
    pub name: String,
    /// Go on in this slot: saves, then starts the game again.
    pub switch: Option<String>,
    since: f32,
    saved_changes: u64,
}

fn enabled(settings: &Settings) -> bool {
    settings.save || !settings.test && settings.cam.is_none()
}

/// Every explicitly chosen seed has a save of its own to begin with.
fn first_slot(settings: &Settings) -> String {
    settings.seed.map_or("welt".into(), |s| format!("welt-{s}"))
}

/// Holds the slot that was played last.
fn pointer(settings: &Settings) -> String {
    first_slot(settings).replacen("welt", "aktuell", 1)
}

fn slot(settings: &Settings) -> String {
    let last = load(&pointer(settings)).filter(|slot| enabled(settings) && load(slot).is_some());
    last.unwrap_or_else(|| first_slot(settings))
}

/// A saved world in the list.
pub struct Entry {
    pub slot: String,
    pub name: String,
    pub seed: u64,
    played: u64,
}

impl Entry {
    /// When it was played, in words.
    pub fn when(&self) -> String {
        let minutes = now().saturating_sub(self.played) / 60;
        match (self.played, minutes) {
            (0, _) => "schon länger her".into(),
            (_, 0..2) => "gerade eben".into(),
            (_, 2..60) => format!("vor {minutes} Minuten"),
            (_, 60..120) => "vor einer Stunde".into(),
            (_, 120..1440) => format!("vor {} Stunden", minutes / 60),
            (_, 1440..2880) => "gestern".into(),
            _ => format!("vor {} Tagen", minutes / 1440),
        }
    }
}

/// Name of a world that never got one.
fn unnamed(slot: &str) -> String {
    if slot.ends_with("-alt") { "Alte Welt" } else { "Erste Welt" }.into()
}

/// All saved worlds, the last played first.
pub fn worlds() -> Vec<Entry> {
    let mut all: Vec<Entry> = names()
        .into_iter()
        .filter(|n| n.starts_with("welt") && !n.ends_with("-defekt"))
        .filter_map(|slot| {
            let (name, played, seed) = Save::head(&load(&slot)?)?;
            let name = if name.is_empty() { unnamed(&slot) } else { name };
            Some(Entry { slot, name, seed, played })
        })
        .collect();
    all.sort_by_key(|e| std::cmp::Reverse(e.played));
    all
}

pub fn rename(state: &mut SaveState, slot: &str, name: &str) {
    if let Some(text) = load(slot) {
        state.failed = !store(slot, &Save::renamed(&text, name));
    }
    if state.slot == slot {
        state.name = name.into();
    }
}

/// Begins a new world and goes there; all others stay. Without a wish the clock decides about the seed.
pub fn create(state: &mut SaveState, seed: Option<u64>, name: String) -> u64 {
    let seed = seed.unwrap_or_else(|| (now() * 7919 + names().len() as u64) % 1_000_000);
    let slot = (1..).map(|n| format!("welt-n{n}")).find(|s| load(s).is_none()).unwrap_or_default();
    state.failed = !store(&slot, &Save { seed, name, played: now(), ..default() }.write(&Edits::new()));
    if !state.failed {
        state.switch = Some(slot);
    }
    seed
}

pub fn load_game(settings: &Settings) -> (Save, Edits) {
    let fresh = Save {
        seed: settings.seed.unwrap_or(HOME_SEED),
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
        let slot = slot(app.world().resource::<Settings>());
        let name = Some(app.world().resource::<Loaded>().0.name.clone()).filter(|n| !n.is_empty());
        let name = name.unwrap_or_else(|| unnamed(&slot));
        app.insert_resource(SaveState { slot, name, ..default() }).add_systems(Last, autosave);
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
    (tale, residents): (Res<Tale>, Res<Residents>),
    perf: Res<Perf>,
    mut state: ResMut<SaveState>,
) {
    state.since += clock.dt;
    let edited = blocks.0.changes != state.saved_changes;
    // Also when pausing: a phone may close the page soon after.
    let paused = pause.is_changed() && pause.0;
    let wait = if edited { EDIT_SECONDS } else { IDLE_SECONDS };
    let switch = state.switch.take();
    if !enabled(&settings) || !paused && switch.is_none() && state.since < wait {
        return;
    }
    let begin = Instant::now();
    let [x, y, z] = player.body.pos;
    let save = Save {
        name: state.name.clone(),
        played: now(),
        seed: blocks.0.generator.seed,
        world: blocks.0.generator.world,
        player: Some([x, y, z, player.yaw, player.pitch]),
        hours: Some(day.hours),
        boat: ship.boat.map(|b| [b.pos[0], b.pos[1], b.yaw]),
        aboard: player.mode == Mode::Boat,
        inventory: bag.items.clone(),
        away: bag.away.clone(),
        chest: bag.chest,
        skills: bag.skills,
        needs: condition.needs,
        story: Some(tale.story),
        old: false,
        buildings: blocks.0.buildings.clone(),
        residents: residents.0.clone(),
    };
    state.failed = !store(&state.slot, &save.write(&blocks.0.edits));
    state.count += 1;
    state.since = 0.0;
    state.saved_changes = blocks.0.changes;
    perf.took(SAVE, begin);
    if let Some(slot) = switch.filter(|_| !state.failed) {
        store(&pointer(&settings), &slot);
        start_again();
    }
}

#[cfg(target_arch = "wasm32")]
fn now() -> u64 {
    (js_sys::Date::now() / 1000.0) as u64
}

#[cfg(not(target_arch = "wasm32"))]
fn now() -> u64 {
    std::time::SystemTime::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_secs())
}

/// Load the page again; it reads the new save.
#[cfg(target_arch = "wasm32")]
fn start_again() {
    if let Some(window) = web_sys::window() {
        let _ = window.location().reload();
    }
}

// The tests start the game again themselves.
#[cfg(test)]
fn start_again() {}

#[cfg(not(any(test, target_arch = "wasm32")))]
fn start_again() {
    if let Ok(program) = std::env::current_exe() {
        let _ = std::process::Command::new(program).args(std::env::args().skip(1)).spawn();
    }
    std::process::exit(0);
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

#[cfg(target_arch = "wasm32")]
fn names() -> Vec<String> {
    let Some(all) = storage() else { return Vec::new() };
    (0..all.length().unwrap_or(0)).filter_map(|i| all.key(i).ok()?).collect()
}

/// Folders with saves: where new ones go, then next to the program, where older versions put them.
#[cfg(not(target_arch = "wasm32"))]
fn folders() -> Vec<std::path::PathBuf> {
    // Tests stay away from real saves.
    let own = std::env::var_os("APPDATA")
        .filter(|_| !cfg!(test))
        .map(|d| std::path::Path::new(&d).join("Ironstrike Bricks"));
    let program = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_owned()));
    own.into_iter().chain(program).collect()
}

#[cfg(not(target_arch = "wasm32"))]
fn names() -> Vec<String> {
    let files = folders().into_iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten();
    let mut names: Vec<_> =
        files.filter_map(|f| Some(f.file_name().to_str()?.strip_suffix(".txt")?.to_owned())).collect();
    names.retain(|n| !n.ends_with(".neu"));
    names.sort();
    names.dedup();
    names
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load(name: &str) -> Option<String> {
    folders().iter().find_map(|d| std::fs::read_to_string(d.join(format!("{name}.txt"))).ok())
}

/// Writes a new file first, so a crash never leaves half a save.
#[cfg(not(target_arch = "wasm32"))]
pub fn store(name: &str, text: &str) -> bool {
    folders().first().is_some_and(|folder| {
        let (new, to) = (folder.join(format!("{name}.neu.txt")), folder.join(format!("{name}.txt")));
        let write = || {
            std::fs::create_dir_all(folder)?;
            std::fs::write(&new, text)?;
            std::fs::rename(&new, &to)
        };
        write().is_ok()
    })
}
