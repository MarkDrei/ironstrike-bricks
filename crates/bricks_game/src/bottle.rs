//! Message in a bottle: it floats at the bank; fished out it comes before the eyes, the cork pops, the letter slides out.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bricks_world::sound::{Sound, Stuff};
use bricks_world::story::bottle_place;

use crate::player::MainCamera;
use crate::quests::Tale;
use crate::shapes::{self, Wood};
use crate::sound::Sounds;
use crate::testhook::SimClock;
use crate::world::Blocks;

/// Seconds until the letter is opened.
pub const SECONDS: f32 = 3.6;
/// The bottle is before the eyes, the cork pops, the letter is out of the neck.
const HERE: f32 = 0.8;
const POP: f32 = 1.5;
const OUT: f32 = 2.6;

#[derive(Component, Clone, Copy, PartialEq)]
pub enum Part {
    Glass,
    Cork,
    Letter,
}

pub fn spawn(
    mut commands: Commands,
    wood: Res<Wood>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // A little light of their own: seen at night and against the sun.
    let glass = materials.add(StandardMaterial {
        base_color: Color::srgba(0.04, 0.42, 0.18, 0.42),
        alpha_mode: AlphaMode::Blend,
        emissive: LinearRgba::rgb(0.0, 0.14, 0.05),
        perceptual_roughness: 0.08,
        reflectance: 0.5,
        cull_mode: None,
        ..default()
    });
    let paper = materials.add(StandardMaterial {
        emissive: LinearRgba::rgb(0.3, 0.25, 0.16),
        perceptual_roughness: 0.9,
        cull_mode: None,
        ..default()
    });
    for (part, mesh, material) in [
        (Part::Glass, shapes::bottle(), glass),
        (Part::Cork, shapes::cork(), wood.0.clone()),
        (Part::Letter, shapes::scroll(), paper),
    ] {
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
            part,
        ));
    }
}

/// 0..1 between two moments, slow at both ends.
fn ease(t: f32, from: f32, to: f32) -> f32 {
    let u = ((t - from) / (to - from)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

pub fn float(
    clock: Res<SimClock>,
    blocks: Res<Blocks>,
    mut tale: ResMut<Tale>,
    mut sounds: ResMut<Sounds>,
    camera: Single<&Transform, (With<MainCamera>, Without<Part>)>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility)>,
    mut place: Local<Option<(usize, [f32; 2])>>,
) {
    let Some(n) = tale.story.bottle().filter(|_| blocks.0.generator.world == 0) else {
        parts.iter_mut().for_each(|(_, _, mut v)| _ = v.set_if_neq(Visibility::Hidden));
        tale.fished = None;
        return;
    };
    if place.is_none_or(|(i, _)| i != n) {
        *place = Some((n, bottle_place(&blocks.0.generator, n)));
    }
    let Some((_, [x, z])) = *place else { return };
    let mut t = 0.0;
    if let Some(since) = &mut tale.fished {
        let before = *since;
        *since += clock.dt;
        t = *since;
        let mut at = |moment: f32, sound, volume, speed| {
            if before <= moment && t > moment {
                sounds.play_as(sound, volume, speed);
            }
        };
        at(0.0, Sound::Splash, 0.7, 1.3);
        at(POP, Sound::Pluck, 1.0, 1.9);
        at(POP + 0.25, Sound::Step(Stuff::Grass), 0.9, 1.5);
        at(OUT, Sound::Step(Stuff::Grass), 1.0, 1.2);
    }
    // Leans and slowly turns on the water.
    let s = clock.seconds;
    let lean = Quat::from_rotation_y(s * 0.25) * Quat::from_rotation_z(0.9 + 0.15 * (s * 1.4).sin());
    let water = Transform::from_xyz(x, 0.02 + 0.03 * (s * 1.9).sin(), z).with_rotation(lean);
    // Everything else is seen from the camera; it shakes a little before the cork gives way.
    let shake = ease(t, HERE, POP) * (1.0 - ease(t, POP, POP + 0.1)) * (t * 55.0).sin() * 0.05;
    let eyes = Transform::from_xyz(0.0, -0.1 - 0.9 * ease(t, OUT - 0.1, OUT + 0.5), -0.78)
        .with_rotation(Quat::from_rotation_z(0.14 + shake) * Quat::from_rotation_x(0.12));
    let near = ease(t, 0.0, HERE);
    let hand = camera.mul_transform(eyes);
    let bottle = Transform {
        translation: water.translation.lerp(hand.translation, near) + Vec3::Y * 0.25 * (near * (1.0 - near)),
        rotation: water.rotation.slerp(hand.rotation, near),
        scale: Vec3::ONE,
    };
    for (part, mut tf, mut visible) in &mut parts {
        visible.set_if_neq(Visibility::Inherited);
        *tf = match part {
            Part::Glass => bottle,
            Part::Cork => {
                let s = (t - POP).max(0.0);
                let fly = Vec3::new(0.55 * s, 1.5 * s - 2.6 * s * s, 0.1 * s);
                bottle.mul_transform(
                    Transform::from_translation(fly)
                        .with_rotation(Quat::from_rotation_z(-7.0 * s))
                        .with_scale(Vec3::splat(1.0 - ease(s, 0.5, 0.8))),
                )
            }
            Part::Letter => {
                let up = Vec3::Y * (-0.08 + 0.5 * ease(t, POP + 0.2, OUT));
                let inside = bottle.mul_transform(Transform::from_translation(up));
                if t <= OUT {
                    inside
                } else {
                    // On its own now: turns level and comes close, where the page unrolls.
                    let u = ease(t, OUT, SECONDS - 0.1);
                    let from = Transform::from_xyz(0.0, -0.1, -0.78)
                        .with_rotation(Quat::from_rotation_z(0.14) * Quat::from_rotation_x(0.12))
                        .mul_transform(Transform::from_xyz(0.0, 0.42, 0.0));
                    camera.mul_transform(Transform {
                        translation: from.translation.lerp(Vec3::new(0.0, 0.0, -0.42), u),
                        rotation: from.rotation.slerp(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2), u),
                        scale: Vec3::new(1.0, 1.0 + 0.9 * u, 1.0),
                    })
                }
            }
        };
    }
}
