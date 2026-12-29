//! Letters in bottles that tell a story, teach recipes and set the next task. The texts are in
//! `docs/story.md`, which is also the script for the recorded voices.

use crate::items::{Material, Recipe, Tool};
use crate::{Block, Generator, Item};

const TEXTS: &str = include_str!("../../../docs/story.md");

/// Something the player did that may finish a task.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    Built(Block),
    Made(Item),
    Slept,
    Rowed,
    /// Entered this parallel world.
    Entered(i32),
}

pub struct Letter {
    /// Section in `docs/story.md` and name of the recording.
    pub id: &'static str,
    pub title: &'static str,
    /// What to do after reading it.
    pub task: &'static str,
    teaches: &'static [Item],
    goal: fn(Deed) -> bool,
}

const fn tool(t: Tool, m: Material) -> Item {
    Item::Tool(t, m)
}

pub const LETTERS: [Letter; 6] = [
    Letter {
        id: "brief_1",
        title: "Tag 3: Die Werkbank",
        task: "Bau eine Werkbank und stell sie auf",
        teaches: &[Item::Block(Block::Workbench)],
        goal: |d| d == Deed::Built(Block::Workbench),
    },
    Letter {
        id: "brief_2",
        title: "Tag 5: Zu viele Beeren",
        task: "Stell an der Werkbank eine Spitzhacke her",
        teaches: &[
            tool(Tool::Pickaxe, Material::Wood),
            tool(Tool::Shovel, Material::Wood),
            tool(Tool::Axe, Material::Wood),
            tool(Tool::Sword, Material::Wood),
            tool(Tool::Pickaxe, Material::Stone),
            tool(Tool::Shovel, Material::Stone),
            tool(Tool::Axe, Material::Stone),
            tool(Tool::Sword, Material::Stone),
        ],
        goal: |d| matches!(d, Deed::Made(Item::Tool(Tool::Pickaxe, _))),
    },
    Letter {
        id: "brief_3",
        title: "Tag 6: Die Nacht",
        task: "Stell eine Fackel auf",
        teaches: &[Item::Block(Block::Torch)],
        goal: |d| d == Deed::Built(Block::Torch),
    },
    Letter {
        id: "brief_4",
        title: "Tag 11: Das Haus",
        task: "Schlaf eine Nacht in einem Bett",
        teaches: &[Item::Block(Block::BedHead)],
        goal: |d| d == Deed::Slept,
    },
    Letter {
        id: "brief_5",
        title: "Trude",
        task: "Bau ein Ruderboot und fahr damit",
        teaches: &[Item::Boat],
        goal: |d| d == Deed::Rowed,
    },
    Letter {
        id: "brief_6",
        title: "Derselbe Fluss",
        task: "Fahr mit dem Boot in eine andere Welt",
        teaches: &[],
        goal: |d| matches!(d, Deed::Entered(n) if n != 0),
    },
];

/// What the ferryman says, one after the other.
pub const TALKS: [&str; 4] = ["faehrmann_1", "faehrmann_2", "faehrmann_3", "faehrmann_4"];

/// The words of a section of `docs/story.md`.
pub fn text(id: &str) -> String {
    let section = TEXTS.split("\n### ").find(|s| s.lines().next() == Some(id)).unwrap_or_default();
    let lines: Vec<&str> = section.lines().filter_map(|l| l.strip_prefix("> ")).collect();
    lines.join(" ")
}

/// How far the player is in the story.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Story {
    /// Letters found so far.
    pub found: usize,
    /// One bit per letter whose task was done, also when that happened before finding it.
    pub done: u32,
    /// The writer's house was visited.
    pub visited: bool,
    /// How often the ferryman spoke.
    pub talks: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal {
    Bottle,
    Ferryman,
    House,
    /// The task of a letter.
    Task,
}

/// Something to do, with the place where it is, if there is one.
#[derive(Clone, Debug, PartialEq)]
pub struct Quest {
    pub goal: Goal,
    pub title: String,
    /// x and z in the home world.
    pub place: Option<[f32; 2]>,
}

impl Story {
    /// Number of the bottle that is waiting at the shore.
    pub fn bottle(&self) -> Option<usize> {
        (!self.task_open() && self.found < LETTERS.len()).then_some(self.found)
    }

    /// Tell the story what happened; true if that finished the current task.
    pub fn deed(&mut self, deed: Deed) -> bool {
        let open = self.task_open();
        for (i, letter) in LETTERS.iter().enumerate() {
            self.done |= ((letter.goal)(deed) as u32) << i;
        }
        open && !self.task_open()
    }

    /// The task of the last letter found is still to be done.
    fn task_open(&self) -> bool {
        self.found > 0 && self.done & 1 << (self.found - 1) == 0
    }

    /// He comes to those who have rowed a boat after the letter about it.
    pub fn ferryman(&self) -> bool {
        self.found >= 5 && self.done & 1 << 4 != 0
    }

    /// Recipes are learnt from letters; those in no letter are known from the start.
    pub fn knows(&self, recipe: &Recipe) -> bool {
        LETTERS.iter().position(|l| l.teaches.contains(&recipe.result)).is_none_or(|i| i < self.found)
    }

    /// What there is to do now, the most important first.
    pub fn quests(&self, generator: &Generator) -> Vec<Quest> {
        let mut all = Vec::new();
        if let Some(n) = self.bottle() {
            let title =
                if n == 0 { "Sieh nach, was da am Ufer glitzert" } else { "Finde die nächste Flaschenpost" };
            let place = Some(bottle_place(generator, n));
            all.push(Quest { goal: Goal::Bottle, title: title.into(), place });
        }
        if self.ferryman() && (self.talks as usize) < TALKS.len() {
            let title = if self.talks == 0 {
                "Triff in der Dämmerung den Fährmann"
            } else {
                "Hör dem Fährmann weiter zu"
            };
            let place = Some(ferryman_place(generator));
            all.push(Quest { goal: Goal::Ferryman, title: title.into(), place });
        }
        if self.task_open() {
            all.push(Quest { goal: Goal::Task, title: LETTERS[self.found - 1].task.into(), place: None });
        }
        if self.found >= 4 && !self.visited {
            let [x, _, z] = house_place(generator);
            all.push(Quest {
                goal: Goal::House,
                title: "Besuche das Haus flussabwärts".into(),
                place: Some([x as f32 + 3.5, z as f32 + 3.0]),
            });
        }
        all
    }
}

/// Where a bottle floats: close to the bank, further down the river each time.
pub fn bottle_place(generator: &Generator, n: usize) -> [f32; 2] {
    let [x, z] = generator.start();
    let place = nearest([x, z + 8 + 22 * n as i32], |x, z| (-2.5..-0.8).contains(&generator.shore(x, z)));
    place.map(|v| v as f32 + 0.5)
}

/// Where the ferryman waits: near the house, on deep water but within earshot of the bank.
pub fn ferryman_place(generator: &Generator) -> [f32; 2] {
    let [x, z] = generator.start();
    nearest([x, z + 105], |x, z| (-6.0..-4.0).contains(&generator.shore(x, z))).map(|v| v as f32 + 0.5)
}

/// Closest place to a point that fits.
fn nearest([x, z]: [i32; 2], fits: impl Fn(i32, i32) -> bool) -> [i32; 2] {
    (0..80i32)
        .flat_map(|r| (-r..=r).flat_map(move |a| [[a, -r], [a, r], [-r, a], [r, a]]))
        .map(|[dx, dz]| [x + dx, z + dz])
        .find(|&[x, z]| fits(x, z))
        .unwrap_or([x, z])
}

const HOUSE: [i32; 3] = [7, 4, 6];

/// Corner of the writer's house: on the bank, a walk south of the start.
pub fn house_place(generator: &Generator) -> [i32; 3] {
    let [x, z] = generator.start();
    let [x, z] = nearest([x, z + 95], |x, z| {
        // Close to the water, but with every corner on dry land.
        let corners = [[0, 0], [HOUSE[0], 0], [0, HOUSE[2]], [HOUSE[0], HOUSE[2]]];
        let shores = corners.map(|[dx, dz]| generator.shore(x + dx, z + dz));
        let dry = corners.iter().all(|[dx, dz]| generator.height(x + dx, z + dz) >= 0);
        dry && (4.0..12.0).contains(&shores.into_iter().fold(f32::MAX, f32::min))
    });
    // On the higher ground of its place, so no hill stands in the rooms.
    let ground = (0..=HOUSE[2]).flat_map(|dz| (0..=HOUSE[0]).map(move |dx| [dx, dz]));
    let y = ground.map(|[dx, dz]| generator.height(x + dx, z + dz)).max().unwrap_or(0);
    [x, y.max(0), z]
}

/// Blocks of the house: the roof held only on one half, everything else still stands.
pub fn house(generator: &Generator) -> Vec<([i32; 3], Block)> {
    let [x0, y0, z0] = house_place(generator);
    let [w, h, d] = HOUSE;
    let mut blocks = Vec::new();
    for z in 0..=d {
        for x in 0..=w {
            // Foundation down to the ground, then the floor.
            for y in generator.height(x0 + x, z0 + z) + 1..y0 {
                blocks.push(([x0 + x, y, z0 + z], Block::Stone));
            }
            blocks.push(([x0 + x, y0, z0 + z], Block::Planks));
            let (edge_x, edge_z) = (x == 0 || x == w, z == 0 || z == d);
            for y in 1..=h + 4 {
                let window = y == 2 && (edge_x && (z == 2 || z == 4) || edge_z && x == 5);
                let door = z == d && x == 3 && y <= 2;
                // A gable roof along x; its western part has fallen in.
                let ridge = h + 1 + z.min(d - z);
                let wall = y <= h && (edge_x || edge_z) && !window && !door;
                let roof = y == ridge && x > 2 - (z % 2) || y > h && y < ridge && x == w;
                let block = if y <= h && edge_x && edge_z {
                    Block::Wood
                } else if wall || roof {
                    Block::Planks
                } else {
                    Block::Air
                };
                blocks.push(([x0 + x, y0 + y, z0 + z], block));
            }
        }
    }
    let inside = [
        ([5, 1, 1], Block::BedHead),
        ([5, 1, 2], Block::BedFoot),
        ([6, 3, 3], Block::Torch),
        ([2, 1, 4], Block::Planks),
    ];
    // Later entries win.
    blocks.extend(inside.map(|([x, y, z], b)| ([x0 + x, y0 + y, z0 + z], b)));
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::RECIPES;

    #[test]
    fn every_letter_has_its_text() {
        for l in &LETTERS {
            let t = text(l.id);
            assert!(t.len() > 150 && !t.contains("Regie") && !t.contains('>'), "{}: {t}", l.id);
        }
        assert!(TALKS.iter().all(|id| text(id).len() > 40));
        assert!(text("traum").starts_with("Ganz ruhig"));
        assert_eq!(text("nichts"), "");
    }

    #[test]
    fn one_letter_leads_to_the_next() {
        let g = Generator::new(1234, 0);
        let mut s = Story::default();
        let known = |s: &Story| RECIPES.iter().filter(|r| s.knows(r)).count();
        assert_eq!((s.bottle(), known(&s)), (Some(0), 3));
        // Done too early still counts.
        assert!(!s.deed(Deed::Built(Block::Torch)));
        let deeds = [
            Deed::Built(Block::Workbench),
            Deed::Made(Item::Tool(Tool::Pickaxe, Material::Wood)),
            Deed::Built(Block::Torch),
            Deed::Slept,
            Deed::Rowed,
            Deed::Entered(1),
        ];
        for (i, deed) in deeds.into_iter().enumerate() {
            // The ferryman comes after rowing, next to the last bottle.
            assert_eq!(s.ferryman(), i == 5);
            assert_eq!(s.quests(&g).iter().any(|q| q.goal == Goal::Ferryman), i == 5);
            if i == 5 {
                s.talks = 4;
            }
            assert_eq!(s.bottle(), Some(i));
            assert!(s.quests(&g)[0].place.is_some());
            s.found += 1;
            if i != 2 {
                assert_eq!(s.bottle(), None);
                assert_eq!(s.quests(&g)[0].title, LETTERS[i].task);
                assert!(s.deed(deed) && !s.deed(deed));
            }
        }
        assert_eq!((s.bottle(), known(&s)), (None, RECIPES.len()));
        s.visited = true;
        assert!(s.quests(&g).is_empty());
    }

    #[test]
    fn bottles_float_near_the_start_and_the_house_stands_dry() {
        for seed in [1, 2, 3, 7, 42, 99, 1234] {
            let g = Generator::new(seed, 0);
            let [sx, sz] = g.start();
            for n in 0..LETTERS.len() {
                let [x, z] = bottle_place(&g, n);
                assert_eq!(g.block(x as i32, -1, z as i32), Block::Water, "seed {seed} bottle {n}");
                assert!(
                    (x - sx as f32).hypot(z - sz as f32) < 60.0 + 25.0 * n as f32,
                    "seed {seed} bottle {n}: {x} {z} from {sx} {sz}"
                );
            }
            let [x, z] = ferryman_place(&g);
            assert_eq!(g.block(x as i32, -2, z as i32), Block::Water, "seed {seed} ferryman");
            assert!((x - sx as f32).hypot(z - sz as f32) < 190.0, "seed {seed} ferryman: {x} {z}");
            let house = house(&g);
            assert!(house.iter().all(|([_, y, _], _)| *y >= 0), "seed {seed}: {:?}", house_place(&g));
            // Building the first one is a task.
            assert!(house.iter().all(|(_, b)| *b != Block::Workbench));
            assert!(house.len() < 1200, "seed {seed}: {} blocks", house.len());
        }
    }
}
