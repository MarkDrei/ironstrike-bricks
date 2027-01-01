//! Gamepads: the sticks fill [`Controls`], most buttons press the keys of the keyboard, and menus get a
//! pointer that the left stick moves and the cross makes jump from button to button.

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bricks_world::Item;
use bricks_world::items::BAR;

use crate::config::Settings;
use crate::console::Console;
use crate::gfx::Graphics;
use crate::hotbar::Hotbar;
use crate::inventory::Bag;
use crate::pause::Pause;
use crate::player::{self, Controls, Player};
use crate::quests::Tale;
use crate::residents::Chat;
use crate::style::ACCENT;
use crate::testhook::SimClock;
use crate::touch::TouchState;
use crate::ui::UiHits;
use crate::worlds::Worlds;

/// Worn sticks do not rest in their middle.
const DEAD: f32 = 0.18;
/// Radians per second.
const LOOK_SPEED: Vec2 = Vec2::new(3.2, 2.2);
/// The pointer crosses this share of the window's height in a second.
const POINTER_SPEED: f32 = 1.1;
const POINTER_SIZE: f32 = 26.0;
/// Seconds the help is shown once a gamepad is found.
const HELP: f32 = 30.0;

#[derive(Resource, Default)]
pub struct Pad {
    /// Used last, not the mouse or a finger.
    active: bool,
    menu: bool,
    pointer: Vec2,
    /// The pointer presses what is under it.
    pub click: Option<Vec2>,
    /// Seconds left for the help.
    pub help: f32,
    runs: bool,
    /// The button that closed a menu is still held: it must not jump or dive.
    spent: bool,
    keys: Vec<KeyCode>,
}

#[cfg(test)]
impl Pad {
    pub fn pointer(&self) -> Vec2 {
        self.pointer
    }
}

#[derive(Component)]
struct Pointer;

pub struct PadPlugin;

impl Plugin for PadPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pad>().add_systems(Startup, spawn).add_systems(Update, show);
    }
}

fn stick(v: Vec2) -> Vec2 {
    let length = v.length().min(1.0);
    v.normalize_or_zero() * ((length - DEAD) / (1.0 - DEAD)).max(0.0)
}

pub fn read(
    pads: Query<&Gamepad>,
    found: Query<(), Added<Gamepad>>,
    (time, clock, settings): (Res<Time>, Res<SimClock>, Res<Settings>),
    window: Single<&Window, With<PrimaryWindow>>,
    hits: UiHits,
    motion: Res<AccumulatedMouseMotion>,
    (pause, gfx, chat): (Res<Pause>, Res<Graphics>, Res<Chat>),
    (bag, tale, me, console): (Res<Bag>, Res<Tale>, Res<Player>, Res<Console>),
    mut worlds: ResMut<Worlds>,
    mut touch: ResMut<TouchState>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut scroll: ResMut<AccumulatedMouseScroll>,
    mut bar: ResMut<Hotbar>,
    mut controls: ResMut<Controls>,
    mut pad: ResMut<Pad>,
) {
    use GamepadButton::*;
    let pad = &mut *pad;
    for key in pad.keys.drain(..) {
        keys.release(key);
    }
    pad.click = None;
    let dt = time.delta_secs().min(0.05);
    pad.help = if found.is_empty() { (pad.help - dt).max(0.0) } else { HELP };
    if pads.is_empty() || settings.orbit_view || console.open {
        pad.active = false;
        return;
    }
    let held = |b| pads.iter().any(|p| p.pressed(b));
    let hit = |b| pads.iter().any(|p| p.just_pressed(b));
    let left = stick(pads.iter().map(Gamepad::left_stick).sum());
    let right = stick(pads.iter().map(Gamepad::right_stick).sum());
    if left != Vec2::ZERO || right != Vec2::ZERO || pads.iter().any(|p| p.get_just_pressed().next().is_some())
    {
        pad.active = true;
        // Like on a PC from now on, until the next touch.
        touch.seen = false;
    } else if motion.delta != Vec2::ZERO || touch.seen {
        pad.active = false;
    }
    let cross = [(DPadLeft, Vec2::NEG_X), (DPadRight, Vec2::X), (DPadUp, Vec2::NEG_Y), (DPadDown, Vec2::Y)];

    let before = pad.menu;
    pad.menu = bag.open || tale.open() || gfx.open || pause.0 || chat.with.is_some();
    pad.spent = (pad.menu || pad.spent) && (held(South) || held(East));
    if pad.menu {
        pad.runs = false;
        if !before {
            pad.pointer = window.size() / 2.0;
        }
        pad.pointer += Vec2::new(left.x, -left.y) * window.height() * POINTER_SPEED * dt;
        if let Some((_, way)) = cross.into_iter().find(|(b, _)| hit(*b)) {
            pad.pointer = hits.next(pad.pointer, way).unwrap_or(pad.pointer);
        }
        pad.pointer = pad.pointer.clamp(Vec2::ZERO, window.size());
        pad.click = hit(South).then_some(pad.pointer);
        if hit(North) && bag.open {
            pad.keys.push(KeyCode::KeyE);
        } else if hit(East) || hit(Start) {
            if worlds.open {
                worlds.open = worlds.typing();
            } else {
                pad.keys.push(match (gfx.open, pause.0) {
                    (true, _) => KeyCode::KeyG,
                    (_, true) => KeyCode::KeyP,
                    _ => KeyCode::Escape,
                });
            }
        }
    } else {
        let hammer = bar.held(&bag) == Some(Item::Hammer);
        controls.movement += left;
        // Finer near the middle.
        controls.look += Vec2::new(right.x, -right.y) * right.length() * LOOK_SPEED * clock.dt;
        pad.runs = (pad.runs || hit(LeftThumb)) && left != Vec2::ZERO;
        controls.fast |= pad.runs;
        controls.up |= held(South) && !pad.spent;
        controls.down |= held(East) && !pad.spent;
        controls.sneak |= controls.down;
        // The triggers are the two mouse buttons.
        controls.mine |= held(RightTrigger2);
        controls.right |= held(LeftTrigger2);
        controls.pull |= held(RightTrigger2) || held(LeftTrigger2);
        controls.place |= hit(LeftTrigger2);
        scroll.delta.y += hit(LeftTrigger) as i32 as f32 - hit(RightTrigger) as i32 as f32;
        let side = hit(DPadRight) as i32 - hit(DPadLeft) as i32;
        if me.mode == player::Mode::Boat {
            controls.travel += side;
        } else if side != 0 {
            bar.selected = (bar.selected as i32 + side).rem_euclid(BAR as i32) as usize;
        }
        controls.boat |= hit(West) && !hammer;
        let pressed = [
            (West, KeyCode::KeyQ, hammer),
            (North, KeyCode::KeyE, true),
            (Select, KeyCode::KeyJ, true),
            (DPadUp, KeyCode::KeyH, true),
            (DPadDown, KeyCode::KeyG, true),
            (Start, KeyCode::KeyP, true),
        ];
        pad.keys.extend(pressed.iter().filter(|(b, _, on)| *on && hit(*b)).map(|(_, key, _)| *key));
    }
    for &key in &pad.keys {
        keys.press(key);
    }
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: Val::Px(POINTER_SIZE),
            height: Val::Px(POINTER_SIZE),
            border: UiRect::all(Val::Px(3.0)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(ACCENT.with_alpha(0.25)),
        BorderColor::all(ACCENT),
        GlobalZIndex(20),
        Visibility::Hidden,
        Pointer,
    ));
}

fn show(pad: Res<Pad>, pointer: Single<(&mut Node, &mut Visibility), With<Pointer>>) {
    let (mut node, mut visible) = pointer.into_inner();
    let on = pad.menu && pad.active;
    visible.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    if on {
        let corner = pad.pointer - POINTER_SIZE / 2.0;
        (node.left, node.top) = (Val::Px(corner.x), Val::Px(corner.y));
    }
}
