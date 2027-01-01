//! The tool in the player's hand, swinging while it is used.

use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bricks_world::Item;
use bricks_world::items::{ITEMS, Tool};

use crate::beasts::moves::key;
use crate::guard::Parry;
use crate::hotbar::Hotbar;
use crate::inventory::Bag;
use crate::mining::{BLOW_LANDS, BLOW_SECONDS, HEAVY_LANDS, HEAVY_SECONDS, Mining};
use crate::needs::Condition;
use crate::player::MainCamera;
use crate::shapes::{self, Wood};
use crate::testhook::SimClock;

/// Swings per second.
const SWINGS: f32 = 2.2;

/// Trembling of a hand in the moment `t`, in metres and radians: fast, uneven, and in bursts.
pub fn tremble(t: f32, much: f32) -> (Vec3, Quat) {
    let burst = 0.65 + 0.35 * (t * 1.7).sin() * (t * 0.61).cos();
    let wave = |a: f32, b: f32| ((t * a).sin() + 0.6 * (t * b + 1.0).sin()) * much * burst;
    let place = Vec3::new(wave(61.0, 37.0), wave(53.0, 43.0), 0.0) * 0.012;
    let turn = Quat::from_euler(
        EulerRot::YXZ,
        wave(47.0, 71.0) * 0.055,
        wave(59.0, 33.0) * 0.08,
        wave(41.0, 67.0) * 0.08,
    );
    (place, turn)
}

#[derive(Component)]
struct Hand;

pub struct HandPlugin;

impl Plugin for HandPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn).add_systems(Update, hold);
    }
}

fn spawn(mut commands: Commands, wood: Res<Wood>, camera: Single<Entity, With<MainCamera>>) {
    commands.entity(*camera).with_children(|c| {
        c.spawn((
            Mesh3d::default(),
            MeshMaterial3d(wood.0.clone()),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
            Hand,
        ));
    });
}

fn hold(
    bag: Res<Bag>,
    bar: Res<Hotbar>,
    mining: Res<Mining>,
    (clock, condition): (Res<SimClock>, Res<Condition>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<HashMap<Item, Handle<Mesh>>>,
    mut swing: Local<f32>,
    parry: Res<Parry>,
    // Where a blow with the sword began.
    mut from: Local<[f32; 6]>,
    wood: Res<Wood>,
    mut hand: Single<
        (&mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>, &mut Transform, &mut Visibility),
        With<Hand>,
    >,
) {
    if made.is_empty() {
        for (item, ..) in ITEMS {
            if let Item::Tool(tool, stuff) = item {
                made.insert(item, meshes.add(shapes::tool(tool, stuff)));
            }
        }
        made.insert(Item::Hammer, meshes.add(shapes::hammer()));
        made.insert(Item::Knife, meshes.add(shapes::knife()));
        made.insert(Item::Rake, meshes.add(shapes::rake()));
        made.insert(Item::StarHammer, meshes.add(shapes::star_hammer()));
    }
    let (mesh, material, tf, visible) = &mut *hand;
    let held = bar.held(&bag);
    let Some(m) = held.and_then(|item| made.get(&item)) else {
        **visible = Visibility::Hidden;
        return;
    };
    **visible = Visibility::Inherited;
    if mesh.0 != *m {
        mesh.0 = m.clone();
        let shines = match held {
            Some(Item::Tool(_, stuff)) => stuff.shine().is_some(),
            held => held == Some(Item::StarHammer),
        };
        material.0 = if shines { wood.1.clone() } else { wood.0.clone() };
    }
    // Finish a swing that has begun, then rest.
    if mining.working || *swing > 0.0 {
        *swing += clock.dt * SWINGS;
        if *swing >= 1.0 {
            *swing = if mining.working { *swing - 1.0 } else { 0.0 };
        }
    }
    // Slow back, fast forward.
    let mut s = (*swing * *swing * std::f32::consts::TAU).sin();
    // A blow is furthest forward in the moment it lands.
    let t = mining.swing;
    if t < BLOW_SECONDS {
        *swing = 0.0;
        s = if t < BLOW_LANDS {
            -0.6 + 1.8 * (t / BLOW_LANDS).powi(2)
        } else {
            1.2 * (1.0 - (t - BLOW_LANDS) / (BLOW_SECONDS - BLOW_LANDS))
        };
    }
    let mut at = [0.34 - 0.05 * s.max(0.0), -0.36 - 0.03 * s.max(0.0), -0.62 - 0.1 * s.max(0.0)];
    let mut turn = [0.35, -0.35 - 0.75 * s, 0.12];
    let sword = matches!(held, Some(Item::Tool(Tool::Sword, _) | Item::StarHammer));
    let length = if mining.row == 2 { HEAVY_SECONDS } else { BLOW_SECONDS };
    if sword && t < length {
        if t <= clock.dt {
            *from = pose_of(tf);
        }
        let blow = sword_blow(mining.row, t, *from);
        (at, turn) = ([blow[0], blow[1], blow[2]], [blow[3], blow[4], blow[5]]);
    }
    // Across in front of the face; a shield does that better.
    let raised = if parry.cover.is_some_and(|c| !c.shield) { parry.raised } else { 0.0 };
    let guard = ([0.24, -0.16, -0.55 + 0.13 * parry.jolt], [0.3, 0.1 + 0.2 * parry.jolt, 1.25]);
    let mix = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * raised);
    (at, turn) = (mix(at, guard.0), mix(turn, guard.1));
    tf.translation = at.into();
    tf.rotation = Quat::from_euler(EulerRot::YXZ, turn[0], turn[1], turn[2]);
    let (place, shiver) = tremble(clock.seconds, condition.needs.tremor());
    tf.translation += place;
    tf.rotation *= shiver;
    if mining.working && mining.slips {
        // Slides off the block.
        tf.translation += Vec3::new(0.1, -0.03, 0.0) * s.max(0.0);
        tf.rotation *= Quat::from_rotation_z(-0.5 * s.max(0.0));
    }
}

/// Place, then the turns around the upright, the sideways and the forward axis.
fn pose_of(tf: &Transform) -> [f32; 6] {
    let (p, (a, b, c)) = (tf.translation, tf.rotation.to_euler(EulerRot::YXZ));
    [p.x, p.y, p.z, a, b, c]
}

/// The sword in the moment `t` of a blow: from the right, back from the left, then heavily from above.
fn sword_blow(row: usize, t: f32, from: [f32; 6]) -> [f32; 6] {
    let rest = [0.34, -0.36, -0.62, 0.35, -0.35, 0.12];
    let keys: &[(f32, [f32; 6])] = match row {
        0 => &[
            (0.0, from),
            (0.06, [0.42, -0.12, -0.6, -0.5, 0.0, -0.9]),
            (BLOW_LANDS + 0.06, [-0.34, -0.26, -0.62, 0.9, -0.9, 1.2]),
            (BLOW_LANDS + 0.14, [-0.34, -0.28, -0.6, 0.9, -0.9, 1.2]),
            (BLOW_SECONDS, rest),
        ],
        1 => &[
            (0.0, from),
            (0.06, [-0.4, -0.12, -0.6, 0.6, 0.0, 1.0]),
            (BLOW_LANDS + 0.06, [0.4, -0.3, -0.62, -0.7, -0.9, -1.1]),
            (BLOW_LANDS + 0.14, [0.4, -0.32, -0.6, -0.7, -0.9, -1.1]),
            (BLOW_SECONDS, rest),
        ],
        _ => &[
            (0.0, from),
            (0.15, [0.16, 0.12, -0.5, 0.1, 0.7, 0.05]),
            (HEAVY_LANDS + 0.03, [0.08, -0.4, -0.75, 0.1, -1.5, 0.0]),
            (HEAVY_LANDS + 0.22, [0.08, -0.4, -0.75, 0.1, -1.5, 0.0]),
            (HEAVY_SECONDS, rest),
        ],
    };
    std::array::from_fn(|i| {
        let mut curve = [(0.0, 0.0); 5];
        curve.iter_mut().zip(keys).for_each(|(c, (at, pose))| *c = (*at, pose[i]));
        key(t, &curve)
    })
}
