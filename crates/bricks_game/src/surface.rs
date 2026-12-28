//! Material of ground and water: Bevy's standard lighting plus the patterns in `surface.wesl`.

use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use crate::gfx::Graphics;
use crate::testhook::SimClock;

pub type SurfaceMaterial = ExtendedMaterial<StandardMaterial, Surface>;

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct Surface {
    #[uniform(100)]
    values: Values,
}

#[derive(ShaderType, Clone, Default)]
struct Values {
    time: f32,
    detail: f32,
    unused: Vec2,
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
        app.add_plugins(MaterialPlugin::<SurfaceMaterial>::default()).add_systems(Update, animate);
    }
}

fn animate(clock: Res<SimClock>, gfx: Res<Graphics>, mut materials: ResMut<Assets<SurfaceMaterial>>) {
    for (_, material) in materials.iter_mut() {
        material.extension.values =
            Values { time: clock.seconds, detail: gfx.textures() as u8 as f32, unused: Vec2::ZERO };
    }
}
