//! Pause with P, Escape, the button, or when the game loses the focus. While paused nothing moves
//! and nothing is drawn (except right after input), so it uses next to no power.

use std::time::Duration;

use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bevy::winit::{UpdateMode, WinitSettings};

use crate::config::Settings;
use crate::inventory::Bag;
use crate::ui::{Clickable, UiClick, release};

#[derive(Resource, Default)]
pub struct Pause(pub bool);

#[derive(Component)]
struct PauseButton;
#[derive(Component)]
struct Overlay;

pub struct PausePlugin;

impl Plugin for PausePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pause>()
            .add_systems(Startup, spawn)
            .add_systems(PreUpdate, pause.after(crate::ui::ui_click).before(crate::player::keyboard_mouse));
    }
}

fn spawn(mut commands: Commands, settings: Res<Settings>) {
    let text = |s: &str, size: f32| (Text::new(s), TextFont::from_font_size(size), TextColor(Color::WHITE));
    if !settings.test || settings.menu {
        commands.spawn((
            text("Pause", 16.0),
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(6.0),
                // Left of the graphics button.
                right: Val::Px(188.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(9.0)),
                ..default()
            },
            Clickable,
            Name::new("pause"),
            PauseButton,
        ));
    }
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(8.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.55)),
            GlobalZIndex(5),
            Visibility::Hidden,
            Overlay,
        ))
        .with_children(|c| {
            c.spawn(text("Pause", 40.0));
            c.spawn(text("Weiter mit P, Klick oder Tippen", 18.0));
        });
}

fn pause(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut touches: ResMut<Touches>,
    click: Res<UiClick>,
    buttons: Query<(), With<PauseButton>>,
    settings: Res<Settings>,
    bag: Res<Bag>,
    window: Single<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut state: ResMut<Pause>,
    mut winit: ResMut<WinitSettings>,
    mut overlay: Single<&mut Visibility, With<Overlay>>,
) {
    let (window, mut cursor) = window.into_inner();
    let was = state.0;
    let locked = cursor.grab_mode != CursorGrabMode::None;
    let button = click.0.is_some_and(|e| buttons.contains(e));
    if keys.just_pressed(KeyCode::KeyP) || button {
        state.0 = !was;
    } else if was {
        // Presses on other buttons (graphics) keep the pause.
        let tapped: Vec<u64> = touches.iter_just_pressed().map(|t| t.id()).collect();
        if click.0.is_none() && (mouse.just_pressed(MouseButton::Left) || !tapped.is_empty()) {
            state.0 = false;
            // This tap must not build or mine.
            for id in tapped {
                touches.clear_just_pressed(id);
            }
        }
    } else if keys.just_pressed(KeyCode::Escape) && !bag.open || !settings.test && lost_focus(window, locked)
    {
        state.0 = true;
    }
    if state.0 == was {
        return;
    }
    if state.0 {
        release(&mut cursor);
        // Only wake up for input.
        let sleep = UpdateMode::reactive_low_power(Duration::from_secs(3600));
        *winit = WinitSettings { focused_mode: sleep, unfocused_mode: sleep };
    } else {
        *winit = WinitSettings::game();
    }
    **overlay = if state.0 { Visibility::Inherited } else { Visibility::Hidden };
}

/// The browser frees the mouse on Escape without telling the game about the key.
#[cfg(target_arch = "wasm32")]
fn lost_focus(_: &Window, locked: bool) -> bool {
    use std::cell::Cell;
    thread_local!(static HELD: Cell<bool> = const { Cell::new(false) });
    let Some(document) = web_sys::window().and_then(|w| w.document()) else { return false };
    let held = document.pointer_lock_element().is_some();
    // The lock starts some frames after the request: only its end counts.
    let ended = HELD.replace(held) && !held && locked;
    ended || !document.has_focus().unwrap_or(true)
}

#[cfg(not(target_arch = "wasm32"))]
fn lost_focus(window: &Window, _: bool) -> bool {
    !window.focused
}
