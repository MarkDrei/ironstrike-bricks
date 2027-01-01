//! FPS counter and load status, top left.

use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;

use crate::config::Settings;
use crate::pad::Pad;
use crate::player::{Mode, Player};
use crate::save::SaveState;
use crate::sky::DayTime;
use crate::style::{self, TEXT, halo};
use crate::touch::TouchState;
use crate::world::{Blocks, WorldProgress};
use bricks_world::showcase::SHOWCASE;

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
        style::text("", 13.0, TEXT.with_alpha(0.85)),
        halo(),
        Node { position_type: PositionType::Absolute, top: Val::Px(9.0), left: Val::Px(12.0), ..default() },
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
    (time, pad): (Res<Time<Real>>, Res<Pad>),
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
        Some(_) => String::new(),
        None => format!("  ·  lädt {}/{}", progress.done, progress.total),
    };
    let (h, m) = (day.hours as u32, (day.hours.fract() * 60.0) as u32);
    let mut line = format!("{fps}  ·  {h:02}:{m:02}{load}");
    if save.failed {
        line += "  ·  Speichern geht nicht!";
    }
    if !settings.orbit_view {
        let [x, y, z] = player.body.pos;
        let place = match blocks.0.generator.world {
            0 => "Heimat".to_string(),
            SHOWCASE => "Ausstellung".to_string(),
            n => format!("Welt {n:+}"),
        };
        let biome = match blocks.0.peace.depth([x, z]) {
            depth if depth > 0.0 => "Himmelshain",
            _ => blocks.0.generator.column(x.floor() as i32, z.floor() as i32).biome.name(),
        };
        let mode = match player.mode {
            Mode::Fly => "Fliegen",
            Mode::Boat => "Boot",
            Mode::Walk if player.swimming => "Schwimmen",
            Mode::Walk => "Laufen",
        };
        line += &format!(
            "  ·  {place}\n{biome}  ·  {mode}  ·  {x:.0} / {y:.0} / {z:.0}  ·  Seed {}",
            blocks.0.generator.seed
        );
        if pad.help > 0.0 {
            line += "\nGamepad: Linker Stick: Laufen, hineindrücken: schneller | Rechter Stick: Umsehen | A: Springen/Hoch | B: Runter/Tauchen\
                     \nRT: Abbauen, zuschlagen | LT: Setzen, benutzen, parieren (wie Rechtsklick) | LB / RB: Hand, mit Bauhammer: Teil | X: Boot, mit Bauhammer: Drehen\
                     \nSteuerkreuz links / rechts: Hand, im Boot: Welt wechseln | Steuerkreuz runter: Optionen, hoch: Anker | Y: Tasche | View: Aufgaben | Menü: Pause\
                     \nIn Menüs: Stick oder Steuerkreuz: Zeiger | A: Wählen | B: Zurück";
        } else if !touch.seen && !settings.test && time.elapsed_secs() < 30.0 {
            line += "\nKlick: Maus fangen | P / Esc: Pause | WASD | Leertaste: Springen/Hoch \
                     | Shift: Schneller | Strg: Runter/Tauchen | C: Schleichen\
                     \nLinke Maustaste halten: Block abbauen | Rechtsklick: setzen / benutzen, mit Schwert oder Schild: parieren | A A oder D D: ausweichen | E: Tasche | 1-9 oder Mausrad: Hand\n\
                     Bauhammer in der Hand: Mausrad wählt das Teil, ziehen baut mehrere, R: Eckig / Rund / Fertige Gebäude, C: Farben, Q: Drehen, 1-9: etwas anderes\
                     \nB: Boot (kommt zu dir, wenn du schwimmst) | / Befehle | Y / X im Boot: Welt wechseln | J: Aufgaben | G: Optionen | T halten: Zeit vorspulen";
        }
    }
    if text.0 != line {
        text.0 = line;
    }
}
