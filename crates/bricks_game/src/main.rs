#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Ironstrike Bricks: Bevy shell around the engine-free `bricks_world` crate.

mod arms;
mod arrivals;
mod beasts;
mod boards;
mod boat;
mod bottle;
mod building;
mod camp;
mod config;
mod console;
mod critters;
mod dread;
mod ferryman;
mod fire;
mod flutter;
mod gfx;
mod guard;
mod guests;
mod guide;
mod hand;
mod hotbar;
mod hud;
mod icons;
mod ilk;
mod inventory;
mod iron;
mod knut;
mod korbin;
mod leaves;
mod lumm;
mod mining;
mod narrator;
mod needs;
mod orbit;
mod pad;
mod paint;
mod passes;
mod pause;
mod perf;
mod player;
mod quests;
mod residents;
mod save;
mod shadows;
mod shapes;
mod sky;
mod skytree;
mod sound;
mod style;
mod surface;
mod testhook;
#[cfg(test)]
mod tests;
mod touch;
mod ui;
mod voice;
mod world;
mod worlds;
mod wreck;

use bevy::camera::Hdr;
use bevy::pbr::DistanceFog;
use bevy::prelude::*;
use bevy::window::PresentMode;

use config::Settings;

#[cfg(target_arch = "wasm32")]
unsafe extern "C" {
    /// The 668 constructors with which the engine registers its types.
    fn __wasm_call_ctors();
}

fn main() {
    // Unless they are called here, the linker calls them all in every exported function, hundreds of times per frame: 17 of 22 ms.
    #[cfg(target_arch = "wasm32")]
    unsafe {
        __wasm_call_ctors();
    }
    let plugins = DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Ironstrike Bricks".into(),
            canvas: Some("#bricks".into()),
            fit_canvas_to_parent: true,
            prevent_default_event_handling: true,
            present_mode: PresentMode::AutoVsync,
            ..default()
        }),
        ..default()
    });
    game(Settings::from_env(), plugins).run();
}

/// The whole game on top of these engine plugins; the tests use some without window and graphics.
fn game(settings: Settings, engine: impl PluginGroup) -> App {
    let mut app = App::new();
    app.add_plugins(engine)
        .insert_resource(settings)
        .add_plugins((
            testhook::TestHookPlugin,
            style::StylePlugin,
            voice::VoicePlugin,
            world::WorldPlugin,
            orbit::OrbitCameraPlugin,
            player::PlayerPlugin,
            (touch::TouchPlugin, pad::PadPlugin),
            boat::BoatPlugin,
            mining::MiningPlugin,
            skytree::SkytreePlugin,
            sky::SkyPlugin,
            (passes::PassesPlugin, shadows::ShadowsPlugin, fire::FirePlugin),
            (
                ferryman::FerrymanPlugin,
                residents::ResidentsPlugin,
                guests::GuestsPlugin,
                arrivals::ArrivalsPlugin,
                lumm::LummPlugin,
                ilk::IlkPlugin,
            ),
            surface::SurfacePlugin,
        ))
        .add_plugins((
            shapes::ShapesPlugin,
            icons::IconsPlugin,
            inventory::InventoryPlugin,
            (hand::HandPlugin, guard::GuardPlugin, arms::ArmsPlugin),
            (needs::NeedsPlugin, dread::DreadPlugin),
            (beasts::BeastsPlugin, critters::CrittersPlugin, flutter::FlutterPlugin),
            quests::QuestsPlugin,
            (
                guide::GuidePlugin,
                narrator::NarratorPlugin,
                wreck::WreckPlugin,
                iron::IronPlugin,
                korbin::KorbinPlugin,
                knut::KnutPlugin,
            ),
            sound::SoundPlugin,
            gfx::GraphicsPlugin,
            (hotbar::HotbarPlugin, building::BuildingPlugin),
            (hud::HudPlugin, perf::PerfPlugin),
            save::SavePlugin,
            console::ConsolePlugin,
            (pause::PausePlugin, worlds::WorldsPlugin, leaves::LeavesPlugin, camp::CampPlugin),
        ))
        .add_systems(Startup, spawn_camera);
    app
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Hdr,
        Projection::Perspective(PerspectiveProjection { fov: 70f32.to_radians(), ..default() }),
        Transform::default(),
        DistanceFog { color: Color::srgb(0.53, 0.72, 0.92), ..default() },
        player::MainCamera,
    ));
}
