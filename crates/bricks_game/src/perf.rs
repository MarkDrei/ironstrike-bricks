//! `/perf`: where the time of a frame goes, measured on the player's own device. Compares the fastest with the
//! slowest third of the last two minutes and shows the worst single frame, so one screenshot tells what changes
//! when the game gets slow.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use bevy::app::MainScheduleOrder;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::renderer::RenderQueue;
use bevy::render::{ExtractSchedule, Render, RenderApp, RenderSystems};

use crate::critters::Critter;
use crate::pause::Pause;
use crate::style::{self, TEXT, halo};

const ROWS: [&str; 17] = [
    "ms  Bild",
    "ms  Längstes Bild",
    "ms  Warten",
    "ms  Eingabe",
    "ms  Spiel",
    "ms    davon Gelände",
    "ms  Nachbereitung",
    "ms    davon Speichern",
    "ms  Zeichenbefehle",
    "ms  Grafikchip",
    "ms  Proberechnung",
    "Neue Netze (pro s)",
    "Bilder pro Sekunde",
    "Sichtbare Dinge",
    "Lichter mit Schatten",
    "Tiere",
    "Messungen (s)",
];
const FRAME: usize = 0;
const LONGEST: usize = 1;
const WAIT: usize = 2;
const INPUT: usize = 3;
const GAME: usize = 4;
pub const LAND: usize = 5;
const AFTER: usize = 6;
pub const SAVE: usize = 7;
const DRAW: usize = 8;
const GPU: usize = 9;
const PROBE: usize = 10;
const MESHES: usize = 11;
const FPS: usize = 12;
const SEEN: usize = 13;
const LIGHTS: usize = 14;
const ANIMALS: usize = 15;
const COUNT: usize = 16;
/// Measured in every frame.
const SUMS: std::ops::RangeInclusive<usize> = WAIT..=MESHES;
const SECONDS: usize = 120;

type Row = [f32; ROWS.len()];

/// The measurement going on; both the game and its renderer write to it.
#[derive(Resource, Clone, Default)]
pub struct Perf(Arc<Mutex<Marks>>);

#[derive(Default)]
struct Marks {
    on: bool,
    frames: f32,
    /// Sums over the frames of this second.
    now: Row,
    /// The frame going on.
    part: Row,
    worst: Option<(Instant, Row)>,
    /// End of the last part of the frame.
    last: Option<Instant>,
    drawing: Option<Instant>,
    /// When the graphics chip finished its last frame.
    drawn: Option<Instant>,
    frame: Option<Instant>,
    past: VecDeque<Row>,
}

impl Perf {
    fn with<T>(&self, f: impl FnOnce(&mut Marks) -> T) -> Option<T> {
        let mut marks = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        marks.on.then(|| f(&mut marks))
    }

    /// Starts anew, or stops. Whether it runs now.
    pub fn toggle(&self) -> bool {
        let mut marks = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *marks = Marks { on: !marks.on, ..default() };
        marks.on
    }

    /// Adds the time since `begin` to a row.
    pub fn took(&self, row: usize, begin: Instant) {
        self.with(|m| m.part[row] += ms(begin, Instant::now()));
    }
}

fn ms(from: Instant, to: Instant) -> f32 {
    to.saturating_duration_since(from).as_secs_f32() * 1000.0
}

/// Runs between the schedules of the engine; its number is the row of the part that ends here.
#[derive(ScheduleLabel, Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Mark(usize);

fn mark<const PART: usize>(perf: Res<Perf>) {
    perf.with(|m| {
        let now = Instant::now();
        if let Some(last) = m.last.replace(now) {
            m.part[PART] += ms(last, now);
        }
        if PART != WAIT {
            return;
        }
        let mut part = std::mem::take(&mut m.part);
        let Some(frame) = m.frame.replace(now).map(|f| ms(f, now)) else { return };
        if frame > 1000.0 {
            // A pause or another tab.
            (m.now, m.frames) = ([0.0; ROWS.len()], 0.0);
            return;
        }
        m.frames += 1.0;
        m.now[FRAME] += frame;
        part[FRAME] = frame;
        m.now[SUMS].iter_mut().zip(&part[SUMS]).for_each(|(sum, v)| *sum += v);
        if m.worst.is_none_or(|(at, worst)| worst[FRAME] < frame || ms(at, now) > SECONDS as f32 * 1000.0) {
            m.worst = Some((now, part));
        }
        m.now[LONGEST] = m.now[LONGEST].max(frame);
        // Always the same work: takes longer only when the device slows down its processor.
        let mut n = 1u32;
        for _ in 0..200_000 {
            n = std::hint::black_box(n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223));
        }
        m.part[PROBE] = ms(now, Instant::now());
    });
}

fn drawing(perf: Res<Perf>) {
    perf.with(|m| m.drawing = Some(Instant::now()));
}

fn drawn(perf: Res<Perf>, queue: Res<RenderQueue>) {
    let measured = perf.with(|m| {
        let now = Instant::now();
        m.part[DRAW] += m.drawing.map_or(0.0, |d| ms(d, now));
        // Elsewhere the renderer runs beside the game.
        if cfg!(target_arch = "wasm32") {
            m.last = Some(now);
        }
        now
    });
    let Some(sent) = measured else { return };
    let perf = perf.clone();
    queue.on_submitted_work_done(move || {
        perf.with(|m| {
            let now = Instant::now();
            // It may still have been busy with the frame before.
            let begin = m.drawn.replace(now).map_or(sent, |before| before.max(sent));
            m.part[GPU] += ms(begin, now);
        });
    });
}

/// Means of the fastest and of the slowest third.
fn compare(past: impl IntoIterator<Item = Row>) -> [Row; 2] {
    let mut all: Vec<Row> = past.into_iter().collect();
    all.sort_by(|a, b| a[FRAME].total_cmp(&b[FRAME]));
    let n = all.len().div_ceil(3);
    let mean = |rows: &[Row]| {
        let mut row = Row::default();
        rows.iter().for_each(|r| row.iter_mut().zip(r).for_each(|(sum, v)| *sum += v / rows.len() as f32));
        row[COUNT] = rows.len() as f32;
        row
    };
    [mean(&all[..n]), mean(&all[all.len() - n..])]
}

#[derive(Component)]
pub struct Table;
#[derive(Component)]
struct Column(usize);

pub struct PerfPlugin;

impl Plugin for PerfPlugin {
    fn build(&self, app: &mut App) {
        let perf = Perf::default();
        app.insert_resource(perf.clone())
            .add_systems(Startup, spawn)
            .add_systems(Update, show)
            .add_systems(Mark(WAIT), mark::<WAIT>)
            .add_systems(Mark(INPUT), mark::<INPUT>)
            .add_systems(Mark(GAME), mark::<GAME>)
            .add_systems(Mark(AFTER), mark::<AFTER>);
        let mut order = app.world_mut().resource_mut::<MainScheduleOrder>();
        order.insert_before(First, Mark(WAIT));
        order.insert_before(Update, Mark(INPUT));
        order.insert_after(Update, Mark(GAME));
        order.insert_after(Last, Mark(AFTER));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(perf)
                .add_systems(ExtractSchedule, drawing)
                .add_systems(Render, drawn.in_set(RenderSystems::PostCleanup));
        }
    }
}

fn spawn(mut commands: Commands) {
    let node = Node {
        position_type: PositionType::Absolute,
        top: Val::Px(50.0),
        left: Val::Px(12.0),
        column_gap: Val::Px(12.0),
        padding: UiRect::all(Val::Px(6.0)),
        ..default()
    };
    let back = BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.6));
    commands.spawn((node, back, GlobalZIndex(3), Visibility::Hidden, Table)).with_children(|table| {
        for i in 0..5 {
            table.spawn((style::text("", 11.0, TEXT), halo(), Column(i)));
        }
    });
}

fn show(
    perf: Res<Perf>,
    time: Res<Time<Real>>,
    pause: Res<Pause>,
    seen: Query<&ViewVisibility, With<Mesh3d>>,
    lights: Query<&PointLight>,
    animals: Query<(), With<Critter>>,
    mut meshes: MessageReader<AssetEvent<Mesh>>,
    mut table: Single<&mut Visibility, With<Table>>,
    mut columns: Query<(&Column, &mut Text)>,
    mut second: Local<f32>,
) {
    let new = meshes.read().filter(|e| matches!(e, AssetEvent::Added { .. } | AssetEvent::Modified { .. }));
    let new = new.count() as f32;
    *second += time.delta_secs();
    let on = perf.with(|m| m.part[MESHES] = new).is_some();
    table.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    if *second < 1.0 || pause.0 {
        return;
    }
    *second = 0.0;
    let rows = perf.with(|m| {
        if m.frames < 1.0 {
            return None;
        }
        let mut now = std::mem::take(&mut m.now);
        let frames = std::mem::take(&mut m.frames);
        now[SUMS].iter_mut().for_each(|sum| *sum /= frames);
        now[FRAME] /= frames;
        now[FPS] = 1000.0 / now[FRAME];
        now[MESHES] *= now[FPS];
        now[SEEN] = seen.iter().filter(|v| v.get()).count() as f32;
        now[LIGHTS] = lights.iter().filter(|l| l.shadow_maps_enabled).count() as f32;
        now[ANIMALS] = animals.iter().len() as f32;
        now[COUNT] = 1.0;
        m.past.push_back(now);
        if m.past.len() > SECONDS {
            m.past.pop_front();
        }
        let [fast, slow] = compare(m.past.iter().copied());
        let (at, mut worst) = m.worst?;
        worst[COUNT] = ms(at, Instant::now()) / 1000.0;
        Some([now, fast, slow, worst])
    });
    let Some(rows) = rows.flatten() else { return };
    info!("perf {:.1?}", rows[0]);
    for (&Column(i), mut text) in &mut columns {
        text.0 = match i {
            0 => format!("\n{}", ROWS.join("\n")),
            _ => {
                let lines = rows[i - 1].iter().enumerate().map(|(row, v)| match row {
                    COUNT if i == 4 => format!("vor {v:.0} s"),
                    LONGEST | FPS..=ANIMALS if i == 4 => String::new(),
                    FRAME..=PROBE => format!("{v:.1}"),
                    _ => format!("{v:.0}"),
                });
                let title = ["jetzt", "schnell", "langsam", "schlimmstes Bild"][i - 1];
                std::iter::once(title.to_string()).chain(lines).collect::<Vec<_>>().join("\n")
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_and_fast_seconds_are_told_apart() {
        let second = |frame: f32| {
            let mut row = Row::default();
            (row[FRAME], row[GPU]) = (frame, frame / 2.0);
            row
        };
        let [fast, slow] = compare([80.0, 40.0, 42.0, 84.0, 60.0, 50.0].map(second));
        assert_eq!((fast[FRAME], fast[GPU], fast[COUNT]), (41.0, 20.5, 2.0));
        assert_eq!((slow[FRAME], slow[GPU]), (82.0, 41.0));
    }
}
