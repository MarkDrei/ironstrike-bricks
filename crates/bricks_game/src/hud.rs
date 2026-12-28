//! FPS counter and load status, top left.

use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;

use crate::config::Settings;
use crate::player::{Mode, Player};
use crate::save::SaveState;
use crate::sky::DayTime;
use crate::touch::TouchState;
use crate::world::{Blocks, WorldProgress};

#[derive(Component)]
struct HudText;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FrameTimeDiagnosticsPlugin::default())
            .add_systems(Startup, spawn)
            .add_systems(Update, update);
    }
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        Text::new("…"),
        TextFont::from_font_size(16.0),
        TextColor(Color::WHITE),
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(6.0),
            left: Val::Px(6.0),
            padding: UiRect::axes(Val::Px(6.0), Val::Px(3.0)),
            ..default()
        },
        HudText,
    ));
}

fn update(
    diagnostics: Res<DiagnosticsStore>,
    progress: Res<WorldProgress>,
    settings: Res<Settings>,
    player: Res<Player>,
    touch: Res<TouchState>,
    day: Res<DayTime>,
    blocks: Res<Blocks>,
    save: Res<SaveState>,
    time: Res<Time<Real>>,
    mut text: Single<&mut Text, With<HudText>>,
) {
    // In test mode the FPS number would make screenshots differ, so it is hidden.
    let fps = if settings.test {
        "FPS test".to_string()
    } else {
        diagnostics
            .get(&FrameTimeDiagnosticsPlugin::FPS)
            .and_then(|d| d.smoothed())
            .map_or("FPS –".into(), |f| format!("FPS {f:.0}"))
    };
    let load = match progress.load_seconds {
        Some(s) if !settings.test => format!("geladen in {s:.1} s"),
        Some(_) => "geladen".into(),
        None => format!("lade {}/{}", progress.done, progress.total),
    };
    let (h, m) = (day.hours as u32, (day.hours.fract() * 60.0) as u32);
    let mut line = format!("{fps} | {h:02}:{m:02} Uhr | {load} | Seed {}", blocks.0.generator.seed);
    if save.failed {
        line += " | Speichern geht nicht!";
    }
    if !settings.orbit_view {
        let [x, y, z] = player.body.pos;
        let place = match blocks.0.generator.world {
            0 => "Heimat".to_string(),
            n => format!("Welt {n:+}"),
        };
        let biome = blocks.0.generator.column(x.floor() as i32, z.floor() as i32).biome.name();
        let mode = match player.mode {
            Mode::Fly => "Fliegen",
            Mode::Boat => "Boot",
            Mode::Walk if player.swimming => "Schwimmen",
            Mode::Walk => "Laufen",
        };
        line += &format!("\n{place} | {biome} | {mode} | X {x:.0} Y {y:.1} Z {z:.0}");
        // Key help for the first half minute on PCs.
        if !touch.seen && !settings.test && time.elapsed_secs() < 30.0 {
            line += "\nKlick: Maus fangen | P / Esc: Pause | WASD | Leertaste: Springen/Hoch | F: Fliegen \
                     | Shift: Runter/Tauchen | Strg: schnell\
                     \nLinke Maustaste halten: Block abbauen | Rechtsklick: setzen / benutzen | I: Tasche | 1-9 oder Mausrad: Hand\
                     \nB: Boot | / Befehle | Q / E im Boot: Welt wechseln | G: Grafik | T halten: Zeit vorspulen";
        }
    }
    if text.0 != line {
        text.0 = line;
    }
}
