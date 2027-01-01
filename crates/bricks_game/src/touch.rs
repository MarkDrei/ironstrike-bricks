//! On-screen controller for touch devices (landscape): a floating stick on the left, look by
//! dragging on the right (holding still there mines, a short tap builds), buttons bottom right. Appears after the first touch.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::boat::Ship;
use crate::building::Building;
use crate::config::Settings;
use crate::guard::is_armed;
use crate::hotbar::Hotbar;
use crate::inventory::Bag;
use crate::player::{Controls, Mode, Player};
use crate::style::{Drawing, Icon, Style};
use crate::testhook::SimClock;
use crate::ui::UiHits;

const LOOK_SENSITIVITY: f32 = 0.006;
/// Touches starting in this share of width and height at the lower left move the stick: a quarter of the screen.
const STICK_AREA: Vec2 = Vec2::new(0.4, 0.62);
/// The finger this many times further out than the ring of the stick makes the player run.
const RUN_PULL: f32 = 1.5;
/// A look touch that stays within this many pixels is a hold (mining), not a drag.
const HOLD_SLOP: f32 = 12.0;
/// A still touch released within this many seconds is a tap (place a block).
pub const TAP_SECONDS: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Component)]
pub enum Button {
    Jump,
    Down,
    Boat,
    WorldDown,
    WorldUp,
    Guard,
    Build,
    Discard,
}

impl Button {
    const ALL: [Button; 8] = [
        Button::Jump,
        Button::Down,
        Button::Boat,
        Button::WorldDown,
        Button::WorldUp,
        Button::Guard,
        Button::Build,
        Button::Discard,
    ];

    /// Buttons without effect are hidden and let touches through.
    fn usable(self, player: &Player, ship: &Ship, armed: bool, plan: bool) -> bool {
        match self {
            Button::Jump => player.mode != Mode::Boat,
            Button::Down => player.can_sink(),
            Button::Boat => ship.usable,
            Button::WorldDown => ship.passage[0],
            Button::WorldUp => ship.passage[1],
            Button::Guard => armed && player.mode == Mode::Walk,
            Button::Build | Button::Discard => plan,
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
    /// The finger pulls up a building: it does not turn the view.
    pub grip: bool,
    buttons: HashMap<u64, Button>,
}

struct Layout {
    stick_home: Vec2,
    stick_radius: f32,
    buttons: [(Button, Vec2, f32); 8],
}

fn layout(w: f32, h: f32) -> Layout {
    let s = (w.min(h) / 400.0).clamp(0.8, 1.6);
    Layout {
        stick_home: Vec2::new(104.0 * s, h - 104.0 * s),
        stick_radius: 65.0 * s,
        buttons: [
            (Button::Jump, Vec2::new(w - 78.0 * s, h - 82.0 * s), 44.0 * s),
            (Button::Down, Vec2::new(w - 172.0 * s, h - 56.0 * s), 32.0 * s),
            (Button::Boat, Vec2::new(w - 146.0 * s, h - 146.0 * s), 32.0 * s),
            (Button::WorldDown, Vec2::new(w - 216.0 * s, h - 196.0 * s), 28.0 * s),
            (Button::WorldUp, Vec2::new(w - 136.0 * s, h - 226.0 * s), 28.0 * s),
            (Button::Guard, Vec2::new(w - 62.0 * s, h - 178.0 * s), 34.0 * s),
            // In the place of the parry: nobody holds a weapon and the hammer.
            (Button::Build, Vec2::new(w - 62.0 * s, h - 178.0 * s), 38.0 * s),
            (Button::Discard, Vec2::new(w - 62.0 * s, h - 256.0 * s), 28.0 * s),
        ],
    }
}

#[derive(Component)]
struct StickBase;
#[derive(Component)]
struct StickKnob;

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
    bag: Res<Bag>,
    bar: Res<Hotbar>,
    building: Res<Building>,
    mut state: ResMut<TouchState>,
    mut controls: ResMut<Controls>,
) {
    let l = layout(window.width(), window.height());
    let armed = is_armed(&bag, &bar);
    for t in touches.iter_just_pressed() {
        state.seen = true;
        let p = t.start_position();
        if hits.at(p).is_some() {
            continue;
        }
        if let Some(&(b, ..)) = l.buttons.iter().find(|(b, c, r)| {
            b.usable(&player, &ship, armed, building.waits()) && p.distance(*c) <= *r * 1.15
        }) {
            state.buttons.insert(t.id(), b);
            match b {
                Button::Boat => controls.boat = true,
                Button::WorldDown => controls.travel = -1,
                Button::WorldUp => controls.travel = 1,
                Button::Build => controls.build = true,
                Button::Discard => controls.discard = true,
                Button::Jump | Button::Down | Button::Guard => {}
            }
        } else if p.x < window.width() * STICK_AREA.x
            && p.y > window.height() * (1.0 - STICK_AREA.y)
            && state.stick.is_none()
        {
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
        let v = (t.position() - origin) / l.stick_radius;
        // Pulled far out of its ring: run.
        controls.fast |= v.length() > RUN_PULL;
        let v = v.clamp_length_max(1.0);
        controls.movement += Vec2::new(v.x, -v.y);
    }
    if let Some(t) = state.look.and_then(|id| touches.get_pressed(id)) {
        state.look_moved |= !state.grip && t.distance().length() > HOLD_SLOP;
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
            Button::Guard => controls.guard = true,
            _ => {}
        }
    }
}

fn spawn_overlay(mut commands: Commands, style: Res<Style>) {
    let hidden = (Node { position_type: PositionType::Absolute, ..default() }, Visibility::Hidden);
    commands.spawn((hidden.clone(), style.icon(Icon::Stick, false), StickBase));
    commands.spawn((hidden.clone(), style.icon(Icon::Knob, false), StickKnob));
    for b in Button::ALL {
        commands.spawn((hidden.clone(), MaterialNode::<Drawing>::default(), b));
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
    (bag, bar, building): (Res<Bag>, Res<Hotbar>, Res<Building>),
    touches: Res<Touches>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut base: Single<(&mut Node, &mut Visibility), (With<StickBase>, Without<StickKnob>, Without<Button>)>,
    mut knob: Single<(&mut Node, &mut Visibility), (With<StickKnob>, Without<StickBase>, Without<Button>)>,
    mut buttons: Query<
        (&Button, &mut Node, &mut Visibility, &mut MaterialNode<Drawing>),
        (Without<StickBase>, Without<StickKnob>),
    >,
    style: Res<Style>,
) {
    let show = state.seen && !settings.orbit_view;
    let vis = if show { Visibility::Inherited } else { Visibility::Hidden };
    let l = layout(window.width(), window.height());

    let (origin, knob_pos) = match state.stick.and_then(|(id, o)| touches.get_pressed(id).map(|t| (o, t))) {
        // The knob leaves its ring while running.
        Some((o, t)) => {
            let pull = t.position() - o;
            let runs = pull.length() > l.stick_radius * RUN_PULL;
            (o, o + pull.clamp_length_max(l.stick_radius * if runs { 1.3 } else { 1.0 }))
        }
        None => (l.stick_home, l.stick_home),
    };
    place(&mut base.0, origin, l.stick_radius);
    *base.1 = vis;
    place(&mut knob.0, knob_pos, l.stick_radius * 0.4);
    *knob.1 = vis;

    for (b, mut node, mut v, mut drawing) in &mut buttons {
        let Some(&(_, c, r)) = l.buttons.iter().find(|(x, ..)| x == b) else { continue };
        place(&mut node, c, r);
        let active = b.usable(&player, &ship, is_armed(&bag, &bar), building.waits());
        *v = if show && active { Visibility::Inherited } else { Visibility::Hidden };
        let pressed = state.buttons.values().any(|x| x == b);
        let icon = match (b, player.mode) {
            (Button::Jump, _) => Icon::Up,
            (Button::Down, _) => Icon::Down,
            (Button::Boat, Mode::Boat) => Icon::Leave,
            (Button::Boat, _) => Icon::Boat,
            (Button::WorldDown, _) => Icon::WorldDown,
            (Button::WorldUp, _) => Icon::WorldUp,
            (Button::Guard, _) => Icon::Shield,
            (Button::Build, _) => Icon::Tick,
            (Button::Discard, _) => Icon::Cross,
        };
        drawing.set_if_neq(style.icon(icon, pressed));
    }
}
