//! Fiete's camp in another world, see `bricks_world::camp`.

use bevy::prelude::*;
use bricks_world::camp::{CAMP_WORLD, camp_place};

use crate::fire::FireParts;
use crate::shapes::{self, Wood};
use crate::world::Blocks;

#[derive(Component)]
struct Camp;

pub struct CampPlugin;

impl Plugin for CampPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, pitch);
    }
}

/// Puts it up on the first visit, as looking for its place takes a moment, and shows it only there.
fn pitch(
    mut commands: Commands,
    blocks: Res<Blocks>,
    fire: Res<FireParts>,
    wood: Res<Wood>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut camp: Option<Single<&mut Visibility, With<Camp>>>,
) {
    let g = &blocks.0.generator;
    let here = g.world == CAMP_WORLD;
    if let Some(visible) = &mut camp {
        visible.set_if_neq(if here { Visibility::Inherited } else { Visibility::Hidden });
    } else if here {
        let [x, y, z] = camp_place(g.seed).map(|v| v as f32);
        let at = Vec3::new(x + 0.5, y, z + 0.5);
        fire.spawn(&mut commands, &wood, at, CAMP_WORLD);
        commands.spawn((
            Mesh3d(meshes.add(shapes::camp())),
            MeshMaterial3d(wood.0.clone()),
            Transform::from_translation(at),
            Camp,
        ));
    }
}
