//! Bar at the bottom: the first row of the bag. Choose what to hold with 1-9, mouse wheel, or tap.

use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bricks_world::items::{BAR, Slot as Stack};

use crate::config::Settings;
use crate::icons::Icons;
use crate::inventory::{Bag, fill_slot};
use crate::needs::spawn_gauges;
use crate::ui::{Clickable, UiClick};

#[derive(Resource, Default)]
pub struct Hotbar {
    pub selected: usize,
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

fn spawn(mut commands: Commands, settings: Res<Settings>) {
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
            spawn_gauges(root);
            root.spawn((
                Text::new(""),
                TextFont::from_font_size(15.0),
                TextColor(Color::WHITE),
                TextShadow { offset: Vec2::splat(1.0), ..default() },
                SelectedName,
            ));
            root.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|bar| {
                for i in 0..BAR {
                    bar.spawn((
                        Node {
                            // Leaves the corners to the touch stick and buttons.
                            width: Val::Vw(5.0),
                            max_width: Val::Px(52.0),
                            aspect_ratio: Some(1.0),
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(6.0)),
                            margin: UiRect::horizontal(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.5)),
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
    mut commands: Commands,
    mut shown: Local<Option<[Stack; BAR]>>,
    mut bar: ResMut<Hotbar>,
    mut slots: Query<(Entity, &Slot, &mut BorderColor)>,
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
        let step = if scroll.delta.y < 0.0 { 1 } else { BAR - 1 };
        bar.selected = (bar.selected + step) % BAR;
    }
    let now: [Stack; BAR] = std::array::from_fn(|i| bag.items.slots[i]);
    for (e, slot, mut border) in &mut slots {
        if shown.is_none_or(|old| old[slot.0] != now[slot.0]) {
            commands.entity(e).despawn_children().with_children(|c| fill_slot(c, now[slot.0], &icons));
        }
        if click.0 == Some(e) {
            bar.selected = slot.0;
        }
        let color = if slot.0 == bar.selected { Color::WHITE } else { Color::srgba(0.0, 0.0, 0.0, 0.5) };
        border.set_if_neq(BorderColor::all(color));
    }
    *shown = Some(now);
    let held = now[bar.selected].map_or("", |(item, _)| item.name());
    for mut text in &mut name {
        text.set_if_neq(Text::new(held));
    }
}
