//! Shadows that are not drawn again in every frame. Sun and fires hardly move, so a shadow map stays valid
//! for a few frames: maps of the sun surround the camera instead of following its view, and are renewed
//! in turns, near ones more often. The ground casts its shadow with a simpler mesh on a layer of its own.

use std::collections::HashMap;

use bevy::camera::visibility::RenderLayers;
use bevy::light::cascade::Cascade;
use bevy::light::{CascadeShadowConfig, Cascades, DirectionalLightShadowMap, SimulationLightSystems};
use bevy::pbr::{ExtractedPointLight, LightEntity, ShadowView};
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::sync_world::MainEntity;
use bevy::render::{Render, RenderApp, RenderSystems};
use bricks_world::CHUNK_SIZE;

use crate::gfx::Graphics;

pub const CASCADES: usize = 4;
/// Seen by lights, but not by the camera.
pub const ONLY_SHADOW: RenderLayers = RenderLayers::layer(1);
/// For lights: everything casts shadows, also what only lights see.
pub fn casts_all() -> RenderLayers {
    RenderLayers::from_layers(&[0, 1])
}
/// The camera may move this far (metres) before a map of the sun must be renewed.
const MARGIN: [f32; CASCADES] = [0.5, 1.5, 5.0, 12.0];
/// Fires and torches are renewed every this many frames.
const FIRE_TURNS: u64 = 3;

/// Which shadow maps are drawn in this frame.
#[derive(Resource, ExtractResource, Clone, Default)]
#[extract_app(RenderApp)]
pub struct Turns {
    frame: u64,
    sun: [bool; CASCADES],
}

impl Turns {
    /// Lights may only move when it is their turn, or their shadows would not fit.
    pub fn is_due(&self, light: Entity) -> bool {
        (self.frame + light.index_u32() as u64).is_multiple_of(FIRE_TURNS)
    }

    fn next(&mut self) {
        self.frame += 1;
        let f = self.frame;
        self.sun = [true, f.is_multiple_of(2), f % 8 == 1, f % 8 == 5];
    }
}

pub struct ShadowsPlugin;

impl Plugin for ShadowsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Turns>()
            .add_plugins(ExtractResourcePlugin::<Turns>::default())
            .add_systems(First, |mut turns: ResMut<Turns>| turns.next())
            .add_systems(
                PostUpdate,
                keep_cascades
                    .after(SimulationLightSystems::UpdateDirectionalLightCascades)
                    .before(SimulationLightSystems::UpdateLightFrusta),
            );
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, skip_maps.in_set(RenderSystems::PrepareViews));
        }
    }
}

/// A shadow map of the sun as it was last drawn.
struct Kept {
    cascade: Cascade,
    centre: Vec3,
    sun: Vec3,
    diameter: f32,
}

/// Replaces the cascades of the engine, which follow every turn of the head, by ones around the camera.
fn keep_cascades(
    mut turns: ResMut<Turns>,
    gfx: Res<Graphics>,
    map: Res<DirectionalLightShadowMap>,
    cameras: Query<(&GlobalTransform, &Projection)>,
    mut lights: Query<(&GlobalTransform, &DirectionalLight, &CascadeShadowConfig, &mut Cascades)>,
    mut kept: Local<HashMap<Entity, Vec<Kept>>>,
) {
    for (light, sun, config, mut cascades) in &mut lights {
        if !sun.shadow_maps_enabled {
            kept.clear();
            continue;
        }
        kept.retain(|view, _| cascades.cascades.contains_key(view));
        for (view, cascades) in &mut cascades.cascades {
            let Ok((camera, projection)) = cameras.get(*view) else { continue };
            let kept = kept.entry(*view).or_default();
            // Nothing is built further away.
            let edge = ((gfx.view_chunks() + 1) as f32 + 0.5) * CHUNK_SIZE as f32;
            for (i, (cascade, bound)) in cascades.iter_mut().zip(&config.bounds).enumerate() {
                let corner = projection.get_frustum_corners(-bound, -bound)[0].length();
                let radius = corner.min(edge) + MARGIN[i];
                let now = Kept {
                    cascade: around(camera.translation(), radius, light.rotation(), map.size as f32),
                    centre: camera.translation(),
                    sun: *light.back(),
                    diameter: radius * 2.0,
                };
                match kept.get_mut(i) {
                    None => {
                        turns.sun[i] = true;
                        kept.push(now);
                    }
                    Some(old) => {
                        turns.sun[i] |= old.centre.distance(now.centre) > MARGIN[i]
                            || old.sun.dot(now.sun) < 0.99996 // half a degree
                            || old.diameter != now.diameter;
                        if turns.sun[i] {
                            *old = now;
                        }
                    }
                }
                *cascade = kept[i].cascade.clone();
            }
        }
    }
}

/// Shadow map of everything within `radius` metres; looks along -z of `light`.
fn around(centre: Vec3, radius: f32, light: Quat, texels: f32) -> Cascade {
    let diameter = (radius * 2.0).ceil();
    let texel = diameter / texels;
    let from_light = Mat4::from_quat(light);
    let mut c = light.inverse() * centre;
    // Whole texels, so edges of shadows do not crawl while walking.
    c.x = (c.x / texel).floor() * texel;
    c.y = (c.y / texel).floor() * texel;
    c.z += radius;
    let mut to_cascade = from_light.transpose();
    to_cascade.w_axis = (-c).extend(1.0);
    let s = 2.0 / diameter;
    let clip = Mat4::from_cols(
        Vec4::new(s, 0.0, 0.0, 0.0),
        Vec4::new(0.0, s, 0.0, 0.0),
        Vec4::new(0.0, 0.0, 0.5 / radius, 0.0),
        Vec4::new(0.0, 0.0, 1.0, 1.0),
    );
    Cascade {
        world_from_cascade: from_light * Mat4::from_translation(c),
        clip_from_cascade: clip,
        clip_from_world: clip * to_cascade,
        texel_size: texel,
    }
}

/// Render world: a light view without `ShadowView` is not drawn and its map keeps the old content.
/// The engine adds the component again in every frame.
fn skip_maps(
    mut commands: Commands,
    turns: Res<Turns>,
    views: Query<(Entity, &LightEntity), With<ShadowView>>,
    lights: Query<(Entity, &MainEntity, &ExtractedPointLight)>,
    mut layers: Local<Vec<Entity>>,
) {
    // The maps of the fires lie in one texture, sorted by light: another set of lights moves them all.
    let mut now: Vec<_> = lights.iter().filter(|(.., l)| l.shadow_maps_enabled).map(|(e, ..)| e).collect();
    now.sort_unstable();
    let moved = now != *layers;
    *layers = now;
    for (view, light) in &views {
        let due = match *light {
            LightEntity::Directional { cascade_index, .. } => turns.sun[cascade_index],
            LightEntity::Point { light_entity, .. } => {
                moved || lights.get(light_entity).is_ok_and(|(_, main, _)| turns.is_due(main.id()))
            }
            LightEntity::Spot { .. } => true,
        };
        if !due {
            commands.entity(view).remove::<ShadowView>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever direction the player looks in, everything in reach lies on the map.
    #[test]
    fn maps_cover_all_directions() {
        let light = Transform::default().looking_to(Vec3::new(-0.4, -0.8, 0.3), Vec3::Y).rotation;
        let centre = Vec3::new(130.0, 12.0, -77.0);
        let map = around(centre, 20.0, light, 2048.0);
        for i in 0..200 {
            let dir = Quat::from_euler(EulerRot::YXZ, i as f32 * 0.7, i as f32 * 0.31, 0.0) * Vec3::Z;
            let p = map.clip_from_world * (centre + dir * 19.9).extend(1.0);
            assert!(p.x.abs() <= 1.0 && p.y.abs() <= 1.0 && (0.0..=1.0).contains(&p.z), "{dir} {p}");
        }
        // Closer to the light means a larger depth.
        let depth = |p: Vec3| (map.clip_from_world * p.extend(1.0)).z;
        assert!(depth(centre - light * Vec3::NEG_Z * 3.0) > depth(centre));
        let back = map.clip_from_world * map.world_from_cascade * map.clip_from_cascade.inverse();
        assert!(back.abs_diff_eq(Mat4::IDENTITY, 1e-3), "{back}");
    }

    #[test]
    fn at_most_two_maps_of_the_sun_in_one_frame() {
        let mut turns = Turns::default();
        let mut drawn = [0; CASCADES];
        for _ in 0..8 {
            turns.next();
            assert!(turns.sun.iter().filter(|&&due| due).count() <= 2);
            turns.sun.iter().zip(&mut drawn).for_each(|(&due, n)| *n += due as usize);
        }
        assert_eq!(drawn, [8, 4, 1, 1]);
    }
}
