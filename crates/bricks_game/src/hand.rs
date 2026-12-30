//! The tool in the player's hand, swinging while it is used.

use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bricks_world::Item;
use bricks_world::items::ITEMS;

use crate::hotbar::Hotbar;
use crate::inventory::Bag;
use crate::mining::{BLOW_LANDS, BLOW_SECONDS, Mining};
use crate::player::MainCamera;
use crate::shapes::{self, Wood};
use crate::testhook::SimClock;

/// Swings per second.
const SWINGS: f32 = 2.2;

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
    clock: Res<SimClock>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<HashMap<Item, Handle<Mesh>>>,
    mut swing: Local<f32>,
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
    tf.translation = Vec3::new(0.34, -0.36, -0.62) + Vec3::new(-0.05, -0.03, -0.1) * s.max(0.0);
    tf.rotation = Quat::from_euler(EulerRot::YXZ, 0.35, -0.35 - 0.75 * s, 0.12);
}
