//! Building with board parts: hammer in the hand, a row of parts to choose from, a ghost that shows
//! where the part goes, pulling for whole walls and houses. With the mouse it is built on letting go; a finger only
//! puts up the plan, which stands until a button builds or discards it. Rules: `bricks_world::parts`.

use std::collections::BTreeSet;

use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bricks_world::parts::{CHOICES, Choice, Look, PAINTS, Part, REACH, SETS, Slot};
use bricks_world::physics::raycast;
use bricks_world::sound::Sound;
use bricks_world::{Block, Item, Parts, World};

use crate::boards::{add_part, add_posts, draw_posts};
use crate::config::Settings;
use crate::console::Console;
use crate::hotbar::Hotbar;
use crate::icons::Icons;
use crate::inventory::Bag;
use crate::player::{Controls, MainCamera, Player};
use crate::quests::Tale;
use crate::shadows::ONLY_SHADOW;
use crate::shapes::{Shape, Wood};
use crate::sound::Sounds;
use crate::style::{self, ACCENT, FIELD, TEXT};
use crate::testhook::SimClock;
use crate::touch::{TAP_SECONDS, TouchState};
use crate::ui::{Clickable, UiClick};
use crate::world::Blocks;

const PLANKS: Item = Item::Block(Block::Planks);
/// Buildings are drawn in pieces of this many metres.
const TILE: i32 = 16;
/// Pieces with their middle farther away are drawn without the narrow edges of their boards, which are
/// smaller than a pixel there.
const FAR: f32 = 64.0;
/// Who goes farther away than this gives up the plan.
const LEFT: f32 = 40.0;

#[derive(Resource, Default)]
pub struct Building {
    /// Entry of the row: a part of the set, then the two switches (next set, colours).
    pub chosen: usize,
    /// Which of `CHOICES`.
    pub set: usize,
    /// Colours of new parts.
    pub paint: u8,
    /// The third colour is known.
    iron: bool,
    /// Quarter turns of what can be turned.
    pub turn: u8,
    /// Something was built or taken away in this step (moves the hammer).
    pub struck: bool,
    /// What the building here is still missing to become a home.
    pub home: String,
    /// Where pulling began.
    from: Option<Look>,
    /// The plan: where it begins and where it was pulled to. Without a crosshair it stands until it is confirmed.
    plan: Option<(Look, Look)>,
    list: Vec<(Slot, Part)>,
    held: f32,
    /// Pulling in the last step already.
    pressed: bool,
}

impl Building {
    /// `None` on a switch.
    pub fn choice(&self) -> Option<Choice> {
        CHOICES[self.set].get(self.chosen).copied()
    }

    /// A plan stands there and can be confirmed.
    pub fn waits(&self) -> bool {
        self.from.is_none() && !self.list.is_empty()
    }

    /// Of the row, with its switches.
    pub fn entries(&self) -> usize {
        CHOICES[self.set].len() + 2
    }

    /// Use a switch: the first goes on to the next set, the second to the other colours.
    fn switch(&mut self, second: bool) {
        if second {
            self.paint = (self.paint + 1) % (2 + self.iron as u8);
        } else {
            (self.set, self.chosen) = ((self.set + 1) % CHOICES.len(), 0);
        }
    }

    /// What the line above the bar says.
    pub fn label(&self, parts: &Parts, bag: &Bag) -> String {
        let Some(choice) = self.choice() else {
            return "Klicken zum Umschalten".into();
        };
        let cost = match choice {
            Choice::Part(kind) if self.list.len() < 2 => kind.cost() as i32,
            _ => parts.cost(&self.list),
        };
        let have = bag.items.count(PLANKS);
        let name = choice.name();
        let part = if cost == 0 { name.into() } else { format!("{name}: {cost} Bretter (du hast {have})") };
        if self.home.is_empty() { part } else { format!("{}\n{part}", self.home) }
    }
}

#[derive(Component)]
struct Palette;
#[derive(Component)]
struct Entry(usize);
/// The picture of an entry.
#[derive(Component)]
struct Picture(usize);
/// What a switch says.
#[derive(Component)]
struct Switch(usize);
/// Places for parts in the row, for the largest set.
const PLACES: usize = 10;
/// The button that turns, behind the two switches. The wheel leaves it out.
const TURN: usize = PLACES + 2;
#[derive(Component)]
pub struct Ghost;

pub struct BuildingPlugin;

impl Plugin for BuildingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Building>()
            .add_systems(Startup, spawn_ghost)
            .add_systems(Update, (choose, hammer, inspect, draw).chain().after(crate::player::move_player));
    }
}

/// The row of parts, shown while the hammer is in the hand.
pub fn spawn_palette(root: &mut ChildSpawnerCommands, icons: &Icons) {
    let row = Node {
        column_gap: Val::Px(3.0),
        align_items: AlignItems::Center,
        display: Display::None,
        ..default()
    };
    root.spawn((row, Palette)).with_children(|row| {
        for i in 0..PLACES {
            row.spawn((
                Node {
                    width: Val::Vw(4.2),
                    max_width: Val::Px(50.0),
                    aspect_ratio: Some(1.0),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(11.0)),
                    ..default()
                },
                BackgroundColor(FIELD),
                BorderColor::default(),
                Clickable,
                Name::new(format!("part{i}")),
                Entry(i),
            ))
            .with_child((
                ImageNode::new(icons.choice(0, 0, i)),
                Picture(i),
                Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            ));
        }
        for i in 0..3 {
            let name = Name::new(format!("part{}", PLACES + i));
            row.spawn((style::pill(false), name, Entry(PLACES + i)))
                .insert(Node {
                    padding: UiRect::axes(Val::Px(9.0), Val::Px(5.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                })
                .with_child((style::text("", 13.0, TEXT), Switch(i)));
        }
    });
}

fn spawn_ghost(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let material =
        materials.add(StandardMaterial { alpha_mode: AlphaMode::Blend, depth_bias: 50.0, ..default() });
    commands.spawn((
        Mesh3d::default(),
        MeshMaterial3d(material),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
        Ghost,
    ));
}

fn choose(
    click: Res<UiClick>,
    keys: Res<ButtonInput<KeyCode>>,
    bag: Res<Bag>,
    bar: Res<Hotbar>,
    icons: Res<Icons>,
    mut building: ResMut<Building>,
    mut row: Query<&mut Node, With<Palette>>,
    mut entries: Query<(Entity, &Entry, &mut BorderColor, &mut BackgroundColor)>,
    mut nodes: Query<(&Entry, &mut Node), Without<Palette>>,
    mut pictures: Query<(&Picture, &mut ImageNode)>,
    mut switches: Query<(&Switch, &mut Text)>,
    touch: Res<TouchState>,
    tale: Res<Tale>,
    mut shown: Local<Option<(usize, u8, bool, bool)>>,
) {
    let held = bar.held(&bag) == Some(Item::Hammer);
    let display = if held { Display::Flex } else { Display::None };
    for mut node in &mut row {
        if node.display != display {
            node.display = display;
        }
    }
    let clicked = entries.iter().find(|(e, ..)| click.0 == Some(*e)).map(|(_, entry, ..)| entry.0);
    if let Some(i) = clicked.filter(|&i| i < PLACES) {
        building.chosen = i;
    }
    building.iron = tale.story.has_ironwork();
    // While pulling a part up nothing changes.
    let free = held && building.from.is_none();
    if free && (clicked == Some(PLACES) || keys.just_pressed(KeyCode::KeyR)) {
        building.switch(false);
    }
    if free && (clicked == Some(PLACES + 1) || keys.just_pressed(KeyCode::KeyC)) {
        building.switch(true);
    }
    // Also while pulling: the preview shows it.
    let turns = building.choice().is_some_and(Choice::turns);
    if held && turns && (clicked == Some(TURN) || keys.just_pressed(KeyCode::KeyQ)) {
        building.turn = (building.turn + 1) % 4;
    }
    for (_, entry, mut border, mut back) in &mut entries {
        let n = CHOICES[building.set].len();
        // The switches follow the parts of the set, whatever their number.
        let i = if entry.0 < PLACES { entry.0 } else { entry.0 - PLACES + n };
        let chosen = i == building.chosen && (entry.0 < n || entry.0 >= PLACES);
        let idle = if entry.0 < PLACES { Color::NONE } else { ACCENT.with_alpha(0.45) };
        border.set_if_neq(BorderColor::all(if chosen { ACCENT } else { idle }));
        back.set_if_neq(BackgroundColor(if chosen { ACCENT.with_alpha(0.16) } else { FIELD }));
    }
    let now = (building.set, building.paint, touch.seen, turns);
    if *shown != Some(now) {
        *shown = Some(now);
        let n = CHOICES[now.0].len();
        for (entry, mut node) in &mut nodes {
            let there = entry.0 < n || entry.0 >= PLACES && (entry.0 != TURN || turns);
            node.display = if there { Display::Flex } else { Display::None };
        }
        for (picture, mut image) in pictures.iter_mut().filter(|(p, _)| p.0 < n) {
            image.image = icons.choice(now.0, now.1, picture.0);
        }
        for (switch, mut text) in &mut switches {
            let (key, what) = match switch.0 {
                0 => ("R", SETS[now.0]),
                1 => ("C", PAINTS[now.1 as usize]),
                _ => ("Q", "Drehen"),
            };
            // Fingers have no keys.
            text.0 = if now.2 { what.into() } else { format!("{key}: {what}") };
        }
    }
}

pub fn hammer(
    settings: Res<Settings>,
    clock: Res<SimClock>,
    controls: Res<Controls>,
    bar: Res<Hotbar>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut touch: ResMut<TouchState>,
    mut bag: ResMut<Bag>,
    mut blocks: ResMut<Blocks>,
    mut building: ResMut<Building>,
    mut console: ResMut<Console>,
    mut sounds: ResMut<Sounds>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    ghost: Single<(&mut Mesh3d, &mut Visibility, &MeshMaterial3d<StandardMaterial>), With<Ghost>>,
    mut drawn: Local<Vec<(Slot, Part)>>,
) {
    let b = &mut *building;
    b.struck = false;
    let (mut mesh, mut visible, material) = ghost.into_inner();
    let hammer = bar.held(&bag) == Some(Item::Hammer);
    if !hammer || bag.open {
        (b.from, b.held, touch.grip) = (None, 0.0, false);
        // The plan waits while the player makes the boards for it.
        b.plan = b.plan.filter(|_| hammer);
        b.list.clear();
        *visible = Visibility::Hidden;
        return;
    }
    b.held = if controls.hold_at.is_some() { b.held + clock.dt } else { 0.0 };
    let down = controls.pull || b.held >= TAP_SECONDS;
    let tap = controls.tap_at.is_some();
    let click = tap || down && !b.pressed;
    b.pressed = down;
    let Some(choice) = b.choice() else {
        if click {
            b.switch(b.chosen + 1 == b.entries());
        }
        b.list.clear();
        *visible = Visibility::Hidden;
        return;
    };
    let parts = blocks.0.parts();
    let eye = camera.1.translation();
    b.plan = b.plan.filter(|(l, _)| !controls.discard && eye.distance(l.eye.into()) < LEFT);
    // A finger that has just come down may still turn the view.
    let sure = tap || down || controls.hold_at.is_none();
    let aim = crate::mining::aim(&controls, &touch, &settings, &window, *camera).filter(|_| sure);
    if let Some((eye, dir)) = aim {
        let (eye, dir) = (eye.to_array(), dir.to_array());
        let solid = |x, y, z| blocks.0.block(x, y, z).is_some_and(|b| b.is_solid());
        let ground = raycast(eye, dir, REACH, solid)
            .and_then(|(c, _)| bricks_world::parts::cell_distance(c, eye, dir));
        let look = Look { eye, dir, ground, paint: b.paint, turn: b.turn };
        b.plan = Some((b.from.unwrap_or(look), look));
    }
    // Colours and turns can still be changed.
    let (paint, turn) = (b.paint, b.turn);
    let ends = b.plan.map(|(a, z)| (Look { paint, turn, ..a }, Look { paint, turn, ..z }));
    let start = ends.and_then(|(a, z)| Some((parts.start(choice, &a)?, a, z)));
    b.list = match &start {
        Some((s, ..)) if choice == Choice::Remove => vec![(s.slot, s.part)],
        Some((s, _, to)) => parts.plan(choice, s, to),
        None => Vec::new(),
    };
    let released = b.from.is_some() && !down;
    if down {
        b.from = start.map(|(_, a, _)| a);
    }
    touch.grip = b.from.is_some() && controls.hold_at.is_some();

    if released {
        b.from = None;
    }
    if controls.build || released && crate::mining::uses_crosshair(&touch, &settings) {
        let mut list = std::mem::take(&mut b.list);
        if !list.is_empty() {
            let built = if choice == Choice::Remove {
                take_away(&mut blocks.0, &mut bag, list[0])
            } else {
                put_up(&mut blocks.0, &mut bag, &mut list)
            };
            match built {
                Ok(()) => sounds.play(Sound::Place),
                Err(problem) => console.say(problem),
            }
            b.plan = None;
            b.struck = true;
        }
    }

    if b.list != *drawn {
        drawn.clone_from(&b.list);
        let mut parts = blocks.0.parts().clone();
        parts.build(&b.list);
        let mut shape = Shape::new();
        for &(slot, part) in &b.list {
            add_part(&mut shape, &blocks.0, &parts, slot, part);
        }
        if !shape.is_empty() {
            mesh.0 = meshes.add(shape.build());
        }
        if let Some(mut m) = materials.get_mut(&material.0) {
            let short = parts_cost(&blocks.0, &b.list) > bag.items.count(PLANKS) as i32;
            let red = choice == Choice::Remove || short;
            (m.base_color, m.emissive) = if red {
                (Color::srgba(1.0, 0.45, 0.3, 0.42), LinearRgba::rgb(0.9, 0.16, 0.06))
            } else {
                (Color::srgba(0.4, 1.0, 0.85, 0.42), LinearRgba::rgb(0.12, 0.9, 0.7))
            };
        }
    }
    *visible = if b.list.is_empty() { Visibility::Hidden } else { Visibility::Inherited };
}

/// Looks at the house around the player or the one in front when something has changed.
fn inspect(
    bar: Res<Hotbar>,
    bag: Res<Bag>,
    blocks: Res<Blocks>,
    player: Res<Player>,
    mut building: ResMut<Building>,
    camera: Single<&GlobalTransform, With<MainCamera>>,
    mut last: Local<Option<(u64, i32, IVec3, Vec<[i32; 3]>)>>,
) {
    if bar.held(&bag) != Some(Item::Hammer) {
        *last = None;
        return;
    }
    let world = &blocks.0;
    let feet = player.body.pos;
    let (eye, dir) = (camera.translation().to_array(), camera.forward().to_array());
    let behind = world.behind(eye, dir);
    let now = (world.changes, world.generator.world, Vec3::from(feet).floor().as_ivec3(), behind);
    if last.as_ref() != Some(&now) {
        building.home = world.home(feet, &now.3).map_or(String::new(), |h| h.text());
        *last = Some(now);
    }
}

fn parts_cost(world: &World, list: &[(Slot, Part)]) -> i32 {
    world.parts().cost(list)
}

/// Build as far as the boards last.
fn put_up(world: &mut World, bag: &mut Bag, list: &mut Vec<(Slot, Part)>) -> Result<(), String> {
    let (have, all) = (bag.items.count(PLANKS) as i32, list.len());
    while !list.is_empty() && parts_cost(world, list) > have {
        list.pop();
    }
    let n = list.len();
    if n > 0 {
        let cost = parts_cost(world, list);
        if cost > 0 {
            bag.items.remove(PLANKS, cost as u32);
        } else {
            bag.items.add(PLANKS, -cost as u32);
        }
        world.parts_mut().build(list);
        world.weed(list);
    }
    match n {
        0 => Err("Dafür fehlen dir Bretter".into()),
        n if n < all => Err(format!("Die Bretter reichen für {n} von {all} Teilen")),
        _ => Ok(()),
    }
}

/// All boards come back. Nothing is lost: with a full bag the part stays.
fn take_away(world: &mut World, bag: &mut Bag, (slot, part): (Slot, Part)) -> Result<(), String> {
    let n = part.kind.cost();
    let left = bag.items.add(PLANKS, n);
    if left > 0 {
        bag.items.remove(PLANKS, n - left);
        return Err("Die Tasche ist voll".into());
    }
    world.parts_mut().0.remove(&slot);
    Ok(())
}

/// Keeps the meshes of all buildings up to date.
fn draw(
    mut commands: Commands,
    blocks: Res<Blocks>,
    wood: Res<Wood>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut done: Local<Option<(i32, u64)>>,
    mut tiles: Local<HashMap<[i32; 2], (Vec<(Slot, Part)>, Entity)>>,
) {
    let world = &blocks.0;
    let state = (world.generator.world, world.rebuilt);
    if *done == Some(state) {
        return;
    }
    // Another world has other ground below the same house.
    let moved = done.is_none_or(|d| d.0 != state.0);
    *done = Some(state);
    let parts = world.parts();
    let tile = |s: &Slot| [s.at[0].div_euclid(TILE), s.at[2].div_euclid(TILE)];
    let needed: BTreeSet<[i32; 2]> = parts.0.keys().map(tile).collect();
    tiles.retain(|t, (_, e)| {
        let keep = !moved && needed.contains(t);
        if !keep {
            commands.entity(*e).despawn();
        }
        keep
    });
    for t in needed {
        // What a part looks like depends on its neighbours.
        let near = |s: &Slot| {
            [(0, s.at[0]), (1, s.at[2])]
                .iter()
                .all(|&(a, v)| (t[a] * TILE - 4..(t[a] + 1) * TILE + 4).contains(&v))
        };
        let around: Vec<_> = parts.0.iter().filter(|(s, _)| near(s)).map(|(s, p)| (*s, *p)).collect();
        if tiles.get(&t).is_some_and(|(old, _)| *old == around) {
            continue;
        }
        let mut shape = Shape::new();
        let mut posts = BTreeSet::new();
        for &(slot, part) in around.iter().filter(|(s, _)| tile(s) == t) {
            add_part(&mut shape, world, parts, slot, part);
            add_posts(&mut posts, world, slot, part);
        }
        draw_posts(&mut shape, &posts);
        let origin = Vec3::new((t[0] * TILE) as f32, 0.0, (t[1] * TILE) as f32);
        let mut local = Shape::new();
        local.add(&shape, Transform::from_translation(-origin));
        let coarse = Mesh3d(meshes.add(local.coarse().build()));
        let wood = MeshMaterial3d(wood.0.clone());
        let range = |from, to| VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(from, to) };
        let e = commands
            .spawn((Transform::from_translation(origin), Visibility::default()))
            .with_children(|tile| {
                let near = Mesh3d(meshes.add(local.build()));
                tile.spawn((near, wood.clone(), range(0.0, FAR), NotShadowCaster));
                tile.spawn((coarse.clone(), wood.clone(), range(FAR, f32::MAX), NotShadowCaster));
                tile.spawn((coarse, wood, ONLY_SHADOW));
            })
            .id();
        if let Some((_, old)) = tiles.insert(t, (around, e)) {
            commands.entity(old).despawn();
        }
    }
}
