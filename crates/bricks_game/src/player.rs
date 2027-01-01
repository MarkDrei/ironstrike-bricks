//! First-person player: walking (with collision, gravity, jump) and flying (free, no collision).
//! Input comes from [`Controls`], which keyboard/mouse and the touch overlay fill each frame.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bricks_world::dodge::{self, Dodge};
use bricks_world::physics::{EYE_HEIGHT, SNEAK_FACTOR, SWIM_FACTOR, WALK_SPEED};
use bricks_world::sound::Sound;
use bricks_world::stamina::Effort;
use bricks_world::{Body, MoveInput, Skill};

use crate::beasts::Beast;
use crate::config::Settings;
use crate::console::Console;
use crate::critters::Critter;
use crate::guard::Parry;
use crate::inventory::Bag;
use crate::needs::Condition;
use crate::save::Loaded;
use crate::sound::Sounds;
use crate::testhook::SimClock;
use crate::touch::TouchState;
use crate::ui::{UiClick, capture, ui_click};
use crate::world::{Blocks, Start};

const FLY_SPEED: f32 = 12.0;
/// Metres for one unit of practice.
/// Steps aside only exist while a creature is this close, so nobody falls off a roof while building.
const DODGE_NEAR: f32 = 12.0;
const METRES_RUNNING: f32 = 10.0;
const METRES_SPRINTING: f32 = 12.0;
const METRES_SWIMMING: f32 = 4.0;
const FAST_FACTOR: f32 = 3.0;
const SPRINT_FACTOR: f32 = 1.6;
/// Slower behind a raised shield.
const GUARD_FACTOR: f32 = 0.5;
const MOUSE_SENSITIVITY: f32 = 0.0025;
const MAX_PITCH: f32 = 1.54;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Walk,
    Fly,
    Boat,
}

#[derive(Resource, Debug)]
pub struct Player {
    pub body: Body,
    pub yaw: f32,
    pub pitch: f32,
    pub mode: Mode,
    pub swimming: bool,
    /// A step aside: its direction (x, z) and the seconds since it began.
    dash: Option<(Vec2, f32)>,
}

impl Player {
    /// Flying or swimming: the down button does something.
    pub fn can_sink(&self) -> bool {
        self.mode == Mode::Fly || self.swimming
    }
}

/// Wishes of all input devices for this frame.
#[derive(Resource, Default, Debug)]
pub struct Controls {
    /// x = right, y = forward, each -1..1.
    pub movement: Vec2,
    /// Radians to turn (x = yaw to the right, y = pitch down).
    pub look: Vec2,
    /// Jump while walking, rise while flying.
    pub up: bool,
    /// Sink while flying, dive while swimming.
    pub down: bool,
    pub fast: bool,
    /// Walk slowly, to get close to game.
    pub sneak: bool,
    /// Board or leave the boat.
    pub boat: bool,
    /// Cross to the next (1) or previous (-1) parallel world.
    pub travel: i32,
    /// Mine the block under the screen centre (PC crosshair).
    pub mine: bool,
    /// Mine the block under this screen point (touch hold).
    pub hold_at: Option<Vec2>,
    /// Parry: the button of the phone, or the right mouse button, which does other things, too.
    pub guard: bool,
    pub right: bool,
    /// A mouse button is held down (pulling up buildings).
    pub pull: bool,
    /// Place a block at the screen centre (PC).
    pub place: bool,
    /// Place a block at this screen point (short tap).
    pub tap_at: Option<Vec2>,
    /// Build or give up the plan of the hammer (phone).
    pub build: bool,
    pub discard: bool,
}

#[derive(Component)]
pub struct MainCamera;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Controls>()
            .init_resource::<UiClick>()
            .add_systems(Startup, spawn_player)
            .add_systems(
                PreUpdate,
                (reset_controls, crate::pad::read, ui_click, keyboard_mouse)
                    .chain()
                    .after(bevy::input::InputSystems),
            )
            .add_systems(Update, (move_player, place_camera).chain().after(crate::touch::read_touches));
    }
}

fn spawn_player(mut commands: Commands, settings: Res<Settings>, start: Res<Start>, loaded: Res<Loaded>) {
    let s = start.0;
    let [cx, cy, cz, yaw, pitch] = settings.cam.or(loaded.0.player).unwrap_or([s.x, s.y, s.z, 0.6, -0.15]);
    let fly = settings.start_flying || settings.cam.is_some() && !settings.boat;
    commands.insert_resource(Player {
        body: Body::new([cx, cy, cz]),
        yaw,
        pitch,
        mode: if fly {
            Mode::Fly
        } else if loaded.0.aboard {
            Mode::Boat
        } else {
            Mode::Walk
        },
        swimming: false,
        dash: None,
    });
}

fn reset_controls(mut controls: ResMut<Controls>) {
    *controls = Controls::default();
}

pub fn keyboard_mouse(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    touch: Res<TouchState>,
    click: Res<UiClick>,
    settings: Res<Settings>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut controls: ResMut<Controls>,
) {
    let axis = |neg: KeyCode, pos: KeyCode| keys.pressed(pos) as i32 as f32 - keys.pressed(neg) as i32 as f32;
    controls.movement.x += axis(KeyCode::KeyA, KeyCode::KeyD);
    controls.movement.y += axis(KeyCode::KeyS, KeyCode::KeyW);
    controls.up |= keys.pressed(KeyCode::Space);
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    controls.fast |= shift;
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    controls.down |= ctrl;
    // With Ctrl alone, W would close the page.
    controls.sneak |= ctrl || keys.pressed(KeyCode::KeyC);
    controls.boat |= keys.just_pressed(KeyCode::KeyB);
    // Neighbours on every keyboard: X and, left of it, Y on German ones.
    controls.travel += keys.just_pressed(KeyCode::KeyX) as i32 - keys.just_pressed(KeyCode::KeyZ) as i32;

    // Touch devices also send emulated mouse events: ignore the mouse there.
    if touch.seen || settings.orbit_view {
        return;
    }
    if click.0.is_none()
        && buttons.just_pressed(MouseButton::Left)
        && cursor.grab_mode == CursorGrabMode::None
    {
        capture(&mut cursor);
    }
    if cursor.grab_mode != CursorGrabMode::None {
        controls.look += motion.delta * MOUSE_SENSITIVITY;
        controls.mine |= buttons.pressed(MouseButton::Left) && !buttons.just_pressed(MouseButton::Left);
        controls.right |= buttons.pressed(MouseButton::Right);
        controls.pull |= controls.mine || controls.right;
        controls.place |= buttons.just_pressed(MouseButton::Right);
    }
}

pub fn move_player(
    mut player: ResMut<Player>,
    controls: Res<Controls>,
    clock: Res<SimClock>,
    blocks: Res<Blocks>,
    mut condition: ResMut<Condition>,
    parry: Res<Parry>,
    (beasts, critters): (Query<&Beast>, Query<&Critter>),
    mut dodge: Local<Dodge>,
    mut sounds: ResMut<Sounds>,
    mut bag: ResMut<Bag>,
    mut console: ResMut<Console>,
) {
    let p = &mut *player;
    p.yaw -= controls.look.x;
    p.pitch = (p.pitch - controls.look.y).clamp(-MAX_PITCH, MAX_PITCH);

    let dt = clock.dt;
    if dt <= 0.0 {
        return;
    }
    let forward = Vec2::new(-p.yaw.sin(), -p.yaw.cos());
    let right = Vec2::new(p.yaw.cos(), -p.yaw.sin());
    let m = controls.movement.clamp_length_max(1.0);
    let dir = right * m.x + forward * m.y;
    let mut effort = Effort::Rest;
    match p.mode {
        Mode::Walk => {
            // Water at the hips: the feet may already stand on the bank.
            let [x, y, z] = p.body.pos;
            let depth = blocks.water_depth([x, y + 0.5, z]);
            let water_depth = if depth > 0.0 { depth + 0.5 } else { 0.0 };
            p.swimming = water_depth > 1.0;
            if m.length() > 0.1 {
                let runs = controls.fast && !controls.sneak && !condition.stamina.winded;
                effort = if runs { Effort::Run } else { Effort::Walk };
            }
            if parry.guard.up {
                effort = Effort::Guard;
            }
            let speed = WALK_SPEED
                * condition.needs.strength()
                * condition.mired
                * match effort {
                    Effort::Run => SPRINT_FACTOR,
                    Effort::Guard => GUARD_FACTOR,
                    _ if controls.sneak && !p.swimming => SNEAK_FACTOR,
                    _ => 1.0,
                }
                * if p.swimming {
                    SWIM_FACTOR * bag.skills.factor(Skill::Swimming)
                } else {
                    bag.skills.factor(Skill::Running)
                };
            let here = Vec3::from(p.body.pos);
            let quick = bag.skills.factor(Skill::Sprinting);
            let angry = critters.iter().filter(|c| c.0.is_furious()).map(|c| c.0.body.pos);
            let may = p.body.on_ground
                && !condition.stamina.winded
                && beasts
                    .iter()
                    .map(|b| b.0.body.pos)
                    .chain(angry)
                    .any(|b| here.distance(b.into()) < DODGE_NEAR);
            if let Some([x, y]) = dodge.step(dt, if may { m.to_array() } else { [0.0; 2] }) {
                p.dash = Some((right * x + forward * y, 0.0));
                condition.stamina.spend(dodge::COST, quick);
                sounds.play_as(Sound::Swish, 0.7, 0.6);
            }
            p.dash = p.dash.map(|(way, t)| (way, t + dt)).filter(|(_, t)| *t <= dodge::SECONDS);
            let wish = p.dash.map_or(dir * speed, |(way, _)| way * dodge::SPEED).to_array();
            let input = MoveInput { wish, jump: controls.up, water_depth, dive: controls.down };
            let boxes = blocks.0.boxes_near(p.body.pos, 3.0);
            p.body.step_among(input, dt, &|x, y, z| blocks.solid(x, y, z), &boxes);
            let way = (p.body.pos[0] - x).hypot(p.body.pos[2] - z);
            if p.swimming {
                bag.practise(Skill::Swimming, way / METRES_SWIMMING, &mut console);
            } else if p.body.on_ground {
                bag.practise(Skill::Running, way / METRES_RUNNING, &mut console);
            }
            if effort == Effort::Run {
                bag.practise(Skill::Sprinting, way / METRES_SPRINTING, &mut console);
            }
        }
        // Moved by the boat.
        Mode::Boat => p.swimming = false,
        Mode::Fly => {
            p.swimming = false;
            let speed = FLY_SPEED * if controls.fast { FAST_FACTOR } else { 1.0 };
            let vertical = controls.up as i32 as f32 - controls.down as i32 as f32;
            let v = Vec3::new(dir.x, vertical, dir.y) * speed * dt;
            p.body.pos = (Vec3::from_array(p.body.pos) + v).to_array();
            p.body.on_ground = false;
        }
    }
    let recovery = condition.needs.recovery();
    condition.stamina.step(dt, effort, bag.skills.factor(Skill::Sprinting), recovery);
}

fn place_camera(
    player: Res<Player>,
    settings: Res<Settings>,
    mut cam: Single<&mut Transform, With<MainCamera>>,
) {
    if settings.orbit_view {
        return;
    }
    let [x, y, z] = player.body.pos;
    cam.translation = Vec3::new(x, y + EYE_HEIGHT, z);
    // Leans into a step aside.
    let lean = player.dash.map_or(0.0, |(way, t)| {
        let side = way.dot(Vec2::new(player.yaw.cos(), -player.yaw.sin()));
        -0.07 * side * (t / dodge::SECONDS * std::f32::consts::PI).sin()
    });
    cam.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, lean);
}
