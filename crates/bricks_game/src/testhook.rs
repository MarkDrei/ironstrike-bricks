//! Reproducible clock and the hook the screenshot script talks to.
//!
//! [`SimClock`] drives everything that moves. Normally it follows real time; in test mode it
//! advances by a fixed step per frame, or (manual stepping) only when the page sets
//! `window.__bricksStep` to a higher number. In test mode the state is written to the page title
//! as `bricks frame=<n> step=<n> stepframe=<n> ready=<0|1> chunks=<done>/<total>
//! pos=<x>,<y>,<z> mode=<Walk|Fly|Boat> world=<n> broken=<n> placed=<n> block=<slot> gfx=<levels> saves=<n> boat=<0|1>
//! bag=<slot:item:count>,... open=<0|1>
//! food=<0-100> unease=<0-100> hours=<0-24> life=<0-100> beasts=<n> letters=<found>
//! talks=<times the ferryman spoke> reading=<0|1> place=<x>,<z of the current task>`. In test mode `window.__bricksUi` is a JSON text with the
//! position of every visible named button, and nothing is drawn while `window.__bricksBlind` is 1:
//! software rendering takes most of the time of a test.

use bevy::prelude::*;
use bevy::time::TimeSystems;

use crate::config::{Settings, TEST_STEP_SECONDS};
use crate::player::MainCamera;
use crate::world::WorldProgress;

#[derive(Resource, Default, Debug)]
pub struct SimClock {
    /// Seconds of simulated time.
    pub seconds: f32,
    /// Simulated seconds that passed this frame (0 while a manual test step is pending).
    pub dt: f32,
    /// Fixed steps taken (test mode).
    pub steps: u64,
    /// App frames so far.
    pub frame: u64,
    /// Frame in which the last step was taken.
    pub step_frame: u64,
}

pub struct TestHookPlugin;

impl Plugin for TestHookPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SimClock>()
            .add_systems(First, (advance_clock.after(TimeSystems), draw_or_not))
            .add_systems(Last, report);
    }
}

fn advance_clock(
    mut clock: ResMut<SimClock>,
    settings: Res<Settings>,
    pause: Res<crate::pause::Pause>,
    (bag, tale, gfx): (Res<crate::inventory::Bag>, Res<crate::quests::Tale>, Res<crate::gfx::Graphics>),
    mut time: ResMut<Time>,
) {
    clock.frame += 1;
    if pause.0 {
        clock.dt = 0.0;
        return;
    }
    // The game stands still behind a menu, but goes on being drawn.
    let going = if bag.open || tale.open() || gfx.open { 0.0 } else { 1.0 };
    if !settings.test {
        // Clamp long hitches (tab switch, loading) so physics never takes a huge step.
        clock.dt = time.delta_secs().min(0.05) * going;
        clock.seconds += clock.dt;
        return;
    }
    clock.dt = 0.0;
    let want = if settings.manual_step { requested_step().unwrap_or(clock.steps) } else { clock.steps + 1 };
    if want > clock.steps {
        clock.steps += 1;
        clock.step_frame = clock.frame;
        clock.dt = TEST_STEP_SECONDS * going;
        clock.seconds += clock.dt;
    }
    // The shaders take their time from here.
    *time = Time::default();
    time.advance_by(std::time::Duration::from_secs_f32(clock.seconds));
}

fn requested_step() -> Option<u64> {
    page_number("__bricksStep").map(|f| f as u64)
}

fn draw_or_not(settings: Res<Settings>, mut camera: Single<&mut Camera, With<MainCamera>>) {
    let draw = !settings.test || page_number("__bricksBlind").is_none_or(|v| v == 0.0);
    if camera.is_active != draw {
        camera.is_active = draw;
    }
}

/// A number that the script set in the page.
#[cfg(target_arch = "wasm32")]
fn page_number(name: &str) -> Option<f64> {
    let window = web_sys::window()?;
    js_sys::Reflect::get(&window, &name.into()).ok()?.as_f64()
}

#[cfg(not(target_arch = "wasm32"))]
fn page_number(_: &str) -> Option<f64> {
    None
}

#[allow(unused_variables)]
fn report(
    clock: Res<SimClock>,
    progress: Res<WorldProgress>,
    player: Res<crate::player::Player>,
    blocks: Res<crate::world::Blocks>,
    mining: Res<crate::mining::Mining>,
    hotbar: Res<crate::hotbar::Hotbar>,
    gfx: Res<crate::gfx::Graphics>,
    save: Res<crate::save::SaveState>,
    ship: Res<crate::boat::Ship>,
    bag: Res<crate::inventory::Bag>,
    condition: Res<crate::needs::Condition>,
    day: Res<crate::sky::DayTime>,
    beasts: Query<&crate::beasts::Beast>,
    tale: Res<crate::quests::Tale>,
    settings: Res<Settings>,
    buttons: crate::ui::UiHits,
) {
    if !settings.test {
        // The page waits for this and then takes its message away.
        #[cfg(target_arch = "wasm32")]
        if clock.frame == 1
            && let Some(doc) = web_sys::window().and_then(|w| w.document())
        {
            doc.set_title("bricks runs");
        }
        return;
    }
    let things: Vec<String> = (bag.items.slots.iter().enumerate())
        .filter_map(|(i, s)| s.map(|(item, n)| format!("{i}:{}:{n}", item.id())))
        .collect();
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = web_sys::window() {
        let _ = js_sys::Reflect::set(&window, &"__bricksUi".into(), &buttons.positions().into());
    }
    let place = tale.quest().and_then(|q| q.place).unwrap_or_default();
    #[cfg(target_arch = "wasm32")]
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        doc.set_title(&format!(
            "bricks frame={} step={} stepframe={} ready={} chunks={}/{} pos={:.3},{:.3},{:.3} mode={:?} world={} broken={} placed={} block={} gfx={} saves={} boat={} bag={} open={} food={:.1} unease={:.1} hours={:.2} life={:.1} beasts={} letters={} talks={} reading={} place={:.1},{:.1}",
            clock.frame,
            clock.steps,
            clock.step_frame,
            progress.ready() as u8,
            progress.done,
            progress.total,
            player.body.pos[0],
            player.body.pos[1],
            player.body.pos[2],
            player.mode,
            blocks.0.generator.world,
            mining.broken,
            mining.placed,
            hotbar.selected,
            gfx.levels.map(|l| l.to_string()).concat(),
            save.count,
            ship.boat.is_some() as u8,
            things.join(","),
            bag.open as u8,
            condition.needs.food,
            condition.needs.unease,
            day.hours,
            condition.needs.life,
            beasts.iter().len(),
            tale.story.found.count_ones(),
            tale.story.talks,
            tale.open() as u8,
            place[0],
            place[1]
        ));
    }
}
