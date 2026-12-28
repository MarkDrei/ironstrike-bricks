//! On-screen controller for touch devices (landscape): a floating stick on the left, look by
//! dragging on the right (holding still there mines, a short tap builds), buttons bottom right. Appears after the first touch.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::boat::Ship;
use crate::config::Settings;
use crate::player::{Controls, Mode, Player};
use crate::testhook::SimClock;
use crate::ui::UiHits;

const LOOK_SENSITIVITY: f32 = 0.006;
/// Touches starting left of this share of the width move the stick.
const STICK_AREA: f32 = 0.45;
/// A look touch that stays within this many pixels is a hold (mining), not a drag.
const HOLD_SLOP: f32 = 12.0;
/// A still touch released within this many seconds is a tap (place a block).
const TAP_SECONDS: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Component)]
pub enum Button {
    Jump,
    Down,
    Fly,
    Boat,
    WorldDown,
    WorldUp,
}

impl Button {
    const ALL: [Button; 6] =
        [Button::Jump, Button::Down, Button::Fly, Button::Boat, Button::WorldDown, Button::WorldUp];

    /// Buttons without effect are hidden and let touches through.
    fn usable(self, player: &Player, ship: &Ship) -> bool {
        match self {
            Button::Jump => player.mode != Mode::Boat,
            Button::Fly => true,
            Button::Down => player.can_sink(),
            Button::Boat => ship.usable,
            Button::WorldDown => ship.passage[0],
            Button::WorldUp => ship.passage[1],
        }
    }
}

#[derive(Resource, Default)]
pub struct TouchState {
    /// A touch happened: this is a touch device, show the overlay and ignore emulated mouse input.
    pub seen: bool,
    stick: Option<(u64, Vec2)>,
    look: Option<u64>,
    /// The look touch moved: it turns the view instead of mining.
    look_moved: bool,
    look_seconds: f32,
    buttons: HashMap<u64, Button>,
}

struct Layout {
    scale: f32,
    stick_home: Vec2,
    stick_radius: f32,
    buttons: [(Button, Vec2, f32); 6],
}

fn layout(w: f32, h: f32) -> Layout {
    let s = (w.min(h) / 400.0).clamp(0.8, 1.6);
    Layout {
        scale: s,
        stick_home: Vec2::new(120.0 * s, h - 120.0 * s),
        stick_radius: 65.0 * s,
        buttons: [
            (Button::Jump, Vec2::new(w - 95.0 * s, h - 95.0 * s), 55.0 * s),
            (Button::Down, Vec2::new(w - 215.0 * s, h - 70.0 * s), 42.0 * s),
            (Button::Fly, Vec2::new(w - 85.0 * s, h - 230.0 * s), 38.0 * s),
            (Button::Boat, Vec2::new(w - 185.0 * s, h - 185.0 * s), 38.0 * s),
            (Button::WorldDown, Vec2::new(w - 275.0 * s, h - 225.0 * s), 38.0 * s),
            (Button::WorldUp, Vec2::new(w - 180.0 * s, h - 285.0 * s), 38.0 * s),
        ],
    }
}

#[derive(Component)]
struct StickBase;
#[derive(Component)]
struct StickKnob;
#[derive(Component)]
struct ButtonLabel(Button);

pub struct TouchPlugin;

impl Plugin for TouchPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TouchState>()
            .add_systems(
                Startup,
                (spawn_overlay, |s: Res<Settings>, mut t: ResMut<TouchState>| t.seen |= s.touch_ui),
            )
            .add_systems(Update, (read_touches, draw_overlay).chain());
    }
}

/// Turns the current touches into [`Controls`].
pub fn read_touches(
    touches: Res<Touches>,
    window: Single<&Window, With<PrimaryWindow>>,
    player: Res<Player>,
    ship: Res<Ship>,
    clock: Res<SimClock>,
    hits: UiHits,
    mut state: ResMut<TouchState>,
    mut controls: ResMut<Controls>,
) {
    let l = layout(window.width(), window.height());
    for t in touches.iter_just_pressed() {
        state.seen = true;
        let p = t.start_position();
        if hits.at(p).is_some() {
            continue;
        }
        if let Some(&(b, ..)) =
            l.buttons.iter().find(|(b, c, r)| b.usable(&player, &ship) && p.distance(*c) <= *r * 1.15)
        {
            state.buttons.insert(t.id(), b);
            match b {
                Button::Fly => controls.toggle_fly = true,
                Button::Boat => controls.boat = true,
                Button::WorldDown => controls.travel = -1,
                Button::WorldUp => controls.travel = 1,
                Button::Jump | Button::Down => {}
            }
        } else if p.x < window.width() * STICK_AREA && state.stick.is_none() {
            state.stick = Some((t.id(), p));
        } else if state.look.is_none() {
            state.look = Some(t.id());
            state.look_moved = false;
            state.look_seconds = 0.0;
        }
    }
    // Forget released touches.
    let alive = |id: u64| touches.get_pressed(id).is_some();
    state.buttons.retain(|id, _| alive(*id));
    if state.stick.is_some_and(|(id, _)| !alive(id)) {
        state.stick = None;
    }
    if let Some(id) = state.look.filter(|&id| !alive(id)) {
        if !state.look_moved && state.look_seconds < TAP_SECONDS {
            controls.tap_at = touches.get_released(id).map(|t| t.position());
        }
        state.look = None;
    }

    if let Some((id, origin)) = state.stick
        && let Some(t) = touches.get_pressed(id)
    {
        let v = ((t.position() - origin) / l.stick_radius).clamp_length_max(1.0);
        controls.movement += Vec2::new(v.x, -v.y);
    }
    if let Some(t) = state.look.and_then(|id| touches.get_pressed(id)) {
        state.look_moved |= t.distance().length() > HOLD_SLOP;
        if state.look_moved {
            controls.look += t.delta() * LOOK_SENSITIVITY;
        } else {
            state.look_seconds += clock.dt;
            controls.hold_at = Some(t.position());
        }
    }
    for b in state.buttons.values() {
        match b {
            Button::Jump => controls.up = true,
            Button::Down => controls.down = true,
            _ => {}
        }
    }
}

fn circle(color: Color) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            border_radius: BorderRadius::MAX,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(color),
        Visibility::Hidden,
    )
}

fn spawn_overlay(mut commands: Commands) {
    commands.spawn((circle(Color::srgba(1.0, 1.0, 1.0, 0.18)), StickBase));
    commands.spawn((circle(Color::srgba(1.0, 1.0, 1.0, 0.45)), StickKnob));
    for b in Button::ALL {
        commands.spawn((circle(Color::srgba(1.0, 1.0, 1.0, 0.25)), b)).with_children(|c| {
            c.spawn((
                Text::new(""),
                TextFont::from_font_size(16.0),
                TextColor(Color::srgba(1.0, 1.0, 1.0, 0.9)),
                ButtonLabel(b),
            ));
        });
    }
}

fn place(node: &mut Node, center: Vec2, radius: f32) {
    node.left = Val::Px(center.x - radius);
    node.top = Val::Px(center.y - radius);
    node.width = Val::Px(radius * 2.0);
    node.height = Val::Px(radius * 2.0);
}

fn draw_overlay(
    state: Res<TouchState>,
    settings: Res<Settings>,
    player: Res<Player>,
    ship: Res<Ship>,
    touches: Res<Touches>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut base: Single<(&mut Node, &mut Visibility), (With<StickBase>, Without<StickKnob>, Without<Button>)>,
    mut knob: Single<(&mut Node, &mut Visibility), (With<StickKnob>, Without<StickBase>, Without<Button>)>,
    mut buttons: Query<
        (&Button, &mut Node, &mut Visibility, &mut BackgroundColor),
        (Without<StickBase>, Without<StickKnob>),
    >,
    mut labels: Query<(&ButtonLabel, &mut Text, &mut TextFont)>,
) {
    let show = state.seen && !settings.orbit_view;
    let vis = if show { Visibility::Inherited } else { Visibility::Hidden };
    let l = layout(window.width(), window.height());

    let (origin, knob_pos) = match state.stick.and_then(|(id, o)| touches.get_pressed(id).map(|t| (o, t))) {
        Some((o, t)) => (o, o + (t.position() - o).clamp_length_max(l.stick_radius)),
        None => (l.stick_home, l.stick_home),
    };
    place(&mut base.0, origin, l.stick_radius);
    *base.1 = vis;
    place(&mut knob.0, knob_pos, l.stick_radius * 0.45);
    *knob.1 = vis;

    for (b, mut node, mut v, mut bg) in &mut buttons {
        let Some(&(_, c, r)) = l.buttons.iter().find(|(x, ..)| x == b) else { continue };
        place(&mut node, c, r);
        let active = b.usable(&player, &ship);
        *v = if show && active { Visibility::Inherited } else { Visibility::Hidden };
        let pressed = state.buttons.values().any(|x| x == b);
        bg.0 = Color::srgba(1.0, 1.0, 1.0, if pressed { 0.45 } else { 0.25 });
    }
    for (label, mut text, mut font) in &mut labels {
        let s = match (label.0, player.mode) {
            (Button::Jump, Mode::Fly) => "Hoch",
            (Button::Jump, _) => "Sprung",
            (Button::Down, _) => "Runter",
            (Button::Fly, Mode::Fly) => "Laufen",
            (Button::Fly, _) => "Flug",
            (Button::Boat, Mode::Boat) => "Raus",
            (Button::Boat, _) => "Boot",
            (Button::WorldDown, _) => "Welt -",
            (Button::WorldUp, _) => "Welt +",
        };
        if text.0 != s {
            text.0 = s.to_string();
        }
        let size = 15.0 * l.scale;
        if font.font_size != size.into() {
            *font = TextFont::from_font_size(size);
        }
    }
}
