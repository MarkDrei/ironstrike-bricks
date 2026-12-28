//! Bar at the bottom to choose the block type for building (1-9, mouse wheel, or tap).

use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bricks_world::Block;

use crate::config::Settings;
use crate::ui::{Clickable, UiClick};

/// Block types for building. The supply is unlimited until there is an inventory.
pub const BLOCKS: [Block; 9] = [
    Block::Grass,
    Block::Dirt,
    Block::Stone,
    Block::Sand,
    Block::Snow,
    Block::Gravel,
    Block::Granite,
    Block::Slate,
    Block::Wood,
];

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
                for (i, block) in BLOCKS.into_iter().enumerate() {
                    let [r, g, b] = block.srgb();
                    bar.spawn((
                        Node {
                            // Leaves the corners to the touch stick and buttons.
                            width: Val::Vw(5.0),
                            max_width: Val::Px(52.0),
                            aspect_ratio: Some(1.0),
                            border: UiRect::all(Val::Px(3.0)),
                            margin: UiRect::horizontal(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb_u8(r, g, b)),
                        BorderColor::default(),
                        Clickable,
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
    mut bar: ResMut<Hotbar>,
    mut slots: Query<(Entity, &Slot, &mut BorderColor)>,
    mut name: Query<&mut Text, With<SelectedName>>,
) {
    const DIGITS: [KeyCode; 9] = [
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
        let step = if scroll.delta.y < 0.0 { 1 } else { BLOCKS.len() - 1 };
        bar.selected = (bar.selected + step) % BLOCKS.len();
    }
    for (e, slot, mut border) in &mut slots {
        if click.0 == Some(e) {
            bar.selected = slot.0;
        }
        let color = if slot.0 == bar.selected { Color::WHITE } else { Color::srgba(0.0, 0.0, 0.0, 0.5) };
        border.set_if_neq(BorderColor::all(color));
    }
    for mut text in &mut name {
        text.set_if_neq(Text::new(BLOCKS[bar.selected].name()));
    }
}
