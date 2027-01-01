//! Small pictures of all items for the bar and the menu, painted at start (no image files).

use bevy::asset::RenderAssetUsages;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bricks_world::items::{ITEMS, Material as Stuff, Tool};
use bricks_world::noise::hash2;
use bricks_world::parts::{CHOICES, Choice, Kind};
use bricks_world::{Block, Item};

const SIZE: u32 = 64;

#[derive(Resource)]
pub struct Icons(HashMap<Item, Handle<Image>>, [[Vec<Handle<Image>>; CHOICES.len()]; 3]);

impl Icons {
    pub fn get(&self, item: Item) -> Handle<Image> {
        self.0.get(&item).cloned().unwrap_or_default()
    }

    /// Entry of the building row.
    pub fn choice(&self, set: usize, paint: u8, i: usize) -> Handle<Image> {
        self.1[paint as usize][set][i].clone()
    }
}

pub struct IconsPlugin;

impl Plugin for IconsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, |mut commands: Commands, mut images: ResMut<Assets<Image>>| {
            let all =
                ITEMS.iter().map(|&(item, ..)| (item, images.add(paint(|p| color_at(item, p))))).collect();
            let mut set = |set: &[Choice], scheme: usize| {
                set.iter().map(|&c| images.add(paint(|p| choice_at(c, scheme, p)))).collect::<Vec<_>>()
            };
            let parts = [0, 1, 2].map(|scheme| CHOICES.map(|choices| set(choices, scheme)));
            commands.insert_resource(Icons(all, parts));
        });
    }
}

fn paint(color_at: impl Fn(Vec2) -> Option<Vec3>) -> Image {
    /// Samples per pixel and axis, for smooth edges.
    const FINE: u32 = 3;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (mut sum, mut hits) = (Vec3::ZERO, 0.0);
            for k in 0..FINE * FINE {
                let sub = Vec2::new((k % FINE) as f32 + 0.5, (k / FINE) as f32 + 0.5) / FINE as f32;
                let p = (Vec2::new(x as f32, y as f32) + sub) / SIZE as f32;
                if let Some(c) = color_at(p) {
                    sum += c;
                    hits += 1.0;
                }
            }
            let c = (sum / f32::max(hits, 1.0)).clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
            let alpha = hits / (FINE * FINE) as f32 * 255.0;
            data.extend([c.x as u8, c.y as u8, c.z as u8, alpha as u8]);
        }
    }
    Image::new(
        Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

const WOOD: Vec3 = Vec3::new(0.62, 0.43, 0.26);
const DARK: Vec3 = Vec3::new(0.4, 0.27, 0.16);
/// Like blueberries, not to be taken for apples (user wish 2027-01-01).
const BERRY: Vec3 = Vec3::new(0.38, 0.3, 0.82);
const RED: Vec3 = Vec3::new(0.86, 0.12, 0.18);
const LEAF: Vec3 = Vec3::new(0.32, 0.6, 0.25);
const LIGHT: Vec3 = Vec3::new(0.8, 0.61, 0.4);

/// sRGB colour of a picture at p (0..1, y down); `None` = transparent.
fn color_at(item: Item, p: Vec2) -> Option<Vec3> {
    match item {
        Item::Block(Block::Workbench) => workbench(p),
        Item::Block(Block::BerryBush) => bush(p),
        Item::Block(Block::Torch) => torch(p),
        Item::Block(Block::Campfire) => campfire(p),
        Item::Block(Block::Oven) => oven(p),
        Item::Block(Block::Grill) => grill(p),
        Item::Block(Block::BedHead) => bed(p),
        Item::Block(Block::Bench) => bench(p),
        Item::Block(Block::Board) => board(p),
        Item::Block(Block::Glowcap) => mushroom(p),
        Item::Block(Block::Emberflower) => emberflower(p),
        Item::Block(Block::SkyTree) => sky_tree(p),
        Item::Block(Block::Skyflower) => skyflower(p),
        Item::Block(Block::Lavender) => lavender(p),
        Item::Block(Block::Fern) => fern(p),
        Item::Block(Block::Wheat) => grain(p),
        Item::Block(Block::Sapling) => sapling(p),
        Item::Block(Block::CarrotSprout) => seeds(p),
        Item::Block(Block::AppleLeaves) => [(0.3, 0.6), (0.44, 0.78), (0.68, 0.62), (0.52, 0.3)]
            .into_iter()
            .find_map(|(x, y)| ball(p, Vec2::new(x, y), 0.075, RED))
            .or_else(|| cube(Block::PickedApples, p)),
        Item::Block(b) if b.is_crystal() => crystal(b, p),
        Item::Block(b) => cube(b, p),
        Item::Berries => [(0.36, 0.62), (0.64, 0.6), (0.5, 0.36)]
            .into_iter()
            .find_map(|(x, y)| ball(p, Vec2::new(x, y), 0.17, BERRY))
            .or_else(|| ball(p, Vec2::new(0.72, 0.3), 0.12, LEAF)),
        Item::Apple => apple(p),
        Item::Carrot => carrot(p),
        Item::Bread => bread(p),
        Item::Knife => knife(p),
        Item::Maggot => [(0.24, 0.62), (0.36, 0.5), (0.5, 0.45), (0.64, 0.5), (0.76, 0.62)]
            .into_iter()
            .enumerate()
            .find_map(|(i, (x, y))| {
                let head = Vec3::new(0.55, 0.36, 0.2);
                ball(p, Vec2::new(x, y), 0.13, if i == 4 { head } else { Vec3::new(0.93, 0.88, 0.72) })
            }),
        Item::RawHare => meat(p, 0.8, [0.86, 0.45, 0.44]),
        Item::RawVenison => meat(p, 1.0, [0.72, 0.16, 0.2]),
        Item::RawBoar => meat(p, 1.0, [0.92, 0.52, 0.52]),
        Item::RoastHare => meat(p, 0.8, [0.78, 0.45, 0.2]),
        Item::RoastVenison => meat(p, 1.0, [0.5, 0.26, 0.13]),
        Item::DriedBoar => [0.24, 0.48, 0.72].into_iter().find_map(|x| {
            let (d, side) = bar(p, Vec2::new(x - 0.06, 0.84), Vec2::new(x + 0.1, 0.16));
            let fat = (side * 30.0 + p.y * 9.0).sin() > 0.75;
            (d < 0.075).then(|| if fat { Vec3::new(0.78, 0.5, 0.36) } else { Vec3::new(0.42, 0.17, 0.12) })
        }),
        Item::Tallow => ball(p, Vec2::new(0.5, 0.56), 0.33, Vec3::new(0.86, 0.78, 0.55)),
        Item::Stick => {
            let (d, side) = bar(p, Vec2::new(0.26, 0.82), Vec2::new(0.74, 0.18));
            (d < 0.045).then(|| WOOD * (1.0 + side * 6.0))
        }
        Item::Tool(tool, stuff) => tool_at(tool, stuff, p),
        Item::Shield(stuff) => shield(stuff, p),
        Item::Boat => boat(p),
        Item::Hammer => hammer(p),
        Item::Rake => rake(p),
        Item::SkyShard => {
            // A long crystal with a bright and a dark side.
            let (d, _) = bar(p, Vec2::new(0.36, 0.84), Vec2::new(0.64, 0.16));
            let along = ((0.84 - p.y) / 0.68).clamp(0.0, 1.0);
            let bright = p.x > 0.36 + 0.28 * along;
            let blue = if bright { Vec3::new(0.75, 0.93, 1.0) } else { Vec3::new(0.3, 0.55, 0.95) };
            (d < 0.17 * (1.0 - (along * 2.0 - 1.1).abs().min(1.0))).then_some(blue)
        }
        Item::ToughRoot => {
            let ways = [
                ((0.5, 0.12), (0.46, 0.5), 0.09),
                ((0.46, 0.48), (0.2, 0.88), 0.055),
                ((0.46, 0.48), (0.52, 0.92), 0.05),
                ((0.46, 0.48), (0.8, 0.8), 0.055),
            ];
            ways.into_iter().find_map(|(a, b, thick)| {
                let (d, side) = bar(p, a.into(), b.into());
                (d < thick).then(|| DARK * (1.25 + side * 6.0))
            })
        }
        Item::StarHammer => {
            let (head, side) = bar(p, Vec2::new(0.4, 0.14), Vec2::new(0.84, 0.46));
            let star = (p - Vec2::new(0.62, 0.3)).abs();
            if star.x.sqrt() + star.y.sqrt() < 0.36 {
                return Some(Vec3::new(1.0, 0.9, 0.6));
            }
            if head < 0.13 {
                return Some(Vec3::new(0.72, 0.5, 1.0) * (0.95 - side * 3.0));
            }
            let (d, side) = bar(p, Vec2::new(0.18, 0.88), Vec2::new(0.6, 0.34));
            (d < 0.045).then(|| Vec3::new(0.36, 0.3, 0.5) * (1.0 + side * 7.0))
        }
        Item::StoneHeart => {
            // Two humps and a tip, with a crack that glows.
            let q = Vec2::new((p.x - 0.5).abs(), p.y - 0.42);
            let inside =
                (q - Vec2::new(0.15, -0.08)).length() < 0.19 || q.y > -0.05 && q.x * 1.25 + q.y < 0.4;
            let crack = (p.x - 0.5 - 0.06 * (p.y * 22.0).sin()).abs() < 0.03 && p.y > 0.35 && p.y < 0.7;
            let stone = Vec3::new(0.5, 0.52, 0.58) * (1.15 - 0.6 * p.y);
            inside.then_some(if crack { Vec3::new(0.35, 1.0, 0.9) } else { stone })
        }
        Item::BogPearl => ball(p, Vec2::splat(0.5), 0.3, Vec3::new(0.55, 0.78, 0.66)),
    }
}

fn apple(p: Vec2) -> Option<Vec3> {
    let (stem, _) = bar(p, Vec2::new(0.5, 0.34), Vec2::new(0.56, 0.14));
    let leaf = (p - Vec2::new(0.69, 0.2)).rotate(Vec2::from_angle(0.5)) / Vec2::new(0.14, 0.065);
    if leaf.length() < 1.0 {
        return Some(LEAF);
    }
    if stem < 0.025 {
        return Some(DARK);
    }
    // Two halves make the dent at the top.
    let red = Vec3::new(0.86, 0.16, 0.14);
    ball(p, Vec2::new(0.4, 0.58), 0.27, red).or_else(|| ball(p, Vec2::new(0.6, 0.58), 0.27, red * 0.92))
}

fn carrot(p: Vec2) -> Option<Vec3> {
    let (a, b) = (Vec2::new(0.62, 0.36), Vec2::new(0.2, 0.86));
    let along = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    let (d, side) = bar(p, a, b);
    if d < 0.13 * (1.0 - along).powf(0.6) + 0.01 {
        let ring = (along * 7.0 + side * 3.0).fract() < 0.14;
        return Some(Vec3::new(0.96, 0.5, 0.14) * if ring { 0.8 } else { 1.0 + side * 2.0 });
    }
    [(0.6, 0.08), (0.78, 0.1), (0.92, 0.26)].into_iter().find_map(|(x, y)| {
        let (d, _) = bar(p, Vec2::new(0.66, 0.32), Vec2::new(x, y));
        (d < 0.045).then_some(LEAF)
    })
}

fn bread(p: Vec2) -> Option<Vec3> {
    let q = (p - Vec2::new(0.5, 0.54)).rotate(Vec2::from_angle(0.35));
    let inside = (q / Vec2::new(0.42, 0.24)).length() < 1.0;
    let cut = [-0.2, 0.0, 0.2].into_iter().any(|x| (q.x - x + q.y * 0.5).abs() < 0.03 && q.y.abs() < 0.13);
    let crust = Vec3::new(0.8, 0.52, 0.25) * (1.0 - 1.1 * q.y);
    inside.then_some(if cut { Vec3::new(0.97, 0.83, 0.58) } else { crust })
}

fn grain(p: Vec2) -> Option<Vec3> {
    let gold = Vec3::new(0.93, 0.74, 0.32);
    [(0.5, 0.1), (0.24, 0.2), (0.76, 0.2)].into_iter().find_map(|(x, y)| {
        let (tip, foot) = (Vec2::new(x, y), Vec2::new(0.5, 0.92));
        let along = (foot - tip).normalize();
        // Grains on both sides of the upper half.
        for i in 0..5 {
            for side in [-1.0, 1.0] {
                let at = tip + along * (0.04 + 0.085 * i as f32) + along.perp() * 0.045 * side;
                if (p - at).length() < 0.045 {
                    return Some(gold * (1.0 - 0.12 * side));
                }
            }
        }
        (bar(p, tip, foot).0 < 0.02).then_some(gold * 0.8)
    })
}

fn sapling(p: Vec2) -> Option<Vec3> {
    [(0.5, 0.26, 0.17), (0.32, 0.42, 0.13), (0.68, 0.44, 0.13)]
        .into_iter()
        .find_map(|(x, y, r)| ball(p, Vec2::new(x, y), r, LEAF * 1.15))
        .or_else(|| ((p.x - 0.5).abs() < 0.035 && (0.3..0.84).contains(&p.y)).then_some(WOOD))
        .or_else(|| ball(p, Vec2::new(0.5, 0.86), 0.12, DARK))
}

fn seeds(p: Vec2) -> Option<Vec3> {
    [(0.3, 0.34), (0.58, 0.26), (0.74, 0.5), (0.44, 0.56), (0.26, 0.72), (0.62, 0.76)].into_iter().find_map(
        |(x, y)| {
            let q = (p - Vec2::new(x, y)).rotate(Vec2::from_angle(x * 9.0)) / Vec2::new(0.11, 0.06);
            (q.length() < 1.0).then(|| Vec3::new(0.78, 0.6, 0.36) * (1.1 - 0.3 * q.y))
        },
    )
}

fn hammer(p: Vec2) -> Option<Vec3> {
    let (head, side) = bar(p, Vec2::new(0.5, 0.2), Vec2::new(0.76, 0.42));
    if head < 0.09 {
        return Some(Vec3::new(0.5, 0.52, 0.56) * (1.0 - side * 4.0));
    }
    let (d, side) = bar(p, Vec2::new(0.22, 0.84), Vec2::new(0.62, 0.32));
    (d < 0.04).then(|| WOOD * (1.0 + side * 7.0))
}

fn rake(p: Vec2) -> Option<Vec3> {
    let (a, b) = (Vec2::new(0.5, 0.14), Vec2::new(0.86, 0.46));
    for i in 0..5 {
        let root = a.lerp(b, (i as f32 + 0.4) / 4.8);
        if bar(p, root, root + Vec2::new(0.1, -0.12)).0 < 0.022 {
            return Some(Vec3::new(0.5, 0.52, 0.56));
        }
    }
    if bar(p, a, b).0 < 0.04 {
        return Some(WOOD * 0.8);
    }
    let (d, side) = bar(p, Vec2::new(0.16, 0.88), a.midpoint(b));
    (d < 0.035).then(|| WOOD * (1.0 + side * 7.0))
}

/// Pictures of the building row.
fn choice_at(choice: Choice, scheme: usize, p: Vec2) -> Option<Vec3> {
    let [light, dark, accent, tiles] = SCHEMES[scheme];
    let inside = |x0: f32, x1: f32, y0: f32, y1: f32| (x0..x1).contains(&p.x) && (y0..y1).contains(&p.y);
    let rows = |c: Vec3, v: f32| Some(c * if (v * 8.0).fract() < 0.16 { 0.65 } else { 1.0 });
    let wall = || if inside(0.16, 0.84, 0.1, 0.9) { rows(light, p.y) } else { None };
    let post = |x: f32| (p.x - x).abs() < 0.045 && inside(0.0, 1.0, 0.25, 0.85);
    match choice {
        Choice::Part(Kind::Floor) => {
            // Seen from the side: boards that run away from the viewer.
            let v = (p.y - 0.32) / 0.36;
            let u = (p.x - 0.5) / (0.3 + 0.14 * v) / 2.0 + 0.5;
            let c = light * if (u * 5.0).fract() < 0.1 { 0.65 } else { 1.0 };
            if inside(0.06, 0.94, 0.68, 0.76) {
                return Some(dark);
            }
            ((0.0..1.0).contains(&v) && (0.0..1.0).contains(&u)).then_some(c)
        }
        Choice::Part(Kind::Wall) => wall(),
        Choice::Part(Kind::Window) => {
            let bars = (p.x - 0.5).abs() < 0.02 || (p.y - 0.45).abs() < 0.02;
            match () {
                _ if inside(0.34, 0.66, 0.28, 0.62) => {
                    Some(if bars { dark } else { Vec3::new(0.7, 0.87, 0.95) })
                }
                _ if inside(0.2, 0.8, 0.28, 0.62) => Some(accent),
                _ => wall(),
            }
        }
        Choice::Part(Kind::Door) if inside(0.32, 0.68, 0.3, 0.9) => {
            let knob = p.distance(Vec2::new(0.61, 0.62)) < 0.03;
            Some(if knob { light } else { accent * if (p.x * 11.0).fract() < 0.12 { 0.7 } else { 1.0 } })
        }
        Choice::Part(Kind::Door) => wall(),
        Choice::Part(Kind::Railing) => {
            if inside(0.06, 0.94, 0.25, 0.34) {
                return Some(light);
            }
            if [0.12, 0.88].into_iter().any(post) {
                return Some(dark);
            }
            [0.31, 0.5, 0.69].into_iter().any(post).then_some((dark + light) / 2.0)
        }
        Choice::Part(Kind::Stairs) => {
            let step = ((p.x - 0.1) / 0.2).floor();
            let top = 0.74 - 0.16 * step;
            inside(0.1, 0.9, top, 0.9).then(|| if p.y < top + 0.06 { light } else { (dark + light) * 0.45 })
        }
        Choice::Part(Kind::Roof | Kind::Ridge) => {
            let (d, _) = bar(p, Vec2::new(0.14, 0.78), Vec2::new(0.84, 0.22));
            if d < 0.09 { rows(tiles, p.x) } else { None }
        }
        Choice::WholeRoof => {
            let half = (p.y - 0.2) * 0.75;
            if inside(0.0, 1.0, 0.2, 0.8) && (p.x - 0.5).abs() < half { rows(tiles, p.y) } else { None }
        }
        Choice::House => {
            if inside(0.0, 1.0, 0.1, 0.48) && (p.x - 0.5).abs() < (p.y - 0.1) * 1.2 {
                return rows(tiles, p.y);
            }
            if inside(0.42, 0.6, 0.6, 0.9) {
                return Some(accent);
            }
            if inside(0.18, 0.82, 0.48, 0.9) { rows(light, p.y) } else { None }
        }
        Choice::Porch => {
            // The house further back, a railing in front of it.
            let q = Vec2::new(p.x, p.y + 0.06);
            if [0.1, 0.36, 0.64, 0.9].iter().any(|x| (p.x - x).abs() < 0.03 && inside(0.0, 1.0, 0.64, 0.9))
                || inside(0.07, 0.39, 0.64, 0.7)
                || inside(0.61, 0.93, 0.64, 0.7)
                || inside(0.04, 0.96, 0.88, 0.94)
            {
                return Some(dark);
            }
            choice_at(Choice::House, scheme, q)
        }
        Choice::Terrace | Choice::Storeys => {
            let two = choice == Choice::Storeys;
            let (top, body) = if two { (0.04, 0.3) } else { (0.3, 0.46) };
            if two && inside(0.0, 1.0, top, body) && (p.x - 0.5).abs() < (p.y - top) * 1.6 {
                return rows(tiles, p.y);
            }
            // Of the terrace, or of the balcony.
            let (y, x0, x1) = if two { (0.5, 0.06, 0.94) } else { (top, 0.1, 0.9) };
            let posts = inside(x0, x1, y, y + 0.14) && ((p.x - x0) / (x1 - x0) * 8.0).fract() < 0.22;
            if inside(x0, x1, y, y + 0.04) || inside(x0, x1, y + 0.13, y + 0.17) || posts {
                return Some(dark);
            }
            if inside(0.42, 0.58, 0.7, 0.93) {
                return Some(accent);
            }
            if two && [0.3, 0.62].iter().any(|x| inside(*x, x + 0.1, 0.36, 0.47)) {
                return Some(Vec3::new(0.7, 0.87, 0.95));
            }
            if inside(0.16, 0.84, body, 0.93) { rows(light, p.y) } else { None }
        }
        Choice::Lookout => {
            let teeth = inside(0.24, 0.76, 0.12, 0.26) && ((p.x - 0.24) / 0.52 * 5.0) as i32 % 2 == 0;
            if teeth || inside(0.24, 0.76, 0.24, 0.42) {
                return Some(light * (1.05 - (p.x - 0.5).abs()));
            }
            tower_at(SCHEMES[scheme], p).filter(|_| p.y > 0.42)
        }
        Choice::Castle => {
            for x in [0.16, 0.84] {
                let half = (p.x - x).abs();
                if (0.06..0.34).contains(&p.y) && half < (p.y - 0.06) * 0.5 {
                    return Some(tiles);
                }
                if half < 0.11 && inside(0.0, 1.0, 0.34, 0.92) {
                    let slit = half < 0.025 && inside(0.0, 1.0, 0.46, 0.56);
                    return Some(if slit { dark * 0.6 } else { light * (1.0 - half * 2.0) });
                }
            }
            if inside(0.4, 0.6, 0.66, 0.92) {
                return Some(accent);
            }
            let teeth = inside(0.27, 0.73, 0.4, 0.5) && ((p.x - 0.27) / 0.46 * 5.0) as i32 % 2 == 0;
            if teeth || inside(0.27, 0.73, 0.49, 0.92) { rows(light * 0.92, p.y) } else { None }
        }
        Choice::Part(kind) => round_at(kind, SCHEMES[scheme], p),
        Choice::Tower => tower_at(SCHEMES[scheme], p),
        Choice::Remove => [(0.22, 0.78), (0.78, 0.22)].into_iter().find_map(|(a, b)| {
            let (d, _) = bar(p, Vec2::new(a, 0.22), Vec2::new(b, 0.78));
            (d < 0.075).then_some(Vec3::new(0.9, 0.34, 0.26))
        }),
    }
}

/// Colours of the building row: boards, frames, doors, shingles.
type Scheme = [Vec3; 4];
const SCHEMES: [Scheme; 3] = [
    [LIGHT, DARK, Vec3::new(0.3, 0.6, 0.57), Vec3::new(0.68, 0.36, 0.26)],
    [
        Vec3::new(0.95, 0.93, 0.88),
        Vec3::new(0.6, 0.57, 0.62),
        Vec3::new(0.8, 0.38, 0.46),
        Vec3::new(0.3, 0.45, 0.78),
    ],
    [
        Vec3::new(0.44, 0.45, 0.5),
        Vec3::new(0.24, 0.24, 0.27),
        Vec3::new(0.62, 0.36, 0.2),
        Vec3::new(0.27, 0.33, 0.35),
    ],
];

fn round_at(kind: Kind, [light, dark, accent, tiles]: Scheme, p: Vec2) -> Option<Vec3> {
    let q = p - 0.5;
    // Upright boards on a round wall, darker to the sides.
    let across = q.x / 0.34;
    let staves = |y0: f32, y1: f32| {
        // Seen from slightly above: both ends are bent.
        let bow = 0.09 * (1.0 - across * across).max(0.0).sqrt();
        let inside = across.abs() < 1.0 && p.y > y0 + bow && p.y < y1 + bow;
        let seam = (across.clamp(-1.0, 1.0).asin() * 3.2 + 9.0).fract() < 0.14;
        inside.then_some(light * if seam { 0.65 } else { 1.05 - 0.35 * across.abs() })
    };
    let arch = |half: f32, y0: f32, y1: f32| p.y < y1 && p.y > y0 + q.x.abs() * 0.8 && q.x.abs() < half;
    match kind {
        Kind::RoundFloor => {
            let d = Vec2::new(q.x / 0.42, q.y / 0.26);
            let seam = (p.y * 14.0).fract() < 0.18;
            if d.length() < 1.0 {
                return Some(light * if seam { 0.65 } else { 1.0 });
            }
            (Vec2::new(q.x / 0.42, (q.y - 0.07) / 0.26).length() < 1.0).then_some(dark)
        }
        Kind::RoundWall => staves(0.06, 0.82),
        Kind::RoundWindow if arch(0.13, 0.32, 0.66) => {
            Some(if q.x.abs() < 0.02 { dark } else { Vec3::new(0.7, 0.87, 0.95) })
        }
        Kind::RoundDoor if arch(0.18, 0.36, 0.9) => Some(accent * if q.x.abs() < 0.015 { 0.6 } else { 1.0 }),
        Kind::RoundWindow | Kind::RoundDoor => staves(0.06, 0.82),
        Kind::Crenel => staves(if ((p.x - 0.1) * 5.0) as i32 % 2 == 0 { 0.25 } else { 0.42 }, 0.72),
        Kind::Spiral => (0..5).find_map(|i| {
            // Steps that turn around a post.
            let y = 0.82 - 0.16 * i as f32;
            let reach = 0.36 * (i as f32 * 1.1).cos();
            let (d, _) = bar(p, Vec2::new(0.5, y), Vec2::new(0.5 + reach, y));
            if d < 0.045 {
                return Some(light);
            }
            (q.x.abs() < 0.04 && q.y.abs() < 0.42).then_some(dark)
        }),
        Kind::Cone => tip_at(p, [0.06, 0.9], 0.4, tiles),
        Kind::Turret => tip_at(p, [0.04, 0.42], 0.24, tiles).or_else(|| {
            let slit = q.x.abs() < 0.035 && (0.52..0.68).contains(&p.y);
            let body = q.x.abs() < 0.18 && (0.42..0.78).contains(&p.y);
            let foot = (0.78..0.96).contains(&p.y) && q.x.abs() < (0.96 - p.y);
            (body || foot).then_some(if slit { dark * 0.5 } else { light * (1.0 - q.x.abs()) })
        }),
        _ => None,
    }
}

/// A pointed roof from its tip down.
fn tip_at(p: Vec2, [y0, y1]: [f32; 2], half: f32, tiles: Vec3) -> Option<Vec3> {
    let t = (p.y - y0) / (y1 - y0);
    let seam = (t * 6.0 + 0.4 * (p.x - 0.5).abs()).fract() < 0.16;
    let inside = (0.0..1.0).contains(&t) && (p.x - 0.5).abs() < half * t.powf(1.2);
    inside.then_some(tiles * if seam { 0.65 } else { 1.0 })
}

fn tower_at([light, dark, accent, tiles]: Scheme, p: Vec2) -> Option<Vec3> {
    let x = (p.x - 0.5).abs();
    if let Some(c) = tip_at(p, [0.03, 0.42], 0.3, tiles) {
        return Some(c);
    }
    match () {
        _ if x < 0.08 && p.y > 0.72 + x * 0.6 && p.y < 0.95 => Some(accent),
        _ if x < 0.05 && (0.5..0.62).contains(&p.y) => Some(dark),
        _ => (x < 0.2 && (0.42..0.95).contains(&p.y)).then_some(light * (1.05 - x)),
    }
}

/// Distance to a line piece, and the signed distance to its line (for shading).
fn bar(p: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
    (p.distance(a + ab * t), (p - a).perp_dot(ab.normalize()))
}

fn cube(block: Block, p: Vec2) -> Option<Vec3> {
    debug_assert!(!block.is_model(), "{block:?} needs a picture of its own");
    let base = Vec3::from(block.srgb().map(|c| c as f32 / 255.0));
    // Position on the visible face (0..1 each) and its brightness.
    let (a, b) = ((p.x - 0.5) / 0.84, (p.y - 0.29) / 0.42);
    let top = Vec2::new(a + b + 0.5, b - a + 0.5);
    let unit = |v: Vec2| v.cmpge(Vec2::ZERO).all() && v.cmple(Vec2::ONE).all();
    let (uv, light, face) = if unit(top) {
        (top, 1.12, 0)
    } else {
        let u = (p.x - 0.08) / 0.42;
        let (u, edge, light, face) =
            if u < 1.0 { (u, 0.29 + 0.21 * u, 0.84, 1) } else { (u - 1.0, 0.5 - 0.21 * (u - 1.0), 0.64, 2) };
        let uv = Vec2::new(u, (p.y - edge) / 0.42);
        if !unit(uv) {
            return None;
        }
        (uv, light, face)
    };
    let cell = (uv * 8.0).floor();
    let speck = hash2(block as u64 * 7 + face, cell.x as i32, cell.y as i32);
    let mut c = base * (0.88 + 0.24 * speck);
    match block {
        Block::Grass | Block::DryGrass if face > 0 && uv.y > 0.2 + 0.12 * speck => {
            c = Vec3::new(0.52, 0.37, 0.26) * (0.85 + 0.25 * speck);
        }
        Block::Ashlar | Block::Sunstone | Block::Mossstone => {
            let row = (uv.y * 3.0).floor();
            let across = uv.x * 1.5 + 0.5 * (row % 2.0);
            let joint = (uv.y * 3.0).fract() < 0.12 || across.fract() < 0.08;
            c = base
                * if joint { 0.66 } else { 0.94 + 0.1 * hash2(3, (across + 9.0 * row) as i32, face as i32) };
        }
        Block::Darkstone | Block::Redstone => {
            let edge = uv.min(1.0 - uv).min_element();
            c = base * if edge < 0.07 || (0.17..0.23).contains(&edge) { 0.72 } else { 1.0 };
        }
        Block::Nightstone | Block::Runestone => c = base,
        b if b.is_ore() => {
            let lumps = [(0.28, 0.28, 0.17), (0.72, 0.24, 0.12), (0.64, 0.64, 0.19), (0.24, 0.76, 0.13)];
            if lumps.into_iter().any(|(x, y, r)| uv.distance(Vec2::new(x, y)) < r) {
                c = Vec3::from(match b {
                    Block::Coal => [0.13, 0.13, 0.15],
                    Block::CopperOre => [0.85, 0.47, 0.28],
                    Block::IronOre => [0.82, 0.64, 0.5],
                    Block::SilverOre => [0.92, 0.94, 1.0],
                    Block::DiamondOre => [0.4, 0.92, 0.98],
                    _ => [0.74, 0.46, 1.0],
                }) * (0.85 + 0.3 * speck);
            }
        }
        Block::Planks if (uv.y * 4.0).fract() < 0.12 => c *= 0.65,
        Block::SilverWood | Block::CherryWood if face == 0 => {
            let ring = ((uv - 0.5).length() * 14.0) as i32 % 2;
            c = base * if ring == 0 { 1.05 } else { 0.88 };
        }
        Block::SilverWood if speck > 0.8 => c *= 0.6,
        Block::CherryWood if (uv.y * 8.0).fract() < 0.15 && speck > 0.3 => c *= 1.5,
        Block::Wood if face == 0 => {
            let ring = ((uv - 0.5).length() * 14.0) as i32 % 2;
            c = LIGHT * if ring == 0 { 1.0 } else { 0.82 };
        }
        _ => {}
    }
    Some(c * light)
}

fn bench(p: Vec2) -> Option<Vec3> {
    let inside = |x0: f32, x1: f32, y0: f32, y1: f32| (x0..x1).contains(&p.x) && (y0..y1).contains(&p.y);
    if inside(0.06, 0.94, 0.44, 0.56) {
        return Some(LIGHT * if (p.y - 0.5).abs() < 0.012 { 0.7 } else { 1.0 });
    }
    (inside(0.16, 0.28, 0.56, 0.8) || inside(0.72, 0.84, 0.56, 0.8)).then_some(WOOD)
}

/// Marla's board with a painted river and two labels.
fn board(p: Vec2) -> Option<Vec3> {
    let q = p - Vec2::splat(0.5);
    if q.x.abs() > 0.45 || q.y.abs() > 0.28 {
        return None;
    }
    if q.x.abs() > 0.4 || q.y.abs() > 0.23 {
        return Some(DARK);
    }
    let label = |x: f32, y: f32| (q - Vec2::new(x, y)).abs().max_element() < 0.075;
    Some(match () {
        _ if ball(p, Vec2::new(0.28, 0.33), 0.03, RED).is_some() => RED,
        _ if label(-0.22, -0.1) || label(0.2, 0.12) => Vec3::new(0.93, 0.87, 0.7),
        _ if (q.y - 0.05 * (q.x * 12.0).sin()).abs() < 0.03 => Vec3::new(0.28, 0.5, 0.62),
        _ => LIGHT,
    })
}

fn workbench(p: Vec2) -> Option<Vec3> {
    let rounded =
        |centre: Vec2, half: Vec2, r: f32| ((p - centre).abs() - half + r).max(Vec2::ZERO).length() < r;
    if rounded(Vec2::new(0.5, 0.33), Vec2::new(0.44, 0.075), 0.05) {
        return Some(LIGHT * (1.25 - p.y));
    }
    let foot = 0.03 * ((p.y - 0.4) * 16.0).sin().abs();
    for x in [0.18, 0.82] {
        if (p.x - x).abs() < 0.045 + foot && (0.38..0.88).contains(&p.y) {
            return Some(WOOD * (1.1 - (p.x - x) * 5.0));
        }
    }
    let arch = 0.5 - 0.1 * ((p.x - 0.18) / 0.64 * std::f32::consts::PI).sin();
    ((0.18..0.82).contains(&p.x) && ((p.y - arch - 0.05).abs() < 0.03 || (p.y - 0.73).abs() < 0.03))
        .then_some(DARK)
}

/// A ball lit from the upper left.
fn ball(p: Vec2, centre: Vec2, r: f32, color: Vec3) -> Option<Vec3> {
    let d = (p - centre) / r;
    let shine = (1.0 - (d + 0.4).length()).max(0.0) * 0.5;
    (d.length() < 1.0).then(|| color * (1.05 - 0.35 * d.dot(Vec2::splat(0.7))) + shine)
}

fn bush(p: Vec2) -> Option<Vec3> {
    [(0.3, 0.5), (0.6, 0.3), (0.72, 0.6), (0.45, 0.7), (0.5, 0.48)]
        .into_iter()
        .find_map(|(x, y)| ball(p, Vec2::new(x, y), 0.055, BERRY))
        .or_else(|| {
            [(0.5, 0.42, 0.26), (0.28, 0.62, 0.21), (0.72, 0.62, 0.21), (0.5, 0.7, 0.2)]
                .into_iter()
                .find_map(|(x, y, r)| ball(p, Vec2::new(x, y), r, LEAF))
        })
}

fn mushroom(p: Vec2) -> Option<Vec3> {
    let cap = (p - Vec2::new(0.5, 0.5)) / Vec2::new(0.36, 0.34);
    if cap.length() < 1.0 && cap.y < 0.0 {
        return Some(Vec3::new(0.45, 0.95, 0.88) * (1.0 + 0.25 * cap.y + 0.1));
    }
    ((p.x - 0.5).abs() < 0.08 && (0.5..0.88).contains(&p.y)).then_some(Vec3::new(0.86, 0.87, 0.78))
}

fn emberflower(p: Vec2) -> Option<Vec3> {
    let q = p - Vec2::new(0.5, 0.52);
    // Three petals side by side, the middle one in front.
    for (lean, light) in [(0.0, 1.0), (-0.45, 0.8), (0.45, 0.8)] {
        let up = -q.y / 0.42;
        let x = (q.x - lean * 0.6 * up * 0.5).abs();
        if (0.0..1.0).contains(&up) && x < 0.16 * (up * std::f32::consts::PI).sin().powf(0.6) {
            return Some(Vec3::new(1.0, 0.35 + 0.5 * (1.0 - up), 0.1) * light);
        }
    }
    let leaf = |side: f32| (p - Vec2::new(0.5 + side * 0.13, 0.76)).length() < 0.1 && p.y > 0.74;
    let green = q.x.abs() < 0.03 && (0.5..0.95).contains(&p.y) || leaf(1.0) || leaf(-1.0);
    green.then_some(LEAF)
}

fn sky_tree(p: Vec2) -> Option<Vec3> {
    let stars = [(0.3, 0.72), (0.5, 0.64), (0.71, 0.74), (0.2, 0.58), (0.8, 0.57)];
    if stars.iter().any(|&s| p.distance(s.into()) < 0.035) {
        return Some(Vec3::new(1.0, 0.95, 0.75));
    }
    [(0.5, 0.26, 0.2), (0.28, 0.4, 0.18), (0.72, 0.4, 0.18), (0.5, 0.44, 0.18)]
        .into_iter()
        .find_map(|(x, y, r)| ball(p, Vec2::new(x, y), r, Vec3::new(0.24, 0.45, 0.88)))
        .or_else(|| {
            let threads = stars.iter().any(|s| (p.x - s.0).abs() < 0.012 && (0.4..s.1).contains(&p.y));
            let trunk = (p.x - 0.5).abs() < 0.05 + 0.6 * (p.y - 0.75).max(0.0) && (0.5..0.92).contains(&p.y);
            match () {
                _ if threads => Some(Vec3::new(0.45, 0.75, 1.0)),
                _ if trunk => Some(Vec3::new(0.3, 0.28, 0.5)),
                _ => None,
            }
        })
}

fn lavender(p: Vec2) -> Option<Vec3> {
    [-0.24, 0.0, 0.24].into_iter().find_map(|lean: f32| {
        let foot = Vec2::new(0.5 + lean * 0.3, 0.92);
        let tip = Vec2::new(0.5 + lean, 0.12 + lean.abs() * 0.5);
        let (d, _) = bar(p, foot, tip);
        let up = (0.92 - p.y) / (0.92 - tip.y);
        // Small flowers in tiers.
        let tier = 0.055 + 0.02 * (up * 40.0).sin();
        if up > 0.45 && d < tier {
            return Some(Vec3::new(0.6, 0.42, 0.88) * (0.8 + 0.4 * up));
        }
        (d < 0.018).then_some(LEAF)
    })
}

fn fern(p: Vec2) -> Option<Vec3> {
    [-1.0, 0.0, 1.0].into_iter().find_map(|side: f32| {
        let (foot, tip) = (Vec2::new(0.5, 0.92), Vec2::new(0.5 + side * 0.36, 0.14 + side.abs() * 0.2));
        let (d, _) = bar(p, foot, tip);
        let up = (p - foot).dot(tip - foot) / foot.distance_squared(tip);
        let leaflets = 0.13 * (1.0 - up) * (0.55 + 0.45 * (up * 45.0).sin().signum());
        (up > 0.0 && d < 0.015 + leaflets).then(|| LEAF * (0.8 + 0.45 * up))
    })
}

fn crystal(block: Block, p: Vec2) -> Option<Vec3> {
    let base = Vec3::from(block.srgb().map(|c| c as f32 / 255.0));
    let spires =
        [((0.48, 0.9), (0.52, 0.08), 0.13), ((0.4, 0.9), (0.2, 0.4), 0.09), ((0.6, 0.9), (0.82, 0.46), 0.08)];
    spires.into_iter().find_map(|(a, b, wide)| {
        let (a, b) = (Vec2::from(a), Vec2::from(b));
        let (d, side) = bar(p, a, b);
        let up = (p - a).dot(b - a) / a.distance_squared(b);
        let light = if side > 0.0 { 1.12 } else { 0.8 };
        ((0.0..1.0).contains(&up) && d < wide * ((1.0 - up) * 4.0).min(1.0)).then(|| base * light)
    })
}

fn skyflower(p: Vec2) -> Option<Vec3> {
    let q = p - Vec2::new(0.5, 0.38);
    if q.length() < 0.08 {
        return Some(Vec3::new(1.0, 0.75, 0.2));
    }
    if q.length() < 0.17 + 0.1 * (q.y.atan2(q.x) * 6.0).cos() {
        return Some(Vec3::new(0.97, 0.65, 0.8));
    }
    ((p.x - 0.5).abs() < 0.025 && (0.5..0.92).contains(&p.y)).then_some(LEAF)
}

/// A flame above this point, this high.
fn flame(p: Vec2, foot: Vec2, height: f32) -> Option<Vec3> {
    let up = (foot.y - p.y) / height;
    let half = 0.38 * height * (up.clamp(0.0, 1.0) * std::f32::consts::PI).sin().powf(0.7) * (1.3 - 0.7 * up);
    let x = (p.x - foot.x).abs();
    ((0.0..1.0).contains(&up) && x < half)
        .then(|| Vec3::new(1.0, 0.5, 0.12).lerp(Vec3::new(1.0, 0.92, 0.5), 1.0 - x / half))
}

fn campfire(p: Vec2) -> Option<Vec3> {
    let log = |a: [f32; 2], b: [f32; 2]| {
        let (d, side) = bar(p, a.into(), b.into());
        // Cut ends are lighter.
        let end = p.distance(a.into()) < 0.055;
        (d < 0.065).then(|| if end { WOOD * 1.5 } else { WOOD * (0.95 + side * 6.0) })
    };
    log([0.14, 0.86], [0.76, 0.66])
        .or_else(|| log([0.86, 0.86], [0.24, 0.66]))
        .or_else(|| flame(p, Vec2::new(0.5, 0.76), 0.68))
        .or_else(|| flame(p, Vec2::new(0.31, 0.74), 0.42))
        .or_else(|| flame(p, Vec2::new(0.69, 0.74), 0.46))
}

fn oven(p: Vec2) -> Option<Vec3> {
    let mouth =
        p.distance(Vec2::new(0.5, 0.56)) < 0.13 || (p.x - 0.5).abs() < 0.13 && (0.56..0.62).contains(&p.y);
    if mouth {
        return flame(p, Vec2::new(0.5, 0.62), 0.2).or(Some(Vec3::new(0.2, 0.12, 0.1)));
    }
    let clay = Vec3::new(0.84, 0.55, 0.35) * (1.15 - 0.5 * (p.x - 0.3).abs());
    let dome = ((p.x - 0.5) / 0.36).hypot((p.y - 0.62) / 0.4) < 1.0 && p.y < 0.62;
    if dome || (p.x - 0.62).abs() < 0.06 && (0.12..0.4).contains(&p.y) {
        return Some(clay);
    }
    let foot = (p.x - 0.5).abs() < 0.42 && (0.62..0.9).contains(&p.y);
    let row = ((p.y - 0.62) / 0.093) as i32;
    let joint = ((p.y - 0.62) % 0.093) < 0.014 || ((p.x + 0.07 * (row % 2) as f32) % 0.21) < 0.014;
    foot.then(|| Vec3::new(0.7, 0.64, 0.56) * if joint { 0.6 } else { 1.0 })
}

/// A haunch on its bone.
fn meat(p: Vec2, size: f32, color: [f32; 3]) -> Option<Vec3> {
    let p = (p - 0.5) / size + 0.5;
    let bone = Vec3::new(0.95, 0.91, 0.8);
    let knob = |x, y| ball(p, Vec2::new(x, y), 0.07, bone);
    ball(p, Vec2::new(0.4, 0.58), 0.29, color.into())
        .or_else(|| (bar(p, Vec2::new(0.5, 0.48), Vec2::new(0.66, 0.32)).0 < 0.12).then(|| color.into()))
        .or_else(|| knob(0.86, 0.2))
        .or_else(|| knob(0.78, 0.11))
        .or_else(|| (bar(p, Vec2::new(0.6, 0.38), Vec2::new(0.82, 0.16)).0 < 0.045).then_some(bone))
}

fn knife(p: Vec2) -> Option<Vec3> {
    let (a, b) = (Vec2::new(0.42, 0.58), Vec2::new(0.84, 0.14));
    let (d, side) = bar(p, a, b);
    let along = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    if d < 0.085 * (1.0 - along.powi(3)) {
        return Some(if side > 0.01 { Vec3::splat(0.86) } else { Vec3::new(0.56, 0.58, 0.62) });
    }
    if bar(p, Vec2::new(0.33, 0.5), Vec2::new(0.5, 0.67)).0 < 0.035 {
        return Some(Vec3::new(0.4, 0.42, 0.46));
    }
    let (d, side) = bar(p, Vec2::new(0.16, 0.86), Vec2::new(0.4, 0.6));
    (d < 0.055).then(|| DARK * (1.0 + side * 6.0))
}

fn grill(p: Vec2) -> Option<Vec3> {
    let iron = Vec3::new(0.38, 0.39, 0.42);
    let post = |x: f32| (p.x - x).abs() < 0.03 && (0.22..0.9).contains(&p.y);
    ball(p, Vec2::new(0.48, 0.34), 0.17, Vec3::new(0.63, 0.31, 0.14))
        .or_else(|| ball(p, Vec2::new(0.84, 0.34), 0.085, Vec3::new(0.72, 0.56, 0.26)))
        .or_else(|| {
            (post(0.14) || post(0.84) || bar(p, Vec2::new(0.06, 0.34), Vec2::new(0.9, 0.34)).0 < 0.022)
                .then_some(iron)
        })
        .or_else(|| {
            [0.3, 0.48, 0.66].into_iter().find_map(|x| ball(p, Vec2::new(x, 0.87), 0.085, Vec3::splat(0.5)))
        })
        .or_else(|| flame(p, Vec2::new(0.48, 0.86), 0.34))
}

fn torch(p: Vec2) -> Option<Vec3> {
    if let Some(fire) = flame(p, Vec2::new(0.5, 0.42), 0.34) {
        return Some(fire);
    }
    let x = (p.x - 0.5).abs();
    if x < 0.075 && (0.38..0.5).contains(&p.y) {
        return Some(DARK);
    }
    (x < 0.045 && (0.5..0.92).contains(&p.y)).then(|| WOOD * (1.1 - (p.x - 0.5) * 6.0))
}

fn bed(p: Vec2) -> Option<Vec3> {
    let within = |x0: f32, x1: f32, y0: f32, y1: f32| (x0..x1).contains(&p.x) && (y0..y1).contains(&p.y);
    if within(0.06, 0.14, 0.26, 0.84) || within(0.86, 0.94, 0.42, 0.84) {
        return Some(DARK);
    }
    if within(0.14, 0.86, 0.66, 0.76) {
        return Some(WOOD);
    }
    if ((p - Vec2::new(0.26, 0.48)) / Vec2::new(0.12, 0.07)).length() < 1.0 {
        return Some(Vec3::new(0.97, 0.96, 0.92));
    }
    let top = 0.5 - 0.04 * ((p.x - 0.4) / 0.46 * std::f32::consts::PI).sin().max(0.0);
    if within(0.38, 0.86, top, 0.68) {
        return Some(Vec3::new(0.72, 0.22, 0.18) * if p.x < 0.44 { 1.4 } else { 1.1 - 0.3 * (p.y - top) });
    }
    within(0.14, 0.86, 0.53, 0.66).then_some(Vec3::new(0.9, 0.87, 0.78))
}

fn boat(p: Vec2) -> Option<Vec3> {
    let x = (p.x - 0.5) / 0.44;
    let rim = 0.5 - 0.13 * x.abs().powf(2.5);
    let keel = 0.5 + 0.3 * (1.0 - x.abs().powf(2.6)).max(0.0).sqrt();
    if x.abs() < 1.0 && (p.y - rim).abs() < 0.03 {
        return Some(DARK);
    }
    if x.abs() < 1.0 && p.y > rim && p.y < keel {
        let strake = ((p.y - rim) / (keel - rim) * 3.0).fract();
        return Some(WOOD * if strake < 0.12 { 0.7 } else { 1.15 - 0.35 * (p.y - rim) });
    }
    let (oar, _) = bar(p, Vec2::new(0.42, 0.36), Vec2::new(0.7, 0.9));
    let (blade, _) = bar(p, Vec2::new(0.66, 0.82), Vec2::new(0.7, 0.9));
    (oar < 0.018 || blade < 0.045).then_some(LIGHT)
}

fn shield(stuff: Stuff, p: Vec2) -> Option<Vec3> {
    let q = p - 0.5;
    let r = q.length();
    let metal = stuff.shine().map_or(DARK, Vec3::from);
    let light = 1.0 - (q.x + q.y) * 0.6;
    if r > 0.4 {
        return None;
    }
    if r > 0.34 || r < 0.1 || (q.x.abs() - 0.16).abs() < 0.022 {
        return Some(metal * (light + if r < 0.1 { 0.15 } else { 0.0 }));
    }
    // Boards.
    let gap = ((q.x + 0.5) * 9.0).fract() < 0.1;
    Some(WOOD * light * if gap { 0.7 } else { 1.15 })
}

fn tool_at(tool: Tool, stuff: Stuff, p: Vec2) -> Option<Vec3> {
    let (low, high) = (Vec2::new(0.2, 0.86), Vec2::new(0.68, 0.3));
    let ahead = (high - low).normalize();
    // Along the handle from its top, and across it.
    let s = (p - high).dot(ahead);
    let t = (p - high).dot(ahead.perp());
    let metal = match stuff {
        Stuff::Wood => LIGHT,
        Stuff::Stone => Vec3::new(0.62, 0.64, 0.67),
        Stuff::Granite => Vec3::new(0.68, 0.47, 0.4),
        metal => metal.shine().unwrap_or_default().into(),
    };
    let head = match tool {
        Tool::Sword => {
            // The handle ends at the guard, the blade goes on to the tip.
            let s = s + 0.46;
            let half = 0.055 * (1.0 - (s / 0.62).powf(5.0));
            if (-0.03..0.03).contains(&s) && t.abs() < 0.14 {
                return Some(DARK);
            }
            if s < 0.0 {
                return ((-0.2..0.0).contains(&s) && t.abs() < 0.036).then(|| WOOD * (1.0 + t * 7.0));
            }
            if t.abs() >= half {
                return None;
            }
            Some(if t > 0.0 { 1.15 } else { 0.85 })
        }
        Tool::Pickaxe => {
            // An arc across the handle that gets thinner to its tips.
            let from = p - (high - ahead * 0.36);
            let angle = from.dot(ahead.perp()).atan2(from.dot(ahead));
            let half = 0.055 * (1.0 - (angle / 0.95).abs().powf(1.8)).max(0.0);
            ((from.length() - 0.38).abs() < half).then(|| 1.0 - (from.length() - 0.38) * 5.0)
        }
        Tool::Axe => {
            let out = -t / 0.3;
            let half = 0.08 + 0.13 * out.max(0.0).powf(1.6);
            ((-0.12..1.0 - 0.1 * (s / half).powi(2)).contains(&out) && s.abs() < half)
                .then_some(0.85 + 0.35 * out)
        }
        Tool::Shovel => {
            let d = Vec2::new(t / 0.13, (s - 0.08) / 0.19);
            (d.x.abs().powf(2.6) + d.y.abs().powf(2.6) < 1.0).then_some(1.05 - t * 2.0)
        }
    };
    if let Some(light) = head {
        return Some(metal * light);
    }
    let (d, side) = bar(p, low, high);
    (d < 0.036).then(|| WOOD * (1.0 + side * 7.0))
}
