//! Knut Ballast, who lines the chest of the boat so that the river no longer notices what is in it (user decision 2027-01-01): above
//! a retired smuggler in his upturned ship on the bank of home, below a pirate who cannot give anything away, on his ship full of loot.

use std::sync::{LazyLock, Mutex};

use crate::generate::Generator;
use crate::parts::Aabb;
use crate::residents::Who;
use crate::ruins::Site;
use crate::story::{house_place, nearest};
use crate::{Block, Inventory, Item, Story, World};

pub const HELLO: [&str; 2] = [
    "Komm näher, aber unauffällig. Knut Ballast, Schmuggler im Ruhestand. Vierzig Jahre lang habe ich Sachen über den Fluss \
     geschmuggelt. Dann hat mir jemand gesagt, dass nichts davon verboten war.",
    "Halt. Nichts anfassen. Viertausendzweihundertelf Teile, und alle gehören mir. Knut Ballast, Pirat. Das Schiff fährt nicht mehr. \
     Es ist zu voll. Ich könnte etwas abwerfen. ... Nein.",
];

/// What the chest is lined with. `Story::linings` has one bit for each.
pub struct Lining {
    pub who: Who,
    /// Any of the items counts.
    needs: &'static [(&'static [Item], u32)],
    pub asked: &'static str,
    pub done: &'static str,
    /// What the chest takes then.
    pub takes: &'static str,
    /// In the log book, and what is added as long as the light of the boat does not reach this world.
    pub title: &'static str,
    pub text: &'static str,
    pub far: (i32, &'static str),
}

pub const STONE: u32 = 1;
pub const METAL: u32 = 2;
pub const TREASURE: u32 = 4;
pub const LOOT: u32 = 8;
pub const TOOLS: u32 = 16;

pub const LININGS: [Lining; 5] = [
    Lining {
        who: Who::Smuggler,
        needs: &[(&[Item::Block(Block::CherryWood)], 8)],
        asked: "Deine Bootstruhe ist ehrlich. Das ist ihr Fehler. Der Fluss merkt sofort, wenn Stein darin liegt. Aber Kirschholz riecht \
                so gut, da passt er nicht auf. Bring mir 8 Kirschholz aus Welt +2, dann verkleide ich dir die Truhe.",
        done: "Riechst du das? So riecht ein perfektes Verbrechen. Ab heute trägt deine Bootstruhe auch Stein. Wenn jemand fragt: Es ist \
               Kuchen.",
        takes: "Stein",
        title: "Ein perfektes Verbrechen",
        text: "Knut Ballast, der Schmuggler am Ufer der Heimat, will deine Bootstruhe mit Kirschholz verkleiden. Dann trägt sie auch \
               Stein. Fäll Kirschbäume im Kirschhain von Welt +2 und bring Knut 8 Kirschholz.",
        far: (2, " Bis dorthin leuchtet deine Bootslaterne erst mit klarem Glas von Bolko."),
    },
    Lining {
        who: Who::Smuggler,
        needs: &[(&[Item::Block(Block::Quartz)], 10)],
        asked: "Erz klappert, und der Fluss hat gute Ohren. Da hilft nur Quarzglas, innen in der Truhe. Bring mir 10 Quarzsand vom Ufer \
                in Welt +1. Deine Truhe trägt ihn ja jetzt. Gern geschehen.",
        done: "Hör mal! Nichts. Genau. Mit dem Quarzglas trägt deine Bootstruhe auch Kohle, Kupfer und Eisen. Ich bin stolz. Leise stolz.",
        takes: "Kohle, Kupfer und Eisen",
        title: "Der Fluss hat gute Ohren",
        text: "Knut Ballast, der Schmuggler am Ufer der Heimat, will deine Bootstruhe mit Quarzglas auskleiden. Dann trägt sie auch \
               Kohle, Kupfer und Eisen. Quarzsand liegt am Ufer von Welt +1. Bring Knut 10 Quarzsand.",
        far: (1, ""),
    },
    Lining {
        who: Who::Smuggler,
        needs: &[
            (&[Item::Block(Block::IronOre)], 6),
            (
                &[
                    Item::Block(Block::CrystalRose),
                    Item::Block(Block::CrystalBlue),
                    Item::Block(Block::CrystalMint),
                ],
                3,
            ),
        ],
        asked: "Jetzt das Meisterstück. Was funkelt, sieht der Fluss meilenweit. Also muss die Truhe selbst mehr funkeln als alles, was \
                darin liegt. Bring mir 6 Eisenerz aus Welt +2 und 3 Kristalle aus Welt +5.",
        done: "Schau sie dir an! Auffälliger geht es nicht. Darum sucht da niemand. Mit Eisen und Kristallen trägt deine Bootstruhe auch \
               Silber, Diamanten und Sternerz. Mehr kann ich dir nicht beibringen. Den Rest habe ich mir nur ausgedacht.",
        takes: "Silber, Diamanten und Sternerz",
        title: "Das Meisterstück",
        text: "Knut Ballast, der Schmuggler am Ufer der Heimat, will deine Bootstruhe mit Eisen und Kristallen beschlagen. Dann trägt sie \
               auch Silber, Diamanten und Sternerz. Bring Knut 6 Eisenerz aus den Felsen von Welt +2 und 3 Kristalle aus dem \
               Kristallland von Welt +5, egal in welcher Farbe.",
        far: (5, " Bis dorthin leuchtet deine Bootslaterne erst mit der Linse von Marlas Schiff."),
    },
    Lining {
        who: Who::Pirate,
        needs: &[(&[Item::ToughRoot], 6)],
        asked: "Du willst Beute in deiner Bootstruhe mitnehmen? Der Fluss holt sie sich, Stück für Stück. Außer etwas hält sie fest. Bring \
                mir 6 zähe Wurzeln. Die Wurzelkriecher in Welt -1 haben welche. Was die einmal halten, lassen sie nicht los. Wie ich.",
        done: "Das Wurzelgeflecht sitzt. Deine Bootstruhe hält jetzt auch Beute fest, sogar Steinherzen. Ich habe dabei nichts \
               eingesteckt. ... Fast nichts.",
        takes: "Beute",
        title: "Was nicht loslässt",
        text: "Knut Ballast, der Pirat auf dem vollen Schiff in Welt -1, will deine Bootstruhe mit einem Wurzelgeflecht auslegen. Dann \
               trägt sie auch Beute von Gegnern, sogar Steinherzen. Bring Knut 6 zähe Wurzeln. Wurzelkriecher haben welche, sie kommen \
               in Welt -1 nachts in den Wäldern heraus.",
        far: (-1, ""),
    },
    Lining {
        who: Who::Pirate,
        needs: &[(&[Item::StoneHeart], 4)],
        asked: "Eine Klinge zieht es nach unten, das kennst du. Der Fluss sammelt Waffen. Er hat mehr als ich, das ärgert mich. \
                Steinherzen sind schwerer als sein Griff. Bring mir 4 Steinherzen aus Welt -2, die lege ich in den Boden deiner Truhe.",
        done: "Fertig. Mit den Steinherzen trägt deine Bootstruhe auch Werkzeug und Waffen. Vier Herzen hatte ich in der Hand und habe sie \
               dir alle eingebaut. Ich habe noch nie etwas hergegeben. ... Es war gar nicht so schwer.",
        takes: "Werkzeug und Waffen",
        title: "Schwerer als sein Griff",
        text: "Knut Ballast, der Pirat auf dem vollen Schiff in Welt -1, will Steinherzen in den Boden deiner Bootstruhe legen. Dann trägt \
               sie auch Werkzeug und Waffen. Bring Knut 4 Steinherzen. Steinlinge in Welt -2 haben welche.",
        far: (
            -2,
            " So tief leuchtet deine Bootslaterne erst mit der dunklen Flamme hinter dem Tor in den Bergen.",
        ),
    },
];

/// His next words, and the lining that he has just made. He takes what it needs.
pub fn talk(
    who: Who,
    story: &mut Story,
    bag: &mut Inventory,
    turn: usize,
) -> (&'static str, Option<&'static Lining>) {
    if story.met & who.bit() == 0 {
        story.met |= who.bit();
        return (HELLO[(who == Who::Pirate) as usize], None);
    }
    let Some(i) = story.next_lining(who) else {
        let lines = who.person().talk[1];
        return (lines[turn % lines.len()], None);
    };
    let lining = &LININGS[i];
    let have = |bag: &Inventory, items: &[Item]| items.iter().map(|item| bag.count(*item)).sum::<u32>();
    if lining.needs.iter().any(|(items, n)| have(bag, items) < *n) {
        return (lining.asked, None);
    }
    for (items, n) in lining.needs {
        let mut left = *n;
        for item in *items {
            let takes = left.min(bag.count(*item));
            bag.remove(*item, takes);
            left -= takes;
        }
    }
    story.linings |= 1 << i;
    (lining.done, Some(lining))
}

impl Story {
    /// The number of the next one that he makes.
    pub fn next_lining(&self, who: Who) -> Option<usize> {
        (0..LININGS.len()).find(|i| LININGS[*i].who == who && self.linings & 1 << i == 0)
    }

    /// The smuggler comes out once the player is back from another world; the other one always sits there.
    pub fn has_smuggler(&self) -> bool {
        self.travelled() || self.met & Who::Smuggler.bit() != 0
    }
}

/// Where the ships lie, the same place above and below: on a bank north of the start, the river in front of the door.
pub fn place(seed: u64, world: i32) -> [i32; 3] {
    // The log book asks often.
    static FOUND: Mutex<Vec<(u64, [i32; 2])>> = Mutex::new(Vec::new());
    let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    let known = found.iter().find(|f| f.0 == seed).map(|f| f.1);
    let [x, z] = known.unwrap_or_else(|| {
        let worlds = [0, Site::Hoard.world()].map(|w| Generator::new(seed, w));
        let g = &worlds[0];
        let [sx, sz] = g.start();
        let [hx, _, hz] = house_place(g);
        let [dx, _, dz] = Site::Den.place(seed);
        let taken = [([sx, sz], 90.0), ([hx, hz], 60.0), ([dx, dz], 60.0)];
        let gentle = |g: &Generator, x: i32, z: i32| {
            let y = g.height(x, z);
            let around = [[-7, 0], [7, 0], [0, -7], [0, 7], [-12, 0], [12, 0], [0, 12]];
            (1..=12).contains(&y) && around.iter().all(|[dx, dz]| (g.height(x + dx, z + dz) - y).abs() <= 3)
        };
        let at = nearest([sx, sz - 160], |x, z| {
            let near = |([tx, tz], far): &([i32; 2], f32)| ((x - tx) as f32).hypot((z - tz) as f32) < *far;
            // The cheap questions first.
            !taken.iter().any(near)
                && (14.0..22.0).contains(&g.shore(x, z))
                && g.shore(x, z - 8) < g.shore(x, z) - 4.0
                && worlds.iter().all(|g| gentle(g, x, z))
        });
        found.push((seed, at));
        at
    });
    [x, Generator::new(seed, world).height(x, z), z]
}

/// Half the length, the height and half the width of their hulls.
pub const KEEL_UP: [f32; 3] = [5.2, 3.3, 2.45];
pub const AGROUND: [f32; 3] = [5.4, 2.7, 2.1];
/// How deep the full one has sunk in, and how it leans to the front and to the side.
pub const SUNK: f32 = 0.55;
pub const LEANS: [f32; 2] = [0.1, -0.05];
/// Middle and half axes of the two heaps on it, in the leaning hull.
pub const HEAP: [[[f32; 3]; 2]; 2] =
    [[[-0.9, 2.3, 0.0], [3.6, 2.2, 1.75]], [[2.0, 2.35, 0.0], [2.2, 1.45, 1.3]]];
/// The plank from the ground to the rim, and half its width.
pub const PLANK: [[f32; 3]; 2] = [[-1.1, 0.0, -4.9], [-1.1, 2.15, -1.95]];
pub const PLANK_HALF: f32 = 0.45;

/// Cross section of a hull with the bow at +x and the keel at y = 0: keel, rim and half its width at the rim.
pub fn section(x: f32, [long, high, wide]: [f32; 3]) -> [f32; 3] {
    let t = (x / long).clamp(-1.0, 1.0);
    let smooth = |a: f32, b: f32| {
        let t = ((t - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let bow = smooth(0.1, 1.0);
    let rim = high * (1.0 + 0.22 * t.max(0.0).powi(2) + 0.12 * t.min(0.0).powi(2));
    [high * 0.5 * bow.powi(3), rim, wide * (1.0 - 0.97 * bow * bow) * (1.0 - 0.25 * smooth(-0.4, -1.0))]
}

/// Half the width of a hull at this height: round below, steep above.
pub fn half_width(y: f32, [keel, rim, wide]: [f32; 3]) -> f32 {
    let up = ((y - keel) / (rim - keel)).clamp(0.0, 1.0);
    wide * (1.0 - (1.0 - up).powf(2.6)).max(0.0).sqrt()
}

/// Whether the ship is here, from its middle on the ground. What is under the hull counts too.
fn is_ship(full: bool, [x, y, z]: [f32; 3]) -> bool {
    if !full {
        let porch = x.abs() < 0.95 && (-2.9..0.0).contains(&z) && y < 2.3;
        let line = section(x, KEEL_UP);
        let shell = x.abs() < KEEL_UP[0] && z.abs() < half_width(0.25 + KEEL_UP[1] - y, line);
        let barrel = (x - 1.75).hypot(z + 2.75) < 0.42 && y < 1.1;
        return y < 0.25 + KEEL_UP[1] - line[0] && shell || porch || barrel;
    }
    let (sx, cx) = LEANS[0].sin_cos();
    let (sz, cz) = LEANS[1].sin_cos();
    let up = y + SUNK;
    let (up, tz) = (cx * up - sx * z, sx * up + cx * z);
    let (tx, ty) = (cz * x - sz * up, sz * x + cz * up);
    let line = section(tx, AGROUND);
    let hull = tx.abs() < AGROUND[0] && ty < line[1] - 0.45 && tz.abs() < half_width(ty.max(1.5), line);
    let rim = tx.abs() < AGROUND[0]
        && ty < line[1]
        && (half_width(ty, line) - 0.2..half_width(ty, line) + 0.1).contains(&tz.abs());
    let heap = HEAP.iter().any(|[c, r]| {
        let far = |i: usize, v: f32| ((v - c[i]) / r[i]).powi(2);
        far(0, tx) + far(2, tz) < 1.0 && (ty < c[1] || far(0, tx) + far(1, ty) + far(2, tz) < 1.0)
    });
    let [foot, top] = PLANK;
    let along = (z - foot[2]) / (top[2] - foot[2]);
    let plank = (x - foot[0]).abs() < PLANK_HALF && (0.0..1.05).contains(&along) && y < along * top[1] + 0.05;
    hull || rim || heap || plank
}

/// Both ships as columns on the ground, from the middle.
static COLUMNS: LazyLock<[Vec<Aabb>; 2]> = LazyLock::new(|| {
    const WIDE: f32 = 0.3;
    [false, true].map(|full| {
        let mut all = Vec::new();
        for (i, j) in (-18..18).flat_map(|i| (-17..9).map(move |j| (i, j))) {
            let [x, z] = [i, j].map(|v| v as f32 * WIDE);
            let tops = (0..60).rev().map(|n| n as f32 * 0.1);
            let top = tops.into_iter().find(|y| is_ship(full, [x + WIDE / 2.0, *y, z + WIDE / 2.0]));
            all.extend(top.filter(|y| *y > 0.0).map(|y| Aabb::new([x, 0.0, z], [x + WIDE, y, z + WIDE])));
        }
        all
    })
});

/// Where his feet are: in front of the door above, or his seat on the highest chest below.
pub fn stands(seed: u64, who: Who) -> [f32; 3] {
    let site = if who == Who::Pirate { Site::Hoard } else { Site::Keel };
    let [x, y, z] = site.place(seed).map(|v| v as f32);
    let [dx, up, dz] = if who == Who::Pirate { SEAT } else { [0.0, 0.0, -4.3] };
    [x + 0.5 + dx, y + 1.0 + up, z + 0.5 + dz]
}

/// On the lid of the highest chest.
const SEAT: [f32; 3] = [-0.63, 4.66, -0.72];

impl World {
    /// Every box around a point that stops a body: the parts of buildings, and Knut's ship.
    pub fn boxes_near(&self, p: [f32; 3], reach: f32) -> Vec<Aabb> {
        let mut all = self.parts().boxes_near(p, reach);
        let (min, max) = (p.map(|v| v - reach), p.map(|v| v + reach));
        for ship in self.ruins.iter().filter(|r| matches!(r.site, Site::Keel | Site::Hoard)) {
            let [x, y, z] = ship.at.map(|v| v as f32);
            let at = [x + 0.5, y + 1.0, z + 0.5];
            if (p[0] - at[0]).hypot(p[2] - at[2]) > 8.0 + reach {
                continue;
            }
            let columns = COLUMNS[(ship.site == Site::Hoard) as usize].iter();
            let moved = columns.map(|b| {
                Aabb::new(
                    std::array::from_fn(|i| b.min[i] + at[i]),
                    std::array::from_fn(|i| b.max[i] + at[i]),
                )
            });
            all.extend(moved.filter(|b| b.overlaps(min, max)));
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chest::refusal;
    use crate::physics::{Body, MoveInput};
    use crate::story::Goal;

    #[test]
    fn the_ships_lie_on_the_bank_and_in_nobodys_way() {
        for seed in [731, 1234, 7, 99] {
            let ([x, y, z], [bx, by, bz]) = (Site::Keel.place(seed), Site::Hoard.place(seed));
            println!("seed {seed}: {x} {y} {z}, below {by}");
            assert_eq!([x, z], [bx, bz]);
            let g = Generator::new(seed, 0);
            assert!((14.0..22.0).contains(&g.shore(x, z)) && y > 0 && by > 0, "seed {seed}");
            let [sx, sz] = g.start();
            let far = |[ox, oz]: [i32; 2]| ((x - ox) as f32).hypot((z - oz) as f32);
            assert!((90.0..330.0).contains(&far([sx, sz])), "seed {seed}: {}", far([sx, sz]));
            for [ox, _, oz] in crate::iron::places(seed).into_iter().chain(crate::korbin::signs(seed)) {
                assert!(far([ox, oz]) > 14.0, "seed {seed}: {ox} {oz}");
            }
            for n in 0..crate::wreck::FINDS.len() {
                let [ox, _, oz] = crate::wreck::find_place(seed, n);
                assert!(far([ox, oz]) > 14.0, "seed {seed}: find {n}");
            }
        }
    }

    #[test]
    fn he_lines_the_chest_step_by_step() {
        let g = Generator::new(731, 0);
        let (mut s, mut bag) = (Story { sides: 0, ..Story::after(5) }, Inventory::default());
        let open = |s: &Story| {
            let all = s.quests(&g).into_iter().filter(|q| !q.done);
            let all = all.filter(|q| matches!(q.goal, Goal::Ship(_) | Goal::Lining(_)));
            all.map(|q| (q.goal, q.world, q.place.is_some())).collect::<Vec<_>>()
        };
        assert_eq!(open(&s), [], "nobody is there before the first journey");
        s.deed(crate::story::Deed::Entered(1));
        assert_eq!(open(&s), [(Goal::Ship(0), 0, true)]);
        let cherry = Item::Block(Block::CherryWood);
        let crystals = [Block::CrystalRose, Block::CrystalMint].map(Item::Block);
        bag.add(cherry, 9);
        assert_eq!(talk(Who::Smuggler, &mut s, &mut bag, 0).0, HELLO[0], "first he says who he is");
        assert_eq!(open(&s), [(Goal::Lining(0), 0, false)]);
        let quartz = Item::Block(Block::Quartz);
        let iron = Item::Block(Block::IronOre);
        let steps: [(usize, &[(Item, u32)]); 5] = [
            (0, &[]),
            (1, &[(quartz, 10)]),
            (2, &[(iron, 6), (crystals[0], 1), (crystals[1], 2)]),
            (3, &[(Item::ToughRoot, 6)]),
            (4, &[(Item::StoneHeart, 4)]),
        ];
        for (i, things) in steps {
            let who = LININGS[i].who;
            if i == 3 {
                assert_eq!(talk(who, &mut s, &mut bag, 0).0, HELLO[1]);
            }
            assert!(i == 0 || talk(who, &mut s, &mut bag, 0).0 == LININGS[i].asked);
            // No dead ends: what he asks for has to get to him.
            let travels = things.iter().filter(|_| i != 3);
            assert!(travels.clone().all(|(item, _)| refusal(*item, s.linings).is_none()), "{i}");
            things.iter().for_each(|(item, n)| assert_eq!(bag.add(*item, *n), 0));
            let (words, made) = talk(who, &mut s, &mut bag, 0);
            assert!(words == LININGS[i].done && made.is_some() && s.linings & 1 << i != 0);
            assert!(things.iter().all(|(item, _)| bag.count(*item) == 0));
        }
        assert_eq!((bag.count(cherry), s.linings), (1, 31));
        assert_eq!(open(&s), []);
        assert_ne!(talk(Who::Pirate, &mut s, &mut bag, 0).0, talk(Who::Pirate, &mut s, &mut bag, 1).0);
        for goal in [Goal::Ship(1), Goal::Lining(4)] {
            assert_eq!(Goal::from_id(&goal.id()), Some(goal));
        }
    }

    #[test]
    fn the_plank_leads_up_to_the_pirate_and_the_hull_stops() {
        let mut w = World::new(Generator::new(731, 0));
        let walk = |w: &World, from: [f32; 3], wish: [f32; 2], jump: bool, seconds: f32| {
            let mut b = Body { pos: from, ..Body::default() };
            for _ in 0..(seconds * 60.0) as i32 {
                let input = MoveInput { wish, jump, ..Default::default() };
                let solid = |x, y, z| w.block(x, y, z).is_none_or(|b| b.is_solid());
                b.step_among(input, 1.0 / 60.0, &solid, &w.boxes_near(b.pos, 3.0));
            }
            b.pos
        };
        for (site, who) in [(Site::Keel, Who::Smuggler), (Site::Hoard, Who::Pirate)] {
            w.enter(site.world());
            let [x, y, z] = site.place(731);
            let (pos, _) = World::split(x, y, z);
            (0..25).for_each(|i| w.load([pos.x + i % 5 - 2, pos.z + i / 5 - 2]));
            let [x, y, z] = [x as f32 + 0.5, y as f32 + 1.0, z as f32 + 0.5];
            let [px, py, pz] = stands(731, who);
            if who == Who::Smuggler {
                let solid =
                    |up: i32| w.block(px as i32, py as i32 + up, pz as i32).is_some_and(|b| b.is_solid());
                assert!(!solid(0) && !solid(1) && solid(-1));
                let stopped = walk(&w, [x, y, z - 6.0], [0.0, 3.0], false, 4.0);
                assert!((z - 3.6..z - 2.9).contains(&stopped[2]), "{stopped:?} at {z}");
                continue;
            }
            // Without a jump up to the rim, and with some to him.
            let rim = walk(&w, [x - 1.1, y, z - 6.5], [0.0, 3.0], false, 1.6);
            assert!(rim[1] > y + 1.5, "{rim:?} from {y}");
            let top = walk(&w, rim, [0.0, 2.0], true, 0.8);
            let far = (top[0] - px).hypot(top[2] - pz).hypot(top[1] - py);
            assert!(top[1] > y + 3.0 && far < 4.0, "{top:?} to {:?}", [px, py, pz]);
        }
    }
}
