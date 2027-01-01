//! Korbin Moos, who lives alone under a tree in the woods of home and brings rake, grain, carrots and bread: "Lass es wachsen"
//! (user decision 2027-01-01). His house, the last wild grain and the last carrots are `Site`s; signs at wild apple trees lead to him.

use std::sync::Mutex;

use crate::generate::{Generator, Tree};
use crate::ruins::Site;
use crate::story::{Deed, SIDES};
use crate::{Block, Inventory, Item, Story, World};

/// On the signs, from the start towards his house.
pub const SIGNS: [&str; 3] = [
    "Das ist Gerda. Höchstens drei Äpfel. Sie zählt mit.",
    "Das ist Ottokar. Er ist schüchtern. Bitte nicht starren.",
    "Hier wohnt niemand. Schon gar nicht hinter dem nächsten Hügel, unter dem großen Baum.",
];
/// Through the closed door, and what he asks for after that.
pub const DOOR: &str = "Nicht da! ... Immer noch nicht da! ... Du hast von Gerda gegessen, oder? Ich rieche das. Wer einen Apfel nimmt, pflanzt \
                        einen Baum. So ist das hier. Apfellaub gibt Setzlinge. Pflanz einen und lass ihn über Nacht in Ruhe. In RUHE. Dann \
                        reden wir. Vielleicht.";
pub const GRAIN_ASKED: &str = "Ein Acker ohne Korn ist nur eine beleidigte Wiese. Die letzten wilden Ähren stehen in Welt +1, in einer Steppe. Ich \
                               war seit Jahren nicht dort. Zu viele Leute. Zwei. Bring mir eine Handvoll, dann zeige ich dir, wie man \
                               sie sät.";
pub const CARROTS_ASKED: &str = "Karotten gibt es noch in Welt +3, aber die Hasen verraten nicht, wo. Hasen verraten nie etwas. Darum mag ich sie. \
                                 Geh langsam hinter ihnen her, dann zeigen sie es dir trotzdem. Lass ihnen welche übrig.";
pub const BREAD_ASKED: &str = "Drei Ähren, ein Ofen, ein Brot. Das konnte ich einmal. In meinem Ofen wohnt jetzt ein Vogel, und der war zuerst da. \
                               Aber es gibt einen Tüftler, Bolko. Ich höre ihn bis hierher hämmern. Lass dir von ihm einen Ofen \
                               aufzeichnen, back ein Brot und bring es mir. Ich möchte nur daran riechen.";
/// A handful of it.
const GRAIN: (Item, u32) = (Item::Block(Block::Wheat), 3);

/// His next words, and the deed that goes with them. He only takes the bread.
pub fn talk(story: &Story, bag: &mut Inventory, turn: usize) -> (&'static str, Option<Deed>) {
    let deed = match () {
        _ if !story.has(Deed::Rake) => story.has(Deed::Grown).then_some(Deed::Rake).ok_or(DOOR),
        _ if !story.has(Deed::Grain) => {
            (bag.count(GRAIN.0) >= GRAIN.1).then_some(Deed::Grain).ok_or(GRAIN_ASKED)
        }
        _ if !story.has(Deed::Carrots) => {
            (bag.count(Item::Carrot) > 0).then_some(Deed::Carrots).ok_or(CARROTS_ASKED)
        }
        _ if !story.has(Deed::Bread) => {
            (bag.count(Item::Bread) > 0).then_some(Deed::Bread).ok_or(BREAD_ASKED)
        }
        _ => {
            let lines = crate::residents::Who::Korbin.person().talk[1];
            Err(lines[turn % lines.len()])
        }
    };
    match deed {
        Ok(deed) => {
            if deed == Deed::Bread {
                bag.remove(Item::Bread, 1);
            }
            (SIDES.iter().find(|s| (s.goal)(deed)).map_or("", |s| s.said), Some(deed))
        }
        Err(words) => (words, None),
    }
}

/// Where his feet are: at the door (nobody sees him while it is closed), and in front of it once it is open.
pub fn stands(seed: u64, open: bool) -> [f32; 3] {
    let at = Site::Den.place(seed);
    if open { front(at) } else { [at[0] as f32 + 0.5, at[1] as f32 + 1.0, at[2] as f32 - 0.7] }
}

/// In front of the door of a house here.
pub(crate) fn front(at: [i32; 3]) -> [f32; 3] {
    let [x, y, z] = at.map(|v| v as f32);
    [x + 0.5, y + 1.0, z - 1.5]
}

/// Half the axes of his house from its middle, a little smaller than it is drawn (`korbin_hut`).
const MOUND: [f32; 3] = [2.3, 1.9, 2.0];

impl World {
    /// Whether this cell is inside his house, its doorway or the trunk above.
    pub fn is_den(&self, [x, y, z]: [i32; 3]) -> bool {
        self.ruins.iter().filter(|r| matches!(r.site, Site::Den | Site::Burrow)).any(|r| {
            let [dx, dy, dz] = [x - r.at[0], y - r.at[1] - 1, z - r.at[2]];
            let [mx, my, mz] = [dx as f32, dy as f32 + 0.5, dz as f32 - 1.0].map(|v| v.abs());
            let mound = (mx / MOUND[0]).powi(2) + (my / MOUND[1]).powi(2) + (mz / MOUND[2]).powi(2) < 1.0;
            let door = dx == 0 && dz == -1 && dy < 2;
            dy >= 0 && (mound || door || dx == 0 && dz == 1 && dy < 5)
        })
    }
}

/// The free cells where the signs stand, next to the apple trees.
pub fn signs(seed: u64) -> [[i32; 3]; 3] {
    // Looking for them takes a moment, and the log book asks often.
    static FOUND: Mutex<Vec<(u64, [[i32; 3]; 3])>> = Mutex::new(Vec::new());
    let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, places)) = found.iter().find(|f| f.0 == seed) {
        return *places;
    }
    let g = Generator::new(seed, 0);
    let [sx, sz] = g.start();
    let [dx, _, dz] = Site::Den.place(seed);
    let mut trees: Vec<[i32; 3]> = Vec::new();
    for near in [[sx, sz], [(sx + dx) / 2, (sz + dz) / 2], [dx, dz]] {
        let tree = apple_tree(&g, near, &trees);
        trees.push(tree);
    }
    let places = [0, 1, 2].map(|i| {
        // On the side where the player comes from, outside the crown.
        let [x, _, z] = trees[i];
        let from = if i == 0 { [sx, sz] } else { [trees[i - 1][0], trees[i - 1][2]] };
        let way = [from[0] - x, from[1] - z].map(|v| v as f32);
        let far = way[0].hypot(way[1]).max(1.0);
        let at = |turn: f32, away: f32| {
            let (s, c) = turn.sin_cos();
            let [wx, wz] = way.map(|v| v / far * away);
            [x + (wx * c - wz * s).round() as i32, z + (wx * s + wz * c).round() as i32]
        };
        let free = |&[x, z]: &[i32; 2]| {
            let y = g.height(x, z) + 1;
            y > 0 && (0..2).all(|up| g.block(x, y + up, z) == Block::Air)
        };
        let mut around = [3.6, 5.0, 7.0]
            .into_iter()
            .flat_map(|away| [0.0, 0.8, -0.8, 1.6, -1.6, 2.4, -2.4, 3.1].map(|turn| at(turn, away)));
        let [x, z] = around.find(free).unwrap_or(at(0.0, 3.6));
        [x, g.height(x, z).max(-1) + 1, z]
    });
    found.push((seed, places));
    places
}

/// The foot of the closest wild apple tree that is none of the others.
fn apple_tree(g: &Generator, [x, z]: [i32; 2], others: &[[i32; 3]]) -> [i32; 3] {
    let far = |t: &[i32; 3]| (t[0] - x).pow(2) + (t[2] - z).pow(2);
    let near = |t: &[i32; 3]| others.iter().any(|o| (o[0] - t[0]).pow(2) + (o[2] - t[2]).pow(2) < 400);
    // Not in the clearing around his house.
    let [dx, _, dz] = Site::Den.place(g.seed);
    // Nor beside Knut's ship.
    let [kx, _, kz] = Site::Keel.place(g.seed);
    let taken = |t: &[i32; 3]| {
        near(t) || [[dx, dz], [kx, kz]].iter().any(|o| (t[0] - o[0]).pow(2) + (t[2] - o[1]).pow(2) < 400)
    };
    for r in [48, 96, 192, 384, 768] {
        let trees = g.trees([x - r, x + r], [z - r, z + r]).into_iter().filter(Tree::bears).map(|t| t.foot);
        // The corners of the square do not count: something closer may be outside.
        if let Some(tree) = trees.filter(|t| !taken(t) && far(t) <= r * r).min_by_key(far) {
            return tree;
        }
    }
    [x, g.height(x, z) + 1, z]
}

/// Where the hares graze that know the way to the last carrots: a walk away from them, over open ground.
pub fn hares(seed: u64) -> [i32; 3] {
    static FOUND: Mutex<Vec<(u64, [i32; 3])>> = Mutex::new(Vec::new());
    let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, place)) = found.iter().find(|f| f.0 == seed) {
        return *place;
    }
    let [x, y, z] = Site::Carrots.place(seed);
    let g = Generator::new(seed, Site::Carrots.world());
    // The gentlest of sixteen ways; water on it is as bad as a cliff.
    let steep = |i: i32| {
        let (s, c) = (i as f32 * std::f32::consts::TAU / 16.0).sin_cos();
        let way: Vec<i32> = (0..=42)
            .map(|d| g.height(x + (s * d as f32) as i32, z + (c * d as f32) as i32))
            .map(|h| if h < 1 { -99 } else { h })
            .collect();
        way.windows(2).map(|h| (h[1] - h[0]).abs()).map(|d| d * d).sum::<i32>()
    };
    let (s, c) =
        ((0..16).min_by_key(|i| steep(*i)).unwrap_or(0) as f32 * std::f32::consts::TAU / 16.0).sin_cos();
    let [hx, hz] = [x + (s * 42.0) as i32, z + (c * 42.0) as i32];
    let place = [hx, g.height(hx, hz).max(y.min(0)) + 1, hz];
    found.push((seed, place));
    place
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story::Goal;

    #[test]
    fn signs_lead_from_the_start_to_his_house() {
        for seed in [731, 1234, 7, 99] {
            let g = Generator::new(seed, 0);
            let [sx, sz] = g.start();
            let [dx, dy, dz] = Site::Den.place(seed);
            let far = |[x, _, z]: [i32; 3]| ((x - dx) as f32).hypot((z - dz) as f32);
            let signs = signs(seed);
            println!(
                "seed {seed}: start {sx} {sz}, signs {signs:?}, den {dx} {dy} {dz}, hares {:?}",
                hares(seed)
            );
            assert!(far(signs[0]) > far(signs[2]) && far(signs[2]) < 250.0, "seed {seed}: {signs:?}");
            for [x, y, z] in signs {
                assert!(
                    g.block(x, y - 1, z).is_solid() && g.block(x, y, z) == Block::Air,
                    "seed {seed}: {x} {y} {z}"
                );
                let trunk = |a: i32| {
                    let (dx, dz) = (a % 17 - 8, a / 17 - 8);
                    g.trees([x + dx, x + dx], [z + dz, z + dz])
                        .iter()
                        .any(|t| t.bears() && t.foot[0] == x + dx)
                };
                assert!((0..289).any(trunk), "seed {seed}: no apple tree at {x} {z}");
            }
        }
    }

    #[test]
    fn his_house_stops_the_player_and_what_he_wants_grows() {
        let mut w = World::new(Generator::new(731, 0));
        for (site, block, least) in [(Site::Grain, Block::Wheat, 12), (Site::Carrots, Block::Carrots, 5)] {
            w.enter(site.world());
            let [x, y, z] = site.place(731);
            let (pos, _) = World::split(x, y, z);
            (0..9).for_each(|i| w.load([pos.x + i % 3 - 1, pos.z + i / 3 - 1]));
            let all = (0..289).map(|i| [x + i % 17 - 8, y + 1, z + i / 17 - 8]);
            let grown = all.filter(|&[x, y, z]| w.block(x, y, z) == Some(block)).count();
            assert!(grown >= least, "{site:?}: {grown}");
        }
        w.enter(0);
        let [x, y, z] = Site::Den.place(731);
        assert!(
            w.is_den([x, y + 1, z + 1])
                && w.is_den([x - 2, y + 1, z + 1])
                && w.is_den([x, y + 2, z - 1])
                && !w.is_den([x, y, z])
        );
        assert!(!w.is_den([x, y + 1, z - 2]) && !w.is_den([x + 3, y + 1, z]));
    }

    #[test]
    fn he_wants_one_thing_after_the_other() {
        let g = Generator::new(731, 0);
        let (mut s, mut bag) = (Story::after(6), Inventory::default());
        s.sides = 0;
        let open = |s: &Story| {
            let all = s.quests(&g).into_iter().filter(|q| !q.done);
            all.filter(|q| matches!(q.goal, Goal::Signs | Goal::Garden(_)))
                .map(|q| (q.goal, q.world))
                .collect::<Vec<_>>()
        };
        assert_eq!(open(&s), []);
        s.signs = 1;
        assert_eq!(open(&s), [(Goal::Signs, 0)]);
        assert_eq!(talk(&s, &mut bag, 0), (DOOR, None));
        s.met |= crate::residents::Who::Korbin.bit();
        assert_eq!(open(&s), [(Goal::Garden(0), 0)]);
        let next = |s: &mut Story, bag: &mut Inventory, deed: Deed| {
            let (words, done) = talk(s, bag, 0);
            assert!(done == Some(deed) && words.len() > 40, "{deed:?}: {words}");
            assert_eq!(s.side_deed(deed).len(), 1);
        };
        s.side_deed(Deed::Grown);
        next(&mut s, &mut bag, Deed::Rake);
        assert_eq!((open(&s), talk(&s, &mut bag, 0)), (vec![(Goal::Garden(1), 1)], (GRAIN_ASKED, None)));
        bag.add(GRAIN.0, 3);
        next(&mut s, &mut bag, Deed::Grain);
        assert_eq!((open(&s), talk(&s, &mut bag, 0)), (vec![(Goal::Garden(2), 3)], (CARROTS_ASKED, None)));
        assert!(!s.wants_oven());
        bag.add(Item::Carrot, 1);
        next(&mut s, &mut bag, Deed::Carrots);
        assert_eq!((open(&s), talk(&s, &mut bag, 0)), (vec![(Goal::Garden(3), 0)], (BREAD_ASKED, None)));
        assert!(s.wants_oven() && s.side_deed(Deed::Oven).len() == 1 && !s.wants_oven());
        assert_eq!(open(&s), [(Goal::Garden(4), 0)]);
        bag.add(Item::Bread, 2);
        next(&mut s, &mut bag, Deed::Bread);
        assert_eq!((bag.count(Item::Bread), bag.count(GRAIN.0)), (1, 3), "he only takes the bread");
        assert_eq!(open(&s), [(Goal::Garden(5), 0)]);
        s.side_deed(Deed::Feast);
        assert_eq!(open(&s), []);
        assert!((0..6).all(|n| Goal::from_id(&Goal::Garden(n).id()) == Some(Goal::Garden(n))));
    }
}
