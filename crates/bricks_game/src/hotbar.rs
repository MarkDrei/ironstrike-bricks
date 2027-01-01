//! Bar at the bottom: the first row of the bag. Choose what to hold with 1-9, mouse wheel, or tap.

use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bricks_world::Item;
use bricks_world::items::{BAR, Slot as Stack};

use crate::building::{Building, spawn_palette};
use crate::config::Settings;
use crate::icons::Icons;
use crate::inventory::{Bag, fill_slot};
use crate::needs::{spawn_effects, spawn_gauges};
use crate::style::{self, ACCENT, FIELD, Style, TEXT, halo, panel};
use crate::ui::{Clickable, UiClick};
use crate::world::Blocks;

#[derive(Resource, Default)]
pub struct Hotbar {
    pub selected: usize,
}

impl Hotbar {
    pub fn held(&self, bag: &Bag) -> Option<Item> {
        bag.items.slots[self.selected].map(|(item, _)| item)
    }
}

#[derive(Component)]
struct Slot(usize);
#[derive(Component)]
struct SelectedName;

pub struct HotbarPlugin;

impl Plugin for HotbarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hotbar>().add_systems(Startup, spawn).add_systems(Update, select);
    }
}

fn spawn(mut commands: Commands, settings: Res<Settings>, style: Res<Style>, icons: Res<Icons>) {
    // Camera flights show the world only.
    if settings.orbit_view || settings.cam.is_some() {
        return;
    }
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(6.0),
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|root| {
            root.spawn((
                style::text("", 14.0, TEXT),
                halo(),
                TextLayout::justify(Justify::Center),
                SelectedName,
            ));
            spawn_palette(root, &icons);
            spawn_effects(root, &style);
            spawn_gauges(root, &style);
            root.spawn(panel(Node {
                padding: UiRect::all(Val::Px(4.0)),
                column_gap: Val::Px(3.0),
                ..default()
            }))
            .with_children(|bar| {
                for i in 0..BAR {
                    bar.spawn((
                        Node {
                            // Leaves the corners to the touch stick and buttons.
                            width: Val::Vw(4.7),
                            max_width: Val::Px(50.0),
                            aspect_ratio: Some(1.0),
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(11.0)),
                            ..default()
                        },
                        BackgroundColor(FIELD),
                        BorderColor::default(),
                        Clickable,
                        Name::new(format!("bar{i}")),
                        Slot(i),
                    ));
                }
            });
        });
}

fn select(
    keys: Res<ButtonInput<KeyCode>>,
    scroll: Res<AccumulatedMouseScroll>,
    click: Res<UiClick>,
    bag: Res<Bag>,
    icons: Res<Icons>,
    blocks: Res<Blocks>,
    mut building: ResMut<Building>,
    mut commands: Commands,
    mut shown: Local<Option<[Stack; BAR]>>,
    mut bar: ResMut<Hotbar>,
    mut slots: Query<(Entity, &Slot, &mut BorderColor, &mut BackgroundColor)>,
    mut name: Query<&mut Text, With<SelectedName>>,
) {
    const DIGITS: [KeyCode; BAR] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    if let Some(i) = DIGITS.iter().position(|&k| keys.just_pressed(k)) {
        bar.selected = i;
    }
    // One slot per wheel notch, whatever unit the browser reports; wheel down moves right.
    if scroll.delta.y != 0.0 {
        // With the hammer it chooses the part to build.
        let hammer = bar.held(&bag) == Some(Item::Hammer);
        let entries = building.entries();
        let (at, n) = if hammer { (&mut building.chosen, entries) } else { (&mut bar.selected, BAR) };
        *at = (*at + if scroll.delta.y < 0.0 { 1 } else { n - 1 }) % n;
    }
    let now: [Stack; BAR] = std::array::from_fn(|i| bag.items.slots[i]);
    for (e, slot, mut border, mut back) in &mut slots {
        if shown.is_none_or(|old| old[slot.0] != now[slot.0]) {
            commands.entity(e).despawn_children().with_children(|c| fill_slot(c, now[slot.0], &icons));
        }
        if click.0 == Some(e) {
            bar.selected = slot.0;
        }
        let chosen = slot.0 == bar.selected;
        border.set_if_neq(BorderColor::all(if chosen { ACCENT } else { Color::NONE }));
        back.set_if_neq(BackgroundColor(if chosen { ACCENT.with_alpha(0.16) } else { FIELD }));
    }
    *shown = Some(now);
    let held = match bar.held(&bag) {
        Some(Item::Hammer) => building.label(blocks.0.parts(), &bag),
        item => item.map_or("", |i| i.name()).into(),
    };
    for mut text in &mut name {
        text.set_if_neq(Text::new(held.clone()));
    }
}
