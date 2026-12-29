//! Material of ground and water: Bevy's standard lighting plus the patterns in `surface.wesl`.

use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use crate::gfx::Graphics;

pub type SurfaceMaterial = ExtendedMaterial<StandardMaterial, Surface>;

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct Surface {
    #[uniform(100)]
    values: Values,
}

#[derive(ShaderType, Clone, Default)]
struct Values {
    detail: f32,
    unused: Vec3,
}

impl MaterialExtension for Surface {
    fn fragment_shader() -> ShaderRef {
        "embedded://bricks_game/surface.wesl".into()
    }
}

pub struct SurfacePlugin;

impl Plugin for SurfacePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "surface.wesl");
        app.add_plugins(MaterialPlugin::<SurfaceMaterial>::default()).add_systems(Update, detail);
    }
}

/// Only touched after a change of the options: every change of a material makes the engine prepare all chunks
/// again. The time for waves and embers comes from the engine's `globals`.
fn detail(gfx: Res<Graphics>, mut done: Local<Option<bool>>, mut materials: ResMut<Assets<SurfaceMaterial>>) {
    let now = gfx.textures();
    if *done != Some(now) && !materials.is_empty() {
        *done = Some(now);
        for (_, material) in materials.iter_mut() {
            material.extension.values.detail = now as u8 as f32;
        }
    }
}
