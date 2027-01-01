//! What the player carries and can do, and the player menu: skills, bag and crafting side by side.
//! Opened with E, I or Tab, its button, or by using a workbench or oven. In the boat it shows the chest, too.
//! Things are moved by tapping both places or by pulling.

use std::collections::BTreeMap;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::{CursorOptions, PrimaryWindow};
use bricks_world::chest::{self, CHEST, Chest};
use bricks_world::items::{BAR, RECIPES, Recipe, SLOTS, Slot};
use bricks_world::skills::SKILLS;
use bricks_world::sound::Sound;
use bricks_world::story::Deed;
use bricks_world::{Block, Inventory, Item, Skill, Skills, Story};

use crate::config::Settings;
use crate::console::Console;
use crate::icons::Icons;
use crate::needs::{Condition, Gauge};
use crate::player::{Mode, Player};
use crate::quests::Tale;
use crate::save::Loaded;
use crate::sound::Sounds;
use crate::style::{ACCENT, DIM, FIELD, GOLD, INK, Icon, RED, Style, TEXT, panel, pill, text as label};
use crate::ui::{Clickable, UiClick, UiHits, capture, release};
use crate::world::Blocks;

/// A workbench or oven within this many blocks can be used.
const BENCH_REACH: i32 = 4;
/// A finger that moves less only taps.
const PULL: f32 = 8.0;
const PULLED_SIZE: f32 = 44.0;

#[derive(Resource, Default)]
pub struct Bag {
    pub items: Inventory,
    /// The world where `items` are carried, and what waits in the others.
    world: i32,
    pub away: BTreeMap<i32, Inventory>,
    /// In the boat.
    pub chest: Chest,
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
    at: Vec<Block>,
    story: Story,
    /// Only in the boat, and why it did not take the last thing.
    chest: Option<Chest>,
    refused: Option<&'static str>,
    /// Slot that the next tap moves; those from `SLOTS` on are in the chest.
    picked: Option<usize>,
    recipe: usize,
}

/// The pointer pulls what it pressed.
#[derive(Resource, Default)]
struct Pull(Option<Pulled>);

#[derive(Clone, Copy)]
struct Pulled {
    item: Item,
    /// `None` is the mouse.
    finger: Option<u64>,
    start: Vec2,
    at: Vec2,
    moved: bool,
}

#[derive(SystemParam)]
struct Pointer<'w, 's> {
    hits: UiHits<'w, 's>,
    touches: Res<'w, Touches>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
}

impl Pointer<'_, '_> {
    /// What was just pressed, and where. Gamepads only tap.
    fn press(&self, item: Item) -> Option<Pulled> {
        let touch = self.touches.iter_just_pressed().next().map(|t| (Some(t.id()), t.start_position()));
        let mouse = || self.window.cursor_position().filter(|_| self.mouse.just_pressed(MouseButton::Left));
        let (finger, at) = touch.or_else(|| Some((None, mouse()?)))?;
        Some(Pulled { item, finger, start: at, at, moved: false })
    }

    /// Follows it; false once it was let go.
    fn follow(&self, pulled: &mut Pulled) -> bool {
        let (at, held) = match pulled.finger {
            Some(id) => {
                let held = self.touches.get_pressed(id);
                (held.or(self.touches.get_released(id)).map(|t| t.position()), held.is_some())
            }
            None => (self.window.cursor_position(), self.mouse.pressed(MouseButton::Left)),
        };
        pulled.at = at.unwrap_or(pulled.at);
        pulled.moved |= pulled.at.distance(pulled.start) > PULL;
        held
    }
}

#[derive(Component)]
struct Menu;
/// The picture under the pointer.
#[derive(Component)]
struct Ghost;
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
        let bag = Bag {
            items: save.inventory.clone(),
            world: save.world,
            away: save.away.clone(),
            chest: save.chest,
            skills: save.skills,
            ..default()
        };
        app.insert_resource(bag)
            .init_resource::<Pull>()
            .add_systems(Startup, spawn)
            .add_systems(Update, (menu, show_pulled).chain())
            .add_systems(PostUpdate, change_worlds);
    }
}

fn spawn(mut commands: Commands, settings: Res<Settings>, style: Res<Style>) {
    if !settings.test || settings.menu {
        commands.spawn((style.corner(4, Icon::Bag), Name::new("bag"), Button::Toggle));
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
        // Next to the panels.
        Button::Toggle,
        Menu,
    ));
    let size = Val::Px(PULLED_SIZE);
    commands.spawn((
        Node { position_type: PositionType::Absolute, width: size, height: size, ..default() },
        ImageNode::default(),
        GlobalZIndex(7),
        Visibility::Hidden,
        Ghost,
    ));
}

/// Every world keeps what was carried there (user decision 2027-01-01), however the player left it.
fn change_worlds(blocks: Res<Blocks>, mut bag: ResMut<Bag>, mut tale: ResMut<Tale>) {
    let now = blocks.0.generator.world;
    if bag.world == now {
        return;
    }
    let bag = &mut *bag;
    let new = bag.away.remove(&now).unwrap_or_default();
    let old = std::mem::replace(&mut bag.items, new);
    let full = |bag: &Inventory| bag.slots.iter().any(Option::is_some);
    let story = &mut tale.story;
    story.refilled = full(&bag.items);
    story.emptied = !story.refilled && (story.emptied || full(&old));
    if full(&old) {
        bag.away.insert(bag.world, old);
    }
    bag.world = now;
}

fn show_pulled(
    pull: Res<Pull>,
    icons: Res<Icons>,
    ghost: Single<(&mut Node, &mut ImageNode, &mut Visibility), With<Ghost>>,
) {
    let (mut node, mut image, mut visible) = ghost.into_inner();
    let pulled = pull.0.filter(|p| p.moved);
    visible.set_if_neq(if pulled.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some(p) = pulled {
        let corner = p.at - PULLED_SIZE / 2.0;
        (node.left, node.top) = (Val::Px(corner.x), Val::Px(corner.y));
        image.image = icons.get(p.item);
    }
}

/// Picture and number of a stack.
pub fn fill_slot(slot: &mut ChildSpawnerCommands, content: Slot, icons: &Icons) {
    let Some((item, n)) = content else { return };
    let size = Val::Percent(100.0);
    slot.spawn((ImageNode::new(icons.get(item)), Node { width: size, height: size, ..default() }));
    if n > 1 {
        slot.spawn((
            label(n.to_string(), 13.0, TEXT),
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
    (pointer, mut pull): (Pointer, ResMut<Pull>),
    (icons, player, blocks, condition): (Res<Icons>, Res<Player>, Res<Blocks>, Res<Condition>),
    root: Single<(Entity, &mut Visibility), With<Menu>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut bag: ResMut<Bag>,
    mut console: ResMut<Console>,
    mut sounds: ResMut<Sounds>,
    mut tale: ResMut<Tale>,
    mut view: Local<View>,
    mut shown: Local<Option<View>>,
) {
    let pressed = click.0.and_then(|e| buttons.get(e).ok().copied());
    let toggle = keys.any_just_pressed([KeyCode::KeyE, KeyCode::KeyI, KeyCode::Tab])
        || matches!(pressed, Some(Button::Toggle));
    if toggle || bag.open && keys.just_pressed(KeyCode::Escape) {
        let open = !bag.open;
        bag.set_open(open, &mut cursor);
        (view.picked, view.refused, pull.0) = (None, None, None);
    }
    let (root, mut visible) = root.into_inner();
    visible.set_if_neq(if bag.open { Visibility::Inherited } else { Visibility::Hidden });
    if !bag.open {
        if shown.take().is_some() {
            commands.entity(root).despawn_children();
        }
        return;
    }

    view.at = [Block::Workbench, Block::Oven, Block::Grill]
        .into_iter()
        .filter(|b| blocks.0.is_near(player.body.pos, *b, BENCH_REACH))
        .collect();
    let mut moved = None;
    match pressed {
        Some(Button::Slot(i)) => match view.picked.take() {
            Some(from) => moved = Some((from, i)),
            None => {
                let there = if i < SLOTS { bag.items.slots[i] } else { bag.chest[i - SLOTS] };
                view.picked = there.map(|_| i);
                pull.0 = there.and_then(|(item, _)| pointer.press(item));
            }
        },
        Some(Button::Recipe(i)) => view.recipe = i,
        Some(Button::Craft) => {
            let recipe = &RECIPES[view.recipe];
            // Without room for the result nothing is used up.
            if bag.items.craft(recipe, &view.at) {
                sounds.play(Sound::Craft);
                tale.deeds.push(Deed::Made(recipe.result));
            } else if bag.items.can_craft(recipe, &view.at) {
                console.say("Die Tasche ist voll".into());
            }
        }
        _ => {}
    }
    if let Some(pulled) = &mut pull.0
        && !pointer.follow(pulled)
    {
        // Let go beside the slots, it stays where it was.
        if pulled.moved {
            let on = pointer.hits.at(pulled.at).and_then(|e| buttons.get(e).ok());
            let from = view.picked.take();
            moved = from.zip(on.and_then(|b| if let Button::Slot(i) = b { Some(*i) } else { None }));
        }
        pull.0 = None;
    }
    if let Some((from, to)) = moved {
        let Bag { items, chest, .. } = &mut *bag;
        view.refused = chest::shift(items, chest, tale.story.linings, from, to);
        if view.refused.is_some() {
            sounds.play_as(Sound::Blow, 0.5, 0.6);
        }
    }
    view.chest = (player.mode == Mode::Boat).then_some(bag.chest);
    view.items = bag.items.clone();
    view.story = tale.story;
    view.gauges = Gauge::ALL.iter().map(|(g, ..)| g.of(&condition) as u32).collect();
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
    // Taps on the panels do not close the menu.
    root.spawn((Node { column_gap: Val::Px(8.0), align_items: AlignItems::Stretch, ..default() }, Clickable))
        .with_children(|row| {
            // Many lines: closer together, for small phones.
            let close = Node { row_gap: Val::Px(1.5), ..column(21.0) };
            row.spawn(panel(close)).with_children(|c| draw_skills(c, view));
            row.spawn(panel(column(44.0))).with_children(|c| draw_bag(c, view, icons));
            row.spawn(panel(column(28.0))).with_children(|c| draw_crafting(c, view, icons));
        });
}

fn draw_skills(c: &mut ChildSpawnerCommands, view: &View) {
    c.spawn(label("Zustand", 18.0, TEXT));
    for ((_, name, color), percent) in Gauge::ALL.into_iter().zip(&view.gauges) {
        draw_level(c, name, *percent, *percent, color);
    }
    c.spawn(label("Talente", 18.0, TEXT));
    for ((_, _, name, _), (level, progress)) in SKILLS.iter().zip(&view.skills) {
        draw_level(c, name, *level, *progress, ACCENT);
    }
}

/// Name and number above a bar.
fn draw_level(c: &mut ChildSpawnerCommands, name: &str, number: u32, percent: u32, color: Color) {
    c.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|line| {
        line.spawn(label(name, 13.0, TEXT));
        line.spawn(label(number.to_string(), 13.0, color));
    });
    let bar =
        |width: Val| Node { width, height: Val::Px(4.0), border_radius: BorderRadius::MAX, ..default() };
    c.spawn((bar(Val::Percent(100.0)), BackgroundColor(FIELD))).with_children(|b| {
        b.spawn((bar(Val::Percent(percent as f32)), BackgroundColor(color)));
    });
}

fn draw_bag(c: &mut ChildSpawnerCommands, view: &View, icons: &Icons) {
    let there = |i: usize| match view.chest {
        Some(chest) if i >= SLOTS => chest[i - SLOTS],
        _ => view.items.slots.get(i).copied().flatten(),
    };
    let title = match view.picked.and_then(there) {
        Some((item, _)) => format!("{}: Ziel antippen", item.name()),
        None => "Tasche".into(),
    };
    c.spawn(label(title, 18.0, TEXT));
    // The bar at the bottom of the screen is the last row.
    for row in [1, 2, 3, 0] {
        let gap = if row == 0 { 8.0 } else { 0.0 };
        c.spawn(Node { margin: UiRect::top(Val::Px(gap)), column_gap: Val::Px(3.0), ..default() })
            .with_children(|line| {
                for i in row * BAR..(row + 1) * BAR {
                    draw_slot(line, i, there(i), view, icons);
                }
            });
    }
    if view.chest.is_none() {
        return;
    }
    c.spawn(label("Truhe im Boot", 18.0, TEXT));
    c.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(3.0), ..default() }).with_children(
        |line| {
            for i in SLOTS..SLOTS + CHEST {
                draw_slot(line, i, there(i), view, icons);
            }
            let rule = || (chest::rule(view.story.linings), DIM);
            let (words, color) = view.refused.map_or_else(rule, |why| (why.into(), GOLD));
            let beside = Node { flex_shrink: 1.0, margin: UiRect::left(Val::Px(8.0)), ..default() };
            line.spawn(beside).with_children(|n| {
                n.spawn(label(words, 13.0, color));
            });
        },
    );
}

fn draw_slot(line: &mut ChildSpawnerCommands, i: usize, content: Slot, view: &View, icons: &Icons) {
    let edge = if view.picked == Some(i) { ACCENT } else { Color::NONE };
    line.spawn((
        Node {
            width: Val::Percent(10.6),
            flex_shrink: 0.0,
            aspect_ratio: Some(1.0),
            border: UiRect::all(Val::Px(2.0)),
            border_radius: BorderRadius::all(Val::Px(11.0)),
            ..default()
        },
        BackgroundColor(FIELD),
        BorderColor::all(edge),
        Clickable,
        Name::new(format!("slot{i}")),
        Button::Slot(i),
    ))
    .with_children(|s| {
        fill_slot(s, content, icons);
        // In the boat what cannot come along is dimmed.
        if view.chest.is_some()
            && content.is_some_and(|(item, _)| chest::refusal(item, view.story.linings).is_some())
        {
            let size = Val::Percent(100.0);
            s.spawn((
                Node { position_type: PositionType::Absolute, width: size, height: size, ..default() },
                BackgroundColor(Color::srgba(0.05, 0.06, 0.08, 0.6)),
            ));
        }
    });
}

fn draw_crafting(c: &mut ChildSpawnerCommands, view: &View, icons: &Icons) {
    c.spawn(label("Herstellen", 18.0, TEXT));
    let listed = |r: &Recipe| view.story.knows(r) && r.is_listed(&view.items);
    // With many ores in the bag there are many recipes.
    let width = if RECIPES.iter().filter(|r| listed(r)).count() > 20 { 11.8 } else { 17.5 };
    c.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(4.0), row_gap: Val::Px(4.0), ..default() })
        .with_children(|tiles| {
            for (i, recipe) in RECIPES.iter().enumerate().filter(|(_, r)| listed(r)) {
                let possible = view.items.can_craft(recipe, &view.at);
                let edge = if view.recipe == i { ACCENT } else { Color::NONE };
                tiles
                    .spawn((
                        Node {
                            width: Val::Percent(width),
                            aspect_ratio: Some(1.0),
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(11.0)),
                            ..default()
                        },
                        BackgroundColor(if possible { ACCENT.with_alpha(0.16) } else { FIELD }),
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
    if view.story.more_recipes() {
        c.spawn(label("Mehr Rezepte: Flaschenpost", 13.0, GOLD));
    }
    draw_recipe(c, view, &RECIPES[view.recipe], icons);
}

fn draw_recipe(c: &mut ChildSpawnerCommands, view: &View, recipe: &Recipe, icons: &Icons) {
    let count = if recipe.count > 1 { format!("{}x ", recipe.count) } else { String::new() };
    c.spawn(label(format!("{count}{}", recipe.result.name()), 16.0, TEXT));
    for &(item, n) in recipe.needs {
        let have = view.items.stock(item);
        c.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(6.0), ..default() })
            .with_children(|line| {
                let size = Val::Px(20.0);
                line.spawn((
                    ImageNode::new(icons.get(item)),
                    Node { width: size, height: size, ..default() },
                ));
                let color = if have >= n { TEXT } else { RED };
                line.spawn(label(format!("{} {have}/{n}", item.name()), 14.0, color));
            });
    }
    if let Some(at) = recipe.at.filter(|b| !view.at.contains(b)) {
        let words = match at {
            Block::Oven => "Braucht einen Ofen",
            Block::Grill => "Braucht einen Grill",
            _ => "Braucht eine Werkbank",
        };
        c.spawn(label(words, 14.0, RED));
    }
    let possible = view.items.can_craft(recipe, &view.at);
    c.spawn((pill(possible), Name::new("craft"), Button::Craft)).with_children(|b| {
        b.spawn(label("Herstellen", 15.0, if possible { INK } else { DIM }));
    });
}
