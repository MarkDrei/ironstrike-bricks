//! Knut Ballast at his ship on the bank, and his mirror image on top of the loot below (`bricks_world::knut`). The ships
//! themselves are put up with the other large models (`korbin.rs`).

use bevy::prelude::*;
use bevy::window::{CursorOptions, PrimaryWindow};
use bricks_world::knut::stands;
use bricks_world::residents::Who;

use crate::player::{Mode, Player};
use crate::quests::Tale;
use crate::residents::{Bodies, Chat, Neighbour, stroll};
use crate::world::Blocks;

/// They are there when the player is this close, and speak first from here: below that is halfway up the plank.
const NEAR: f32 = 60.0;
const CALLS: f32 = 5.0;

pub struct KnutPlugin;

impl Plugin for KnutPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, live.after(stroll));
    }
}

fn live(
    mut commands: Commands,
    (blocks, bodies): (Res<Blocks>, Res<Bodies>),
    (tale, player): (Res<Tale>, Res<Player>),
    mut chat: ResMut<Chat>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    present: Query<(Entity, &Neighbour)>,
) {
    let g = &blocks.0.generator;
    for (who, world) in [(Who::Smuggler, 0), (Who::Pirate, -1)] {
        let he = present.iter().find(|(_, n)| n.who == who);
        let place = Vec3::from(stands(g.seed, who));
        let far = if g.world == world { place.distance(player.body.pos.into()) } else { f32::MAX };
        let here = far < NEAR && (who == Who::Pirate || tale.story.has_smuggler());
        match he {
            Some((e, _)) if !here => commands.entity(e).despawn(),
            None if here => {
                let mut body = Neighbour::new(who, [0; 3], None, None);
                body.post = Some(place);
                // Sits, looking at the plank.
                body.ride = (who == Who::Pirate).then(|| (place - Vec3::Y * bodies.hip(who), 0.0));
                bodies.spawn(&mut commands, body);
            }
            _ => {}
        }
        let new = tale.story.met & who.bit() == 0 && player.mode == Mode::Walk;
        if he.is_some() && here && new && far < CALLS && chat.with.is_none() {
            chat.greet(who, &mut cursor);
        }
    }
}
