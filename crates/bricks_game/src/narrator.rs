//! The narrator: now and then a few words about what the player has just lived through. What he says when is in
//! `bricks_world::story`; here he only waits until nobody else is speaking.

use bevy::prelude::*;
use bricks_world::needs::HUNGRY;
use bricks_world::story::{NARRATIONS, text};

use crate::config::Settings;
use crate::console::Console;
use crate::needs::Condition;
use crate::quests::Tale;
use crate::residents::Chat;
use crate::style::{TEXT, panel, text as label};
use crate::testhook::SimClock;
use crate::voice::Voice;
use crate::world::Blocks;

/// The player looks around for so long before the first words, and between two others.
const FIRST: f32 = 30.0;
const PAUSE: f32 = 12.0;

#[derive(Component)]
struct Words;

pub struct NarratorPlugin;

impl Plugin for NarratorPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn).add_systems(Update, narrate.after(crate::quests::tell));
    }
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            // Below the compass, where the ferryman's words are too.
            top: Val::Px(62.0),
            width: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            ..default()
        },
        Visibility::Hidden,
        Words,
    ));
}

fn narrate(
    mut commands: Commands,
    clock: Res<SimClock>,
    settings: Res<Settings>,
    blocks: Res<Blocks>,
    chat: Res<Chat>,
    condition: Res<Condition>,
    console: Res<Console>,
    mut tale: ResMut<Tale>,
    mut voice: ResMut<Voice>,
    root: Single<(Entity, &mut Visibility), With<Words>>,
    // Which one, and until when.
    mut now: Local<Option<(usize, f32)>>,
    mut quiet: Local<f32>,
) {
    if clock.dt <= 0.0 || settings.orbit_view {
        return;
    }
    let (root, mut visible) = root.into_inner();
    let hungry = condition.needs.food < HUNGRY;
    if tale.story.hungry != hungry {
        tale.story.hungry = hungry;
    }
    let others = tale.speaking || tale.open() || chat.with.is_some() || console.open;
    if let Some((n, until)) = *now {
        // The ferryman does not wait.
        if clock.seconds > until || tale.speaking {
            tale.story.told |= 1 << n;
            *now = None;
        }
        visible.set_if_neq(if others || now.is_none() { Visibility::Hidden } else { Visibility::Inherited });
        *quiet = 0.0;
        return;
    }
    // Others may only have said a few words.
    *quiet = if others || voice.is_changed() { 0.0 } else { *quiet + clock.dt };
    let Some(n) = tale.story.narration(blocks.0.generator.world) else { return };
    if *quiet < if n == 0 { FIRST } else { PAUSE } {
        return;
    }
    let words = text(NARRATIONS[n].id);
    voice.say(NARRATIONS[n].id);
    *now = Some((n, clock.seconds + 3.0 + words.chars().count() as f32 / 15.0));
    let sheet = Node {
        max_width: Val::Px(480.0),
        width: Val::Vw(56.0),
        padding: UiRect::axes(Val::Px(18.0), Val::Px(11.0)),
        ..default()
    };
    commands.entity(root).despawn_children().with_children(|root| {
        root.spawn(panel(sheet)).with_children(|p| {
            p.spawn(label(words, 16.0, TEXT));
        });
    });
    visible.set_if_neq(Visibility::Inherited);
}
