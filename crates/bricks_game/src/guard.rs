//! The player parries: when sword or shield are raised, the shield on the left arm, and what a hit does to it.

use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bricks_world::Item;
use bricks_world::guard::{Caught, Cover, Guard, shield};
use bricks_world::items::{Material as Stuff, Tool};

use crate::hotbar::Hotbar;
use crate::inventory::Bag;
use crate::needs::Condition;
use crate::player::{Controls, MainCamera, Mode, Player};
use crate::shapes::{self, Wood};
use crate::testhook::SimClock;

#[derive(Resource, Default)]
pub struct Parry {
    pub guard: Guard,
    pub cover: Option<Cover>,
    /// 0..1, how far it is raised on the screen.
    pub raised: f32,
    /// 1 right after a hit was caught, fades.
    pub jolt: f32,
}

impl Parry {
    pub fn caught(&mut self, how: Caught) {
        self.jolt = if how == Caught::Moment { 1.0 } else { 0.6 };
    }
}

/// The hand or the arm holds something made for parrying (then the phone shows the button).
pub fn is_armed(bag: &Bag, bar: &Hotbar) -> bool {
    let held = bar.held(bag);
    shield(&bag.items).is_some() || matches!(held, Some(Item::Tool(Tool::Sword, _) | Item::StarHammer))
}

#[derive(Component)]
pub struct Arm;

pub struct GuardPlugin;

impl Plugin for GuardPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Parry>()
            .add_systems(PostStartup, spawn)
            .add_systems(Update, raise.after(crate::touch::read_touches).before(crate::player::move_player))
            .add_systems(Update, show.after(raise));
    }
}

fn raise(
    controls: Res<Controls>,
    bag: Res<Bag>,
    bar: Res<Hotbar>,
    player: Res<Player>,
    condition: Res<Condition>,
    clock: Res<SimClock>,
    mut parry: ResMut<Parry>,
) {
    if clock.dt <= 0.0 {
        return;
    }
    let held = bar.held(&bag);
    parry.cover = Cover::of(held, shield(&bag.items));
    // The right mouse button also places blocks.
    let free = matches!(held, Some(Item::Tool(..) | Item::StarHammer | Item::Shield(_)));
    let wants = parry.cover.is_some()
        && (controls.guard || controls.right && free)
        && player.mode == Mode::Walk
        && !condition.stamina.winded;
    parry.guard.step(clock.dt, wants);
    let goal = wants as u8 as f32;
    parry.raised += (goal - parry.raised) * (1.0 - (-clock.dt * 22.0).exp());
    parry.jolt *= (-clock.dt * 9.0).exp();
}

fn spawn(mut commands: Commands, wood: Res<Wood>, camera: Single<Entity, With<MainCamera>>) {
    commands.spawn((
        Mesh3d::default(),
        MeshMaterial3d(wood.0.clone()),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
        Arm,
        ChildOf(*camera),
    ));
}

fn show(
    bag: Res<Bag>,
    bar: Res<Hotbar>,
    parry: Res<Parry>,
    (clock, condition): (Res<SimClock>, Res<Condition>),
    wood: Res<Wood>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<HashMap<Stuff, Handle<Mesh>>>,
    arm: Single<
        (&mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>, &mut Transform, &mut Visibility),
        With<Arm>,
    >,
) {
    let (mut mesh, mut material, mut tf, mut visible) = arm.into_inner();
    // Only with a weapon or while parrying: otherwise it would hide the view for nothing.
    let armed =
        matches!(bar.held(&bag), Some(Item::Tool(Tool::Sword, _) | Item::StarHammer | Item::Shield(_)));
    let Some(stuff) = shield(&bag.items).filter(|_| armed || parry.raised > 0.02) else {
        visible.set_if_neq(Visibility::Hidden);
        return;
    };
    visible.set_if_neq(Visibility::Inherited);
    let wanted = made.entry(stuff).or_insert_with(|| meshes.add(shapes::shield(stuff)));
    if mesh.0 != *wanted {
        mesh.0 = wanted.clone();
        material.0 = if stuff.shine().is_some() { wood.1.clone() } else { wood.0.clone() };
    }
    let (u, jolt) = (parry.raised, parry.jolt);
    let (low, high) = (Vec3::new(-0.52, -0.44, -0.72), Vec3::new(-0.2, -0.33, -0.62));
    tf.translation = low.lerp(high, u) + Vec3::new(0.0, -0.02, 0.13) * jolt;
    tf.rotation =
        Quat::from_euler(EulerRot::YXZ, 0.85 - 0.75 * u, -0.25 + 0.2 * u + 0.25 * jolt, 0.25 * (1.0 - u));
    // Not in step with the other hand.
    let (place, shiver) = crate::hand::tremble(clock.seconds + 5.3, condition.needs.tremor());
    tf.translation += place;
    tf.rotation *= shiver;
}
