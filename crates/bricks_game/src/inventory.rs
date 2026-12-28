//! What the player carries and can do, and the player menu: skills, bag and crafting side by side.
//! Opened with I or Tab, its button, or by using a workbench.

use bevy::prelude::*;
use bevy::window::{CursorOptions, PrimaryWindow};
use bricks_world::items::{BAR, RECIPES, Recipe, SLOTS, Slot};
use bricks_world::skills::SKILLS;
use bricks_world::{Block, Inventory, Skill, Skills};

use crate::config::Settings;
use crate::console::Console;
use crate::icons::Icons;
use crate::needs::{Condition, Gauge};
use crate::player::Player;
use crate::save::Loaded;
use crate::ui::{Clickable, UiClick, capture, release};
use crate::world::Blocks;

/// A workbench within this many blocks can be used.
const BENCH_REACH: i32 = 4;

#[derive(Resource, Default)]
pub struct Bag {
    pub items: Inventory,
    pub skills: Skills,
    pub open: bool,
    /// The mouse was captured before the menu opened.
    recapture: bool,
}

impl Bag {
    /// Practise a skill and tell the player about a new level.
    pub fn practise(&mut self, skill: Skill, amount: f32, console: &mut Console) {
        if let Some(level) = self.skills.practise(skill, amount) {
            console.say(format!("{} ist jetzt Stufe {level}", SKILLS[skill as usize].2));
        }
    }

    pub fn set_open(&mut self, open: bool, cursor: &mut CursorOptions) {
        if open && !self.open {
            self.recapture = release(cursor);
        } else if !open && self.recapture {
            capture(cursor);
        }
        self.open = open;
    }
}

/// Everything the menu shows; it is rebuilt when this changes.
#[derive(Default, PartialEq, Clone)]
struct View {
    items: Inventory,
    /// Level and progress in percent.
    skills: Vec<(u32, u32)>,
    /// In percent, in the order of `Gauge::ALL`.
    gauges: Vec<u32>,
    bench: bool,
    /// Slot that the next tap moves.
    picked: Option<usize>,
    recipe: usize,
}

#[derive(Component)]
struct Menu;
#[derive(Component, Clone, Copy)]
enum Button {
    Toggle,
    Slot(usize),
    Recipe(usize),
    Craft,
}

pub struct InventoryPlugin;

impl Plugin for InventoryPlugin {
    fn build(&self, app: &mut App) {
        let save = &app.world().resource::<Loaded>().0;
        let bag = Bag { items: save.inventory.clone(), skills: save.skills, ..default() };
        app.insert_resource(bag).add_systems(Startup, spawn).add_systems(Update, menu);
    }
}

fn label(text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(text), TextFont::from_font_size(size), TextColor(color))
}

const DARK: Color = Color::srgba(0.0, 0.0, 0.0, 0.45);
const SOFT: Color = Color::srgba(1.0, 1.0, 1.0, 0.1);
const GOLD: Color = Color::srgb(1.0, 0.85, 0.5);

fn spawn(mut commands: Commands, settings: Res<Settings>) {
    if !settings.test || settings.menu {
        commands.spawn((
            label("Tasche", 16.0, Color::WHITE),
            BackgroundColor(DARK),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(6.0),
                // Left of the console button.
                right: Val::Px(322.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(9.0)),
                ..default()
            },
            Clickable,
            Name::new("bag"),
            Button::Toggle,
        ));
    }
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.4)),
        GlobalZIndex(6),
        Visibility::Hidden,
        Clickable,
        Menu,
    ));
}

/// Picture and number of a stack.
pub fn fill_slot(slot: &mut ChildSpawnerCommands, content: Slot, icons: &Icons) {
    let Some((item, n)) = content else { return };
    let size = Val::Percent(100.0);
    slot.spawn((ImageNode::new(icons.get(item)), Node { width: size, height: size, ..default() }));
    if n > 1 {
        slot.spawn((
            label(n.to_string(), 13.0, Color::WHITE),
            TextShadow { offset: Vec2::splat(1.0), ..default() },
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(1.0),
                bottom: Val::Px(-2.0),
                ..default()
            },
        ));
    }
}

fn menu(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    click: Res<UiClick>,
    buttons: Query<&Button>,
    icons: Res<Icons>,
    player: Res<Player>,
    blocks: Res<Blocks>,
    condition: Res<Condition>,
    root: Single<(Entity, &mut Visibility), With<Menu>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut bag: ResMut<Bag>,
    mut console: ResMut<Console>,
    mut view: Local<View>,
    mut shown: Local<Option<View>>,
) {
    let pressed = click.0.and_then(|e| buttons.get(e).ok().copied());
    let toggle =
        keys.any_just_pressed([KeyCode::KeyI, KeyCode::Tab]) || matches!(pressed, Some(Button::Toggle));
    if toggle || bag.open && keys.just_pressed(KeyCode::Escape) {
        let open = !bag.open;
        bag.set_open(open, &mut cursor);
        view.picked = None;
    }
    let (root, mut visible) = root.into_inner();
    visible.set_if_neq(if bag.open { Visibility::Inherited } else { Visibility::Hidden });
    if !bag.open {
        if shown.take().is_some() {
            commands.entity(root).despawn_children();
        }
        return;
    }

    view.bench = blocks.0.is_near(player.body.pos, Block::Workbench, BENCH_REACH);
    match pressed {
        Some(Button::Slot(i)) => match view.picked.take() {
            Some(from) => bag.items.shift(from, i),
            None => view.picked = bag.items.slots[i].map(|_| i),
        },
        Some(Button::Recipe(i)) => view.recipe = i,
        Some(Button::Craft) => {
            let recipe = &RECIPES[view.recipe];
            // Without room for the result nothing is used up.
            if !bag.items.craft(recipe, view.bench) && bag.items.can_craft(recipe, view.bench) {
                console.say("Die Tasche ist voll".into());
            }
        }
        _ => {}
    }
    view.items = bag.items.clone();
    view.gauges = Gauge::ALL.iter().map(|(g, ..)| g.of(&condition.needs) as u32).collect();
    view.skills = SKILLS
        .iter()
        .map(|(s, ..)| bag.skills.level(*s))
        .map(|(level, progress)| (level, (progress * 100.0) as u32))
        .collect();
    if shown.as_ref() == Some(&*view) {
        return;
    }
    commands.entity(root).despawn_children().with_children(|r| draw(r, &view, &icons));
    *shown = Some(view.clone());
}

fn column(width: f32) -> Node {
    Node {
        width: Val::Vw(width),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(4.0),
        padding: UiRect::all(Val::Px(10.0)),
        ..default()
    }
}

fn draw(root: &mut ChildSpawnerCommands, view: &View, icons: &Icons) {
    let panel = Color::srgba(0.06, 0.07, 0.1, 0.9);
    root.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Stretch, ..default() })
        .with_children(|row| {
            row.spawn((column(21.0), BackgroundColor(panel))).with_children(|c| draw_skills(c, view));
            row.spawn((column(44.0), BackgroundColor(panel))).with_children(|c| draw_bag(c, view, icons));
            row.spawn((column(28.0), BackgroundColor(panel)))
                .with_children(|c| draw_crafting(c, view, icons));
        });
}

fn draw_skills(c: &mut ChildSpawnerCommands, view: &View) {
    c.spawn(label("Zustand", 18.0, Color::WHITE));
    for ((_, name, color), percent) in Gauge::ALL.into_iter().zip(&view.gauges) {
        draw_level(c, name, *percent, *percent, color);
    }
    c.spawn(label("Talente", 18.0, Color::WHITE));
    for ((_, _, name, _), (level, progress)) in SKILLS.iter().zip(&view.skills) {
        draw_level(c, name, *level, *progress, GOLD);
    }
}

/// Name and number above a bar.
fn draw_level(c: &mut ChildSpawnerCommands, name: &str, number: u32, percent: u32, color: Color) {
    c.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|line| {
        line.spawn(label(name, 13.0, Color::WHITE));
        line.spawn(label(number.to_string(), 13.0, color));
    });
    let bar =
        |width: Val| Node { width, height: Val::Px(4.0), border_radius: BorderRadius::MAX, ..default() };
    c.spawn((bar(Val::Percent(100.0)), BackgroundColor(SOFT))).with_children(|b| {
        b.spawn((bar(Val::Percent(percent as f32)), BackgroundColor(color)));
    });
}

fn draw_bag(c: &mut ChildSpawnerCommands, view: &View, icons: &Icons) {
    let title = match view.picked.and_then(|i| view.items.slots[i]) {
        Some((item, _)) => format!("{}: Ziel antippen", item.name()),
        None => "Tasche".into(),
    };
    c.spawn(label(title, 18.0, Color::WHITE));
    // The bar at the bottom of the screen is the last row.
    for row in [1, 2, 3, 0] {
        let gap = if row == 0 { 8.0 } else { 0.0 };
        c.spawn(Node { margin: UiRect::top(Val::Px(gap)), column_gap: Val::Px(3.0), ..default() })
            .with_children(|line| {
                for i in row * BAR..(row + 1) * BAR {
                    debug_assert!(i < SLOTS);
                    let edge = if view.picked == Some(i) { GOLD } else { Color::srgba(1.0, 1.0, 1.0, 0.18) };
                    line.spawn((
                        Node {
                            width: Val::Percent(10.6),
                            aspect_ratio: Some(1.0),
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(6.0)),
                            ..default()
                        },
                        BackgroundColor(DARK),
                        BorderColor::all(edge),
                        Clickable,
                        Name::new(format!("slot{i}")),
                        Button::Slot(i),
                    ))
                    .with_children(|s| fill_slot(s, view.items.slots[i], icons));
                }
            });
    }
}

fn draw_crafting(c: &mut ChildSpawnerCommands, view: &View, icons: &Icons) {
    c.spawn(label("Herstellen", 18.0, Color::WHITE));
    c.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(4.0), row_gap: Val::Px(4.0), ..default() })
        .with_children(|tiles| {
            for (i, recipe) in RECIPES.iter().enumerate() {
                let possible = view.items.can_craft(recipe, view.bench);
                let edge = if view.recipe == i { GOLD } else { Color::srgba(1.0, 1.0, 1.0, 0.18) };
                tiles
                    .spawn((
                        Node {
                            width: Val::Percent(17.5),
                            aspect_ratio: Some(1.0),
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(6.0)),
                            ..default()
                        },
                        BackgroundColor(if possible { Color::srgba(0.35, 0.6, 0.3, 0.45) } else { DARK }),
                        BorderColor::all(edge),
                        Clickable,
                        Name::new(format!("recipe:{}", recipe.result.id())),
                        Button::Recipe(i),
                    ))
                    .with_children(|t| {
                        let size = Val::Percent(100.0);
                        let faded = Color::srgba(1.0, 1.0, 1.0, if possible { 1.0 } else { 0.45 });
                        t.spawn((
                            ImageNode::new(icons.get(recipe.result)).with_color(faded),
                            Node { width: size, height: size, ..default() },
                        ));
                    });
            }
        });
    draw_recipe(c, view, &RECIPES[view.recipe], icons);
}

fn draw_recipe(c: &mut ChildSpawnerCommands, view: &View, recipe: &Recipe, icons: &Icons) {
    let red = Color::srgb(1.0, 0.55, 0.45);
    let count = if recipe.count > 1 { format!("{}x ", recipe.count) } else { String::new() };
    c.spawn(label(format!("{count}{}", recipe.result.name()), 16.0, Color::WHITE));
    for &(item, n) in recipe.needs {
        let have = view.items.count(item);
        c.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(6.0), ..default() })
            .with_children(|line| {
                let size = Val::Px(20.0);
                line.spawn((
                    ImageNode::new(icons.get(item)),
                    Node { width: size, height: size, ..default() },
                ));
                let color = if have >= n { Color::WHITE } else { red };
                line.spawn(label(format!("{} {have}/{n}", item.name()), 14.0, color));
            });
    }
    if recipe.workbench && !view.bench {
        c.spawn(label("Braucht eine Werkbank", 14.0, red));
    }
    let possible = view.items.can_craft(recipe, view.bench);
    c.spawn((
        label("Herstellen", 16.0, if possible { Color::WHITE } else { Color::srgb(0.5, 0.5, 0.55) }),
        BackgroundColor(if possible { Color::srgb(0.3, 0.52, 0.26) } else { SOFT }),
        Node {
            padding: UiRect::axes(Val::Px(14.0), Val::Px(9.0)),
            align_self: AlignSelf::FlexStart,
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        Clickable,
        Name::new("craft"),
        Button::Craft,
    ));
}
