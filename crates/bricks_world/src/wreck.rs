//! What is left of Marla's ship. It broke apart between the worlds, so its pieces lie on the banks of the worlds above.
//! They hang on a board in Marla's home. Texts: `docs/story.md`; every one says what it is about, as weeks may lie between them.

use std::ops::Range;
use std::sync::Mutex;

use crate::ruins::{self, Ruin, Site};
use crate::story::nearest;
use crate::{Block, Generator, World};

pub struct Find {
    /// The world where it lies, and how far south of the start.
    pub world: i32,
    south: i32,
    pub name: &'static str,
    /// In the log book, while it is searched for.
    pub text: &'static str,
    /// Marla's words when it is hung up.
    pub said: &'static str,
}

/// First those of `SHIP`, then those of `DEEP`; numbers are saved in this order.
pub const FINDS: [Find; 12] = [
    Find {
        world: 0,
        south: 45,
        name: "Marlas Schuh",
        text: "Vom Schiffbruch fehlt Marla noch ein Schuh. Er liegt hier in der Heimat am Ufer. Bring ihn ihr für die Wandtafel.",
        said: "Ein linker Schuh! Vom Schiffbruch fehlt mir aber der rechte. Häng den linken trotzdem an die Tafel, als Beweisstück.",
    },
    Find {
        world: 1,
        south: 60,
        name: "Die Galionsfigur",
        text: "Die Galionsfigur von Marlas zerbrochenem Schiff ist in Welt +1 ans Ufer getrieben. Bring sie Marla für die Wandtafel.",
        said: "Das ist Berta, die Galionsfigur von meinem Schiff! Sie saß ganz vorne, hat den Felsen als Erste gesehen und nichts \
               gesagt.",
    },
    Find {
        world: 2,
        south: -50,
        name: "Die Teekanne",
        text: "Die Teekanne aus der Kombüse von Marlas zerbrochenem Schiff liegt in Welt +2 am Ufer. Bring sie Marla für die \
               Wandtafel.",
        said: "Die Teekanne aus meiner Kombüse! Das ganze Schiff in tausend Teilen, und die Kanne hat nicht mal einen Sprung.",
    },
    Find {
        world: 3,
        south: 140,
        name: "Die Schiffsglocke",
        text: "Die Glocke von Marlas zerbrochenem Schiff liegt in Welt +3 am Ufer. Bring sie Marla für die Wandtafel.",
        said: "Meine Schiffsglocke! Die hat zuletzt geläutet, als wir zwischen zwei Welten zerbrochen sind. ... Läute sie ruhig. \
               Heute geht keiner unter.",
    },
    Find {
        world: 4,
        south: -60,
        name: "Der Kompass",
        text: "Der Kompass von Marlas zerbrochenem Schiff liegt in Welt +4 am Ufer. Bring ihn Marla.",
        said: "Der Kompass von meinem Schiff! Er zeigt nie nach Norden, immer dahin, wo du angefangen hast. Behalt ihn. Ich bin ja \
               schon zu Hause.",
    },
    Find {
        world: 4,
        south: 190,
        name: "Die Linse",
        text: "Die Linse aus dem Leuchtfeuer von Marlas zerbrochenem Schiff liegt in Welt +4 am Ufer. Bring sie Marla. In deiner \
               Flusslaterne trägt sie das Licht weiter als bis Welt +4.",
        said: "Die Linse aus dem Leuchtfeuer von meinem Schiff! Mit der Linse haben wir nachts Häfen gesucht. Setz sie in deine \
               Flusslaterne, dann kommst du weiter als Welt vier.",
    },
    Find {
        world: 5,
        south: 70,
        name: "Das Logbuch",
        text: "Das Logbuch von Marlas zerbrochenem Schiff liegt in Welt +5 am Ufer. Bring es Marla für die Wandtafel.",
        said: "Das Logbuch von meinem Schiff! Hier, meine Schrift. Und daneben die von Trude. ... Wir waren zu zweit an Bord, Trude \
               und ich. Das erzähle ich sonst nicht.",
    },
    Find {
        world: 7,
        south: 150,
        name: "Der rechte Schuh",
        text: "Marlas rechter Schuh fehlt seit dem Schiffbruch vor elf Jahren. Er liegt in Welt +7 am Ufer. Bring ihn Marla.",
        said: "Mein rechter Schuh! Elf Jahre hat das Meer ihn behalten, seit dem Schiffbruch. ... Da steckt eine Nachricht drin. Das \
               ist Trudes Schrift!",
    },
    Find {
        world: -1,
        south: 110,
        name: "Die Schiffsuhr",
        text: "Die Uhr von Marlas zerbrochenem Schiff liegt in Welt -1 in einem Wrackteil am Fluss. Bring sie der anderen Marla für die \
               dunkle Wandtafel.",
        said: "Die Schiffsuhr. Sieben Minuten nach drei. ... Da ist mein Schiff zerbrochen. Seitdem steht sie. Aber hör mal: Sie \
               tickt, wenn etwas in der Nähe ist, das uns nicht mag.",
    },
    Find {
        world: -2,
        south: 190,
        name: "Der Anker",
        text: "Der Anker von Marlas zerbrochenem Schiff liegt in Welt -2 in einem Wrackteil am Fluss. Bring ihn der anderen Marla für die \
               dunkle Wandtafel.",
        said: "Der Anker von meinem Schiff. Ich habe ihn in jener Nacht nicht geworfen. Dafür war keine Zeit. ... Wirf du ihn. \
               Einmal am Tag zieht dich der Anker von hier unten nach Hause.",
    },
    Find {
        world: -3,
        south: 120,
        name: "Bertas Schatten",
        text: "In Welt -3 liegt in einem Wrackteil am Fluss eine schwarze Galionsfigur. Sie sieht aus wie Berta von Marlas Schiff. \
               Bring sie der anderen Marla für die dunkle Wandtafel.",
        said: "Das ist Berta, die Galionsfigur von meinem Schiff. Aber mit geschlossenen Augen. ... Sie wollte es nicht sehen. Lass \
               Bertas Schatten hier hängen. Was draußen herumschleicht, macht einen Bogen um sie.",
    },
    Find {
        world: -4,
        south: 160,
        name: "Das Löschhorn",
        text: "In Welt -4 liegt in einem Wrackteil am Fluss das Löschhorn vom Leuchtfeuer auf Marlas Schiff. Bring es der \
               anderen Marla. Sie wird nicht gern darüber reden.",
        said: "Das Löschhorn. Damit macht man ein Leuchtfeuer aus. ... In der Nacht des Schiffbruchs kamen die Himmelsfresser. Licht \
               lockt sie an. Also habe ich unser Leuchtfeuer gelöscht. Und dann kam der Felsen. ... Ich war das. Nicht das Meer. \
               Trude habe ich es nie gesagt.",
    },
];
const BELL: usize = 3;
const COMPASS: usize = 4;
pub(crate) const LENS: usize = 5;
pub(crate) const LOGBOOK: usize = 6;
/// Of `FINDS`: here Marla tells what she did. Only once the log book has told who was on board.
pub(crate) const SNUFFER: usize = 11;

/// A board and the finds for it.
pub struct Line {
    pub first: usize,
    count: usize,
    pub asked: &'static str,
    pub hangs: &'static str,
    /// Comes after the last find.
    pub last: Option<&'static str>,
}

/// "Was das Meer mir schuldet": what lies in the worlds above.
pub const SHIP: Line = Line { first: 0, count: 8, asked: ASKED, hangs: HANGS, last: Some(TRUDE) };
/// "Was ich dem Meer schulde": what sank below, for Marla's mirror image. The flame of the beacon in world -5 is still missing.
pub const DEEP: Line = Line { first: 8, count: 4, asked: DEEP_ASKED, hangs: DEEP_HANGS, last: None };

const ASKED: &str = "Vor elf Jahren ist mein Schiff zerbrochen, und das Meer hat alles behalten. Ich will es zurück. Bau mir eine \
                     große Wandtafel, da hängen wir jedes Stück auf, das du findest.";
const HANGS: &str = "Das ist mal eine Wandtafel! Hier kommt alles hin, was von meinem Schiff übrig ist. Fang mit meinem Schuh an, \
                     der muss hier in der Nähe liegen.";
const DEEP_ASKED: &str = "Mein Schiff ist vor elf Jahren zerbrochen, und die schweren Teile sind tief gesunken. Baust du mir eine Wandtafel? Da hänge ich auf, was ich selbst verschuldet habe.";
const DEEP_HANGS: &str = "Eine dunkle Wandtafel. Das passt. ... Fang mit der Uhr von meinem Schiff an. Sie muss hier in Welt -1 am Fluss \
                          liegen.";
/// Was in the right shoe.
const TRUDE: &str = "„Marla, falls du deinen Schuh wiederfindest: Ich habe unseren Schiffbruch auch überlebt. Ich fahre bis dahin, \
                     wo der Fluss zu Ende ist. Und falls ein gewisser Fiete nach mir fragt: Er soll sich beeilen. Der Apfelkuchen \
                     wird kalt.“";

/// Square metres of a home where one can step back far enough to see the whole board.
pub const BOARD_SPACE: f32 = 30.0;
/// Its width and height.
pub const BOARD: [i32; 2] = [4, 2];

/// How far the player is with a `Line`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wreck {
    /// Marla asked for the board, and has got it.
    pub asked: bool,
    pub board: bool,
    /// How many of the finds were found, and how many of them Marla has seen; one more once the last words are read.
    pub found: usize,
    pub hung: usize,
}

impl Line {
    pub fn finds(&self) -> &'static [Find] {
        &FINDS[self.first..self.first + self.count]
    }

    /// How many there are to tell about with so many found.
    fn told(&self, found: usize) -> usize {
        found + (found == self.count && self.last.is_some()) as usize
    }

    /// The first ones are found, and all of them hang on the board.
    pub fn after(&self, finds: usize) -> Wreck {
        let found = finds.min(self.count);
        Wreck { asked: true, board: true, found, hung: self.told(found) }
    }

    /// What comes next, as number in `FINDS`.
    pub fn next(&self, w: &Wreck) -> Option<usize> {
        (w.board && w.found < self.count).then_some(self.first + w.found)
    }

    /// Marla has not seen everything yet.
    pub fn is_new(&self, w: &Wreck) -> bool {
        self.told(w.found) > w.hung
    }

    /// Everything was found and told.
    pub fn is_over(&self, w: &Wreck) -> bool {
        w.hung >= self.told(self.count)
    }

    /// Marla's next words, if there is something to say; `board` hangs in the home and has enough space.
    pub fn tell(&self, w: &mut Wreck, board: bool) -> Option<&'static str> {
        if !w.asked || !board && (!w.board || self.is_new(w)) {
            w.asked = true;
            return Some(self.asked);
        }
        if !w.board {
            w.board = true;
            return Some(self.hangs);
        }
        if !self.is_new(w) {
            return None;
        }
        w.hung += 1;
        self.finds().get(w.hung - 1).map(|f| f.said).or(self.last)
    }
}

/// Of `SHIP`.
impl Wreck {
    pub fn has_bell(&self) -> bool {
        self.hung > BELL
    }

    pub fn has_compass(&self) -> bool {
        self.hung > COMPASS
    }

    pub fn has_lens(&self) -> bool {
        self.hung > LENS
    }
}

/// The free cell on the bank where it lies, in the world of the find.
pub fn find_place(seed: u64, n: usize) -> [i32; 3] {
    // Looking for them takes a moment, and the log book asks often.
    static FOUND: Mutex<(u64, [Option<[i32; 3]>; FINDS.len()])> = Mutex::new((0, [None; FINDS.len()]));
    let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    if found.0 != seed {
        *found = (seed, [None; FINDS.len()]);
    }
    *found.1[n].get_or_insert_with(|| search(seed, n))
}

/// How far a piece of the wreck is from the signs of others.
pub(crate) const CLEAR: f32 = 25.0;

fn search(seed: u64, n: usize) -> [i32; 3] {
    let [x, z] = Generator::new(seed, 0).start();
    let g = Generator::new(seed, FINDS[n].world);
    let deep = n >= DEEP.first;
    let mut taken = Vec::new();
    if deep {
        taken.push((ruins::bank(&g), CLEAR));
        for site in Site::ALL.into_iter().filter(|s| s.world() == g.world) {
            let [x, _, z] = site.place(seed);
            taken.push(([x, z], 60.0));
            // Only these two have trails; to build all of them takes long.
            if matches!(site, Site::Mine | Site::Cave) {
                let ruin = Ruin::new(&g, site);
                let marks = ruin.signs.iter().map(|s| s.0).chain(ruin.pictures.iter().map(|p| p.cell));
                taken.extend(marks.map(|[x, _, z]| ([x, z], CLEAR)));
            }
        }
    }
    let from = [x, z + FINDS[n].south];
    if deep {
        // A part of the hull lies there too.
        return flat_bank(&g, from, 4.0..9.0, [3, 1], &taken);
    }
    let [x, z] = nearest(from, |x, z| {
        // The cheap questions first.
        if !(2.0..7.0).contains(&g.shore(x, z)) {
            return false;
        }
        let y = g.height(x, z);
        let even = |[dx, dz]: [i32; 2]| (g.height(x + dx, z + dz) - y).abs() <= 1;
        y >= -1 && [[-1, 0], [1, 0], [0, -1], [0, 1]].into_iter().all(even)
    });
    [x, g.height(x, z).max(-1) + 1, z]
}

/// The closest free and even place on a bank, so many blocks to each side, away from what is `taken`.
pub(crate) fn flat_bank(
    g: &Generator,
    from: [i32; 2],
    shore: Range<f32>,
    [wide, long]: [i32; 2],
    taken: &[([i32; 2], f32)],
) -> [i32; 3] {
    let [x, z] = nearest(from, |x, z| {
        // The cheap questions first.
        let near = |([tx, tz], far): &([i32; 2], f32)| ((x - tx) as f32).hypot((z - tz) as f32) < *far;
        if taken.iter().any(near) || !shore.contains(&g.shore(x, z)) {
            return false;
        }
        let y = g.height(x, z);
        let flat = |dx: i32, dz: i32| {
            g.height(x + dx, z + dz) == y && (1..4).all(|up| g.block(x + dx, y + up, z + dz) == Block::Air)
        };
        y >= -1
            && (-wide..=wide).all(|dx| flat(dx, 0))
            && (-long..=long).all(|dz| [-wide, 0, wide].iter().all(|&dx| flat(dx, dz)))
    });
    [x, g.height(x, z).max(-1) + 1, z]
}

/// A board on its wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hanging {
    /// Its lowest cell with the smallest x and z.
    pub corner: [i32; 3],
    /// In which direction the wall is, and how far from the middle of the cells.
    pub wall: [i32; 2],
    pub far: f32,
}

impl World {
    /// Something to hang the board on, next to a cell.
    fn is_wall(&self, [x, y, z]: [i32; 3], [dx, dz]: [i32; 2]) -> bool {
        let middle = [x, y, z].map(|v| v as f32 + 0.5);
        self.block(x + dx, y, z + dz).is_some_and(|b| b.is_cube())
            || self.parts().hit(middle, [dx as f32, 0.0, dz as f32], 0.95).is_some()
    }

    /// Where a board fits that covers this cell, on the wall in this direction.
    pub fn board_cells(&self, [x, y, z]: [i32; 3], wall @ [dx, dz]: [i32; 2]) -> Option<Vec<[i32; 3]>> {
        let [w, h] = BOARD;
        let near = |[x, y, z]: [i32; 3]| {
            let around = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
            around.iter().any(|d| self.block(x + d[0], y + d[1], z + d[2]) == Some(Block::Board))
        };
        let fits = |&c: &[i32; 3]| {
            self.block(c[0], c[1], c[2]) == Some(Block::Air) && self.is_wall(c, wall) && !near(c)
        };
        [0, -1].into_iter().flat_map(|low| [-1, -2, 0, -3].map(|side| (low, side))).find_map(|(low, side)| {
            let cells = (0..h).flat_map(|up| (0..w).map(move |a| (side + a, low + up)));
            let cells: Vec<_> = cells.map(|(a, up)| [x + a * dz.abs(), y + up, z + a * dx.abs()]).collect();
            cells.iter().all(fits).then_some(cells)
        })
    }

    /// All cells of the board that this one belongs to.
    pub fn board_at(&self, cell: [i32; 3]) -> Vec<[i32; 3]> {
        let is = |[x, y, z]: [i32; 3]| self.block(x, y, z) == Some(Block::Board);
        let mut all: Vec<_> = Some(cell).filter(|c| is(*c)).into_iter().collect();
        let mut i = 0;
        while let Some(&[x, y, z]) = all.get(i) {
            let around = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
            for next in around.map(|d| [x + d[0], y + d[1], z + d[2]]) {
                if is(next) && !all.contains(&next) {
                    all.push(next);
                }
            }
            i += 1;
        }
        all
    }

    /// Every board nearby.
    pub fn boards(&self) -> Vec<Hanging> {
        let mut all = Vec::new();
        let mut seen = Vec::new();
        for cell in self.placed(Block::Board) {
            if seen.contains(&cell) {
                continue;
            }
            // They are sorted, so this is the lowest corner.
            let cells = self.board_at(cell);
            let along_x = cells.iter().any(|c| c[0] != cell[0]);
            let ways = if along_x { [[0, 1], [0, -1]] } else { [[1, 0], [-1, 0]] };
            let count = |way: &[i32; 2]| cells.iter().filter(|c| self.is_wall(**c, *way)).count();
            let wall @ [dx, dz] = ways.into_iter().max_by_key(count).unwrap_or(ways[0]);
            // Boards of a wall reach into the cells.
            let far = cells.iter().filter_map(|c| {
                let middle = c.map(|v| v as f32 + 0.5);
                Some(self.parts().hit(middle, [dx as f32, 0.0, dz as f32], 0.95)?.far)
            });
            all.push(Hanging { corner: cell, wall, far: far.reduce(f32::min).unwrap_or(0.5) });
            seen.extend(cells);
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_lies_on_a_bank_that_is_easy_to_reach() {
        for seed in [731, 1234, 1, 2, 3, 7, 42, 99] {
            let mut all = Vec::new();
            for (n, find) in FINDS.iter().enumerate() {
                let [x, y, z] = find_place(seed, n);
                let g = Generator::new(seed, find.world);
                assert!((2.0..9.0).contains(&g.shore(x, z)), "seed {seed}, {}: {x} {z}", find.name);
                assert!(
                    g.block(x, y, z) == Block::Air && g.block(x, y - 1, z).is_solid(),
                    "seed {seed}, {}",
                    find.name
                );
                all.push([find.world, x, z]);
            }
            all.sort();
            all.dedup();
            assert_eq!(all.len(), FINDS.len());
        }
    }

    #[test]
    fn marla_gets_the_board_and_then_one_piece_after_the_other() {
        let mut w = Wreck::default();
        let tell = |w: &mut Wreck, board| SHIP.tell(w, board);
        assert_eq!((SHIP.next(&w), tell(&mut w, false)), (None, Some(ASKED)));
        assert_eq!((tell(&mut w, false), SHIP.next(&w)), (Some(ASKED), None), "still no board");
        assert_eq!((tell(&mut w, true), SHIP.next(&w), tell(&mut w, true)), (Some(HANGS), Some(0), None));
        assert_eq!(tell(&mut w, false), None, "nothing to hang up");
        w.found = 6;
        assert_eq!(tell(&mut w, false), Some(ASKED), "the board is gone");
        for find in &FINDS[..6] {
            assert!(!w.has_lens());
            assert_eq!(tell(&mut w, true), Some(find.said));
        }
        assert!(w.has_lens() && w.has_compass() && w.has_bell());
        w.found = 8;
        assert!(!SHIP.is_over(&w));
        let last = [0; 4].map(|_| tell(&mut w, true));
        assert_eq!(last, [Some(FINDS[6].said), Some(FINDS[7].said), Some(TRUDE), None]);
        assert_eq!((w, SHIP.next(&w), SHIP.is_over(&w)), (SHIP.after(8), None, true));
        // Whoever comes back after weeks still knows what it is about.
        assert!(
            FINDS
                .iter()
                .all(|f| f.text.contains("Marla") && f.text.contains("Welt ") | f.text.contains("Heimat"))
        );
    }

    #[test]
    fn below_the_heavy_pieces_follow() {
        let mut w = Wreck::default();
        let mut tell = |found| {
            w.found = found;
            DEEP.tell(&mut w, true)
        };
        assert_eq!([tell(0), tell(0), tell(0)], [Some(DEEP_ASKED), Some(DEEP_HANGS), None]);
        assert_eq!([tell(1), tell(1)], [Some(FINDS[8].said), None]);
        assert_eq!([tell(4), tell(4), tell(4), tell(4)].map(|t| t.is_some()), [true, true, true, false]);
        assert_eq!((w, DEEP.next(&w), DEEP.is_over(&w)), (DEEP.after(4), None, true));
        assert_eq!(DEEP.finds().iter().map(|f| f.world).collect::<Vec<_>>(), [-1, -2, -3, -4]);
    }

    #[test]
    fn a_board_needs_a_free_wall() {
        let mut w = World::new(Generator::new(1234, 0));
        (-1..=1).for_each(|x| (-1..=1).for_each(|z| w.load([x, z])));
        for x in 2..8 {
            (100..104).for_each(|y| _ = w.set(x, y, 5, Block::Planks));
        }
        let cells = w.board_cells([2, 101, 6], [0, -1]).unwrap();
        assert!(cells.len() == 8 && cells.iter().all(|c| (2..6).contains(&c[0]) && c[2] == 6), "{cells:?}");
        assert_eq!(w.board_cells([2, 101, 6], [0, 1]), None, "no wall there");
        cells.iter().for_each(|&[x, y, z]| _ = w.set(x, y, z, Block::Board));
        assert_eq!(w.board_at([4, 102, 6]).len(), 8);
        assert_eq!(w.boards(), [Hanging { corner: [2, 101, 6], wall: [0, -1], far: 0.5 }]);
        assert_eq!(w.board_cells([6, 101, 6], [0, -1]), None, "no space beside it");
    }
}
