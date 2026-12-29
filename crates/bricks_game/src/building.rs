//! Building with board parts: hammer in the hand, a row of parts to choose from, a ghost that shows
//! where the part goes, pulling for whole walls and houses. Rules: `bricks_world::parts`.

use std::collections::BTreeSet;

use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bricks_world::noise::hash2;
use bricks_world::parts::{
    CELL, CHOICES, Choice, FOOT, Gable, Kind, Layer, Look, Part, REACH, STEPS, STOREY, Slot, Spot,
};
use bricks_world::physics::raycast;
use bricks_world::sound::Sound;
use bricks_world::{Block, Item, Parts, World};

use crate::config::Settings;
use crate::console::Console;
use crate::hotbar::Hotbar;
use crate::icons::Icons;
use crate::inventory::Bag;
use crate::player::{Controls, MainCamera};
use crate::shapes::{DARK_WOOD, LIGHT_WOOD, Shape, Wood};
use crate::sound::Sounds;
use crate::style::{ACCENT, FIELD};
use crate::testhook::SimClock;
use crate::touch::{TAP_SECONDS, TouchState};
use crate::ui::{Clickable, UiClick};
use crate::world::Blocks;

const PLANKS: Item = Item::Block(Block::Planks);
const ROOF: Color = Color::srgb(0.42, 0.22, 0.15);
const PAINT: Color = Color::srgb(0.2, 0.42, 0.4);
/// Buildings are drawn in pieces of this many metres.
const TILE: i32 = 16;

#[derive(Resource, Default)]
pub struct Building {
    pub chosen: usize,
    /// Something was built or taken away in this step (moves the hammer).
    pub struck: bool,
    from: Option<Spot>,
    list: Vec<(Slot, Part)>,
    held: f32,
}

impl Building {
    pub fn choice(&self) -> Choice {
        CHOICES[self.chosen]
    }

    /// What the line above the bar says.
    pub fn label(&self, parts: &Parts, bag: &Bag) -> String {
        let cost = match self.choice() {
            Choice::Part(kind) if self.list.len() < 2 => kind.cost() as i32,
            _ => parts.cost(&self.list),
        };
        let have = bag.items.count(PLANKS);
        let name = self.choice().name();
        if cost == 0 { name.into() } else { format!("{name}: {cost} Bretter (du hast {have})") }
    }
}

#[derive(Component)]
struct Palette;
#[derive(Component)]
struct Entry(usize);
#[derive(Component)]
pub struct Ghost;

pub struct BuildingPlugin;

impl Plugin for BuildingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Building>()
            .add_systems(Startup, spawn_ghost)
            .add_systems(Update, (choose, hammer, draw).chain().after(crate::player::move_player));
    }
}

/// The row of parts, shown while the hammer is in the hand.
pub fn spawn_palette(root: &mut ChildSpawnerCommands, icons: &Icons) {
    let row = Node { column_gap: Val::Px(3.0), display: Display::None, ..default() };
    root.spawn((row, Palette)).with_children(|row| {
        for i in 0..CHOICES.len() {
            row.spawn((
                Node {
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
                Name::new(format!("part{i}")),
                Entry(i),
            ))
            .with_child((
                ImageNode::new(icons.choice(i)),
                Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            ));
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
    bag: Res<Bag>,
    bar: Res<Hotbar>,
    mut building: ResMut<Building>,
    mut row: Query<&mut Node, With<Palette>>,
    mut entries: Query<(Entity, &Entry, &mut BorderColor, &mut BackgroundColor)>,
) {
    let shown = if bar.held(&bag) == Some(Item::Hammer) { Display::Flex } else { Display::None };
    for mut node in &mut row {
        if node.display != shown {
            node.display = shown;
        }
    }
    for (e, entry, mut border, mut back) in &mut entries {
        if click.0 == Some(e) {
            building.chosen = entry.0;
        }
        let chosen = entry.0 == building.chosen;
        border.set_if_neq(BorderColor::all(if chosen { ACCENT } else { Color::NONE }));
        back.set_if_neq(BackgroundColor(if chosen { ACCENT.with_alpha(0.16) } else { FIELD }));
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
    if bar.held(&bag) != Some(Item::Hammer) || bag.open {
        (b.from, b.held, touch.grip) = (None, 0.0, false);
        b.list.clear();
        *visible = Visibility::Hidden;
        return;
    }
    b.held = if controls.hold_at.is_some() { b.held + clock.dt } else { 0.0 };
    let down = controls.pull || b.held >= TAP_SECONDS;
    let choice = b.choice();
    let parts = blocks.0.parts();
    if let Some((eye, dir)) = crate::mining::aim(&controls, &touch, &settings, &window, *camera) {
        let (eye, dir) = (eye.to_array(), dir.to_array());
        let solid = |x, y, z| blocks.0.block(x, y, z).is_some_and(|b| b.is_solid());
        let ground = raycast(eye, dir, REACH, solid)
            .and_then(|(c, _)| bricks_world::parts::cell_distance(c, eye, dir));
        let look = Look { eye, dir, ground };
        let start = b.from.or_else(|| parts.start(choice, &look));
        b.list = match start {
            Some(s) if choice == Choice::Remove => vec![(s.slot, s.part)],
            Some(s) => parts.plan(choice, &s, &look),
            None => Vec::new(),
        };
        if down {
            b.from = start;
        }
    } else if b.from.is_none() {
        b.list.clear();
    }
    touch.grip = b.from.is_some() && controls.hold_at.is_some();

    if controls.tap_at.is_some() || b.from.is_some() && !down {
        b.from = None;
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
            b.struck = true;
        }
    }

    if b.list != *drawn {
        drawn.clone_from(&b.list);
        let mut parts = blocks.0.parts().clone();
        parts.build(&b.list);
        let mut shape = Shape::new();
        for &(slot, part) in &b.list {
            add_part(&mut shape, &parts, slot, part);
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
            add_part(&mut shape, parts, slot, part);
            add_posts(&mut posts, world, slot, part);
        }
        shape.color = DARK_WOOD;
        for [x, y, z, top] in posts {
            let [x, z] = [x, z].map(|v| v as f32);
            beam(&mut shape, Vec3::new(x, y as f32 - 0.05, z), Vec3::new(x, top as f32, z), 0.2);
        }
        let origin = Vec3::new((t[0] * TILE) as f32, 0.0, (t[1] * TILE) as f32);
        let mut local = Shape::new();
        local.add(&shape, Transform::from_translation(-origin));
        let new = (
            Mesh3d(meshes.add(local.build())),
            MeshMaterial3d(wood.0.clone()),
            Transform::from_translation(origin),
        );
        let e = commands.spawn(new).id();
        if let Some((_, old)) = tiles.insert(t, (around, e)) {
            commands.entity(old).despawn();
        }
    }
}

/// Posts at the ends of walls, and below floors that hang over lower ground: x, foot, z, top.
fn add_posts(posts: &mut BTreeSet<[i32; 4]>, world: &World, slot: Slot, part: Part) {
    let [x, y, z] = slot.at;
    if part.kind.is_wall() {
        let end = if slot.layer == Layer::EdgeX { [x + CELL, z] } else { [x, z + CELL] };
        for [x, z] in [[x, z], end] {
            posts.insert([x, y, z, y + STOREY]);
        }
    }
    if part.kind != Kind::Floor {
        return;
    }
    let parts = world.parts();
    for [x, z] in [[x, z], [x + CELL, z], [x, z + CELL], [x + CELL, z + CELL]] {
        // Upper floors rest on what is below them.
        let below = |dx: i32, dz: i32, layer| parts.get([x - dx, y - STOREY, z - dz], layer).is_some();
        let held = [(0, 0), (CELL, 0), (0, CELL), (CELL, CELL)].iter().any(|&(dx, dz)| {
            below(dx, dz, Layer::Flat)
                || dz == 0 && below(dx, dz, Layer::EdgeX)
                || dx == 0 && below(dx, dz, Layer::EdgeZ)
        });
        let ground = world.generator.height(x, z) + 1;
        if !held && ground < y {
            posts.insert([x, ground, z, y]);
        }
    }
}

/// Origin at the near left corner of a cell, -z leads to where the turn points.
fn facing(at: [i32; 3], turn: u8) -> Transform {
    Transform::from_translation(IVec3::from(at).as_vec3() + Vec3::new(1.0, 0.0, 1.0))
        * Transform::from_rotation(Quat::from_rotation_y(turn as f32 * std::f32::consts::FRAC_PI_2))
        * Transform::from_xyz(-1.0, 0.0, 1.0)
}

/// One part as it looks between its neighbours, in world coordinates.
fn add_part(s: &mut Shape, parts: &Parts, slot: Slot, part: Part) {
    let at = IVec3::from(slot.at).as_vec3();
    match part.kind {
        Kind::Floor => s.add(&floor(), Transform::from_translation(at)),
        Kind::Wall | Kind::Window | Kind::Door | Kind::Railing => {
            let mut model = match part.kind {
                Kind::Wall => wall(None),
                Kind::Window => window(),
                Kind::Door => door(part.open),
                _ => railing(),
            };
            if part.kind.is_wall() {
                model.color = DARK_WOOD;
                beam(&mut model, Vec3::new(-0.1, H, 0.0), Vec3::new(W + 0.1, H, 0.0), 0.2);
            }
            // The models look to +z.
            let turn = match (slot.layer, parts.looks_low(slot)) {
                (Layer::EdgeX, false) => 0.0,
                (Layer::EdgeX, true) => 180.0,
                (_, false) => 90.0,
                (_, true) => -90.0f32,
            };
            let start = match (slot.layer, parts.looks_low(slot)) {
                (Layer::EdgeX, true) => Vec3::X * W,
                (Layer::EdgeZ, false) => Vec3::Z * W,
                _ => Vec3::ZERO,
            };
            let turn = Quat::from_rotation_y(turn.to_radians());
            s.add(&model, Transform::from_translation(at + start).with_rotation(turn));
        }
        Kind::Stairs => s.add(&stairs(), facing(slot.at, part.turn)),
        Kind::Roof | Kind::Ridge => {
            let top = |dir: u8, dy: i32| {
                let [dx, dz] = bricks_world::parts::DIRS[(part.turn + dir) as usize % 4];
                let [x, y, z] = slot.at;
                parts.get([x + dx * CELL, y + dy, z + dz * CELL], Layer::Top)
            };
            let ends = [1, 3].map(|side| top(side, 0) != Some(&part));
            // Going on from a roof part below.
            let below = |dir| top(dir, -bricks_world::parts::RISE).is_some();
            if part.kind == Kind::Roof {
                let closed = top(0, bricks_world::parts::RISE).is_none();
                s.add(&slope(W, !below(2), ends, closed), facing(slot.at, part.turn));
            } else {
                s.add(&slope(W / 2.0, !below(2), ends, true), facing(slot.at, part.turn));
                let back = [ends[1], ends[0]];
                s.add(&slope(W / 2.0, !below(0), back, false), facing(slot.at, part.turn + 2));
            }
            for g in parts.ends(slot, part) {
                s.add(&gable(&g), facing(slot.at, part.turn));
            }
        }
    }
}

/// A board from one point to another; `face` is the direction its broad side looks to.
fn board(s: &mut Shape, from: Vec3, to: Vec3, width: f32, thick: f32, face: Vec3) {
    let along = (to - from).normalize();
    let face = (face - along * face.dot(along)).normalize();
    let (color, place) = (s.color, s.place);
    // Every board is a bit lighter or darker than the next.
    let r =
        hash2(7, (from.x * 97.0 + from.z * 31.0) as i32, (from.y * 89.0 + to.x * 13.0 + to.z * 5.0) as i32);
    s.color = Color::from(color.to_linear() * (0.8 + 0.4 * r)).with_alpha(1.0);
    let turn = Quat::from_mat3(&Mat3::from_cols(along.cross(face), along, face));
    s.place = place * Transform::from_translation((from + to) / 2.0).with_rotation(turn);
    s.plank(Vec3::new(width, from.distance(to), thick));
    (s.color, s.place) = (color, place);
}

fn beam(s: &mut Shape, from: Vec3, to: Vec3, size: f32) {
    let up = if (to - from).normalize().y.abs() > 0.9 { Vec3::Z } else { Vec3::Y };
    board(s, from, to, size, size, up);
}

const W: f32 = CELL as f32;
const H: f32 = STOREY as f32;

/// Overlapping boards along x, looking to +z, with an opening (x, y from .. to).
fn wall(open: Option<[f32; 4]>) -> Shape {
    let mut s = Shape::new();
    s.color = LIGHT_WOOD;
    for i in 0..15 {
        let y = 0.1 + 0.2 * i as f32;
        let tilt = Vec3::new(0.0, 0.16, 1.0);
        let mut row =
            |a: f32, b: f32| board(&mut s, Vec3::new(a, y, 0.0), Vec3::new(b, y, 0.0), 0.225, 0.04, tilt);
        match open {
            Some([x0, x1, y0, y1]) if y > y0 && y < y1 => {
                row(0.0, x0);
                row(x1, W);
            }
            _ => row(0.0, W),
        }
    }
    s.color = DARK_WOOD;
    if let Some([x0, x1, y0, y1]) = open {
        for x in [x0, x1] {
            board(&mut s, Vec3::new(x, y0, 0.02), Vec3::new(x, y1 + 0.05, 0.02), 0.1, 0.12, Vec3::Z);
        }
        board(&mut s, Vec3::new(x0 - 0.12, y1, 0.02), Vec3::new(x1 + 0.12, y1, 0.02), 0.12, 0.14, Vec3::Z);
    }
    s
}

fn window() -> Shape {
    let [x0, x1, y0, y1] = [0.55, 1.45, 1.0, 2.0];
    let mut s = wall(Some([x0, x1, y0, y1]));
    s.color = DARK_WOOD;
    board(&mut s, Vec3::new(x0 - 0.15, y0, 0.05), Vec3::new(x1 + 0.15, y0, 0.05), 0.2, 0.06, Vec3::Y);
    beam(&mut s, Vec3::new(1.0, y0, 0.0), Vec3::new(1.0, y1, 0.0), 0.045);
    beam(&mut s, Vec3::new(x0, 1.5, 0.0), Vec3::new(x1, 1.5, 0.0), 0.045);
    // Painted shutters.
    s.color = PAINT;
    for side in [-1.0, 1.0] {
        for i in 0..3 {
            let x = 1.0 + side * (0.57 + 0.13 * i as f32);
            board(&mut s, Vec3::new(x, y0 + 0.02, 0.07), Vec3::new(x, y1 - 0.02, 0.07), 0.12, 0.03, Vec3::Z);
        }
        for y in [y0 + 0.2, y1 - 0.2] {
            let x = |d: f32| Vec3::new(1.0 + side * d, y, 0.1);
            board(&mut s, x(0.52), x(0.88), 0.08, 0.03, Vec3::Z);
        }
    }
    s
}

fn door(open: bool) -> Shape {
    let [x0, x1, y1] = bricks_world::parts::DOOR;
    let mut s = wall(Some([x0, x1, -1.0, y1]));
    let mut leaf = Shape::new();
    leaf.color = PAINT;
    for i in 0..5 {
        let x = 0.09 + 0.18 * i as f32;
        board(&mut leaf, Vec3::new(x, 0.12, 0.0), Vec3::new(x, y1 - 0.08, 0.0), 0.175, 0.04, Vec3::Z);
    }
    leaf.color = DARK_WOOD;
    for y in [0.35, 1.8] {
        board(&mut leaf, Vec3::new(0.03, y, 0.035), Vec3::new(0.87, y, 0.035), 0.12, 0.03, Vec3::Z);
    }
    board(&mut leaf, Vec3::new(0.08, 0.4, 0.035), Vec3::new(0.82, 1.75, 0.035), 0.11, 0.03, Vec3::Z);
    // Opens to the inside.
    let turn = Quat::from_rotation_y(if open { 1.5 } else { 0.0 });
    s.add(&leaf, Transform::from_xyz(x0 + 0.05, 0.0, -0.02).with_rotation(turn));
    s
}

/// Its top lies a hand above the level, as the collision box.
fn floor() -> Shape {
    let mut s = Shape::new();
    let top = bricks_world::parts::DECK - 0.025;
    for i in 0..10 {
        let z = 0.1 + 0.2 * i as f32;
        board(&mut s, Vec3::new(0.0, top, z), Vec3::new(W, top, z), 0.19, 0.05, Vec3::Y);
    }
    s.color = DARK_WOOD;
    for x in [0.1, W / 2.0, W - 0.1] {
        beam(&mut s, Vec3::new(x, top - 0.085, 0.0), Vec3::new(x, top - 0.085, W), 0.12);
    }
    s
}

fn railing() -> Shape {
    let mut s = Shape::new();
    s.color = DARK_WOOD;
    for x in [0.05, W - 0.05] {
        beam(&mut s, Vec3::new(x, 0.0, 0.0), Vec3::new(x, 1.1, 0.0), 0.11);
    }
    s.color = LIGHT_WOOD;
    board(&mut s, Vec3::new(0.0, 1.07, 0.0), Vec3::new(W, 1.07, 0.0), 0.16, 0.05, Vec3::Y);
    for i in 1..8 {
        let x = W * i as f32 / 8.0;
        board(&mut s, Vec3::new(x, 0.15, 0.0), Vec3::new(x, 1.05, 0.0), 0.09, 0.03, Vec3::Z);
    }
    board(&mut s, Vec3::new(0.0, 0.2, 0.0), Vec3::new(W, 0.2, 0.0), 0.08, 0.05, Vec3::Z);
    s
}

/// Steps going up to -z, over two cells.
fn stairs() -> Shape {
    let (rise, run, steps) = (H, 2.0 * W - FOOT, STEPS);
    let mut s = Shape::new();
    // The foot keeps some distance from the edge of the cell.
    s.place = Transform::from_xyz(0.0, 0.0, -FOOT);
    s.color = DARK_WOOD;
    for x in [0.06, W - 0.06] {
        board(&mut s, Vec3::new(x, 0.0, 0.0), Vec3::new(x, rise, -run), 0.26, 0.07, Vec3::X);
        let up = Vec3::Y * 0.95;
        board(&mut s, up + Vec3::new(x, 0.1, 0.0), up + Vec3::new(x, rise, -run + 0.1), 0.1, 0.06, Vec3::Y);
        for t in [0.03, 0.35, 0.67, 0.98] {
            let foot = Vec3::new(x, rise * t, -run * t);
            beam(&mut s, foot, foot + up, 0.07);
        }
    }
    s.color = LIGHT_WOOD;
    for i in 0..steps {
        let t = (i + 1) as f32 / steps as f32;
        let p = Vec3::new(0.0, rise * t - 0.025, -run * (t - 0.5 / steps as f32));
        board(&mut s, p, p + Vec3::X * W, run / steps as f32 + 0.07, 0.05, Vec3::Y);
    }
    s
}

/// A slope from the origin up to -z. It reaches over the walls at the eaves and at open ends.
fn slope(run: f32, eaves: bool, ends: [bool; 2], closed: bool) -> Shape {
    let mut s = Shape::new();
    let out = Vec3::new(0.0, 1.0, 1.0);
    let low = if eaves { 0.4 } else { 0.0 };
    let (x0, x1) = (if ends[0] { -0.5 } else { 0.0 }, W + if ends[1] { 0.5 } else { 0.0 });
    s.color = DARK_WOOD;
    for x in [x0 + 0.08, W / 2.0, x1 - 0.08] {
        beam(&mut s, Vec3::new(x, -low - 0.02, low), Vec3::new(x, run - 0.07, 0.05 - run), 0.11);
    }
    if closed {
        beam(&mut s, Vec3::new(x0, run + 0.06, -run), Vec3::new(x1, run + 0.06, -run), 0.16);
    }
    // A closed layer below, or the sun shines through the gaps.
    let x = Vec3::X * (x0 + x1) / 2.0 + out * 0.03;
    board(&mut s, x + Vec3::new(0.0, -low, low), x + Vec3::new(0.0, run, -run), x1 - x0, 0.02, out);
    // Short boards like shingles, each row over the one below.
    let rows = ((run + low) / 0.19).ceil() as i32;
    let step = (run + low) / rows as f32;
    let n = ((x1 - x0) / 0.25) as i32;
    for i in 0..rows {
        let t = i as f32 * step - low;
        for k in 0..n {
            let x = x0 + 0.25 * k as f32 + 0.125;
            let r = hash2(3, i * 31 + (run * 10.0) as i32, k);
            s.color = Color::from(ROOF.to_linear() * (0.75 + 0.5 * r)).with_alpha(1.0);
            let from = Vec3::new(x, t - 0.05 * r, -t + 0.05 * r) + out * 0.09;
            let to = Vec3::new(x, t + 0.25, -t - 0.25) + out * 0.055;
            board(&mut s, from, to, 0.24, 0.03, out);
        }
    }
    s
}

/// Boards between a wall and the end of a roof, in the frame of the slope.
fn gable(g: &Gable) -> Shape {
    let mut s = Shape::new();
    s.color = LIGHT_WOOD;
    let right = g.is_right();
    let (x, out) = if right { (W, 1.0) } else { (0.0, -1.0) };
    let ridge = g.part.kind == Kind::Ridge;
    let top = if ridge { W / 2.0 } else { W };
    for i in 0..((g.below as f32 + top) / 0.2).round() as i32 {
        let y = 0.1 + 0.2 * i as f32 - g.below as f32;
        let a = (y - 0.05).max(0.0);
        let b = if ridge { W - a } else { W };
        board(&mut s, Vec3::new(x, y, -a), Vec3::new(x, y, -b), 0.225, 0.04, Vec3::new(out, 0.16, 0.0));
    }
    s
}
