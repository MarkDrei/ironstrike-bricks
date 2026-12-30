//! What is left of Marla's ship. It broke apart between the worlds, so its pieces lie on the banks of the worlds above.
//! They hang on a board in Marla's home. Texts: `docs/story.md`; every one says what it is about, as weeks may lie between them.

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

pub const FINDS: [Find; 8] = [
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
];
const BELL: usize = 3;
const COMPASS: usize = 4;
const LENS: usize = 5;

const ASKED: &str = "Vor elf Jahren ist mein Schiff zerbrochen, und das Meer hat alles behalten. Ich will es zurück. Bau mir eine \
                     große Wandtafel, da hängen wir jedes Stück auf, das du findest.";
const HANGS: &str = "Das ist mal eine Wandtafel! Hier kommt alles hin, was von meinem Schiff übrig ist. Fang mit meinem Schuh an, \
                     der muss hier in der Nähe liegen.";
/// Was in the right shoe.
const TRUDE: &str = "„Marla, falls du deinen Schuh wiederfindest: Ich habe unseren Schiffbruch auch überlebt. Ich fahre bis dahin, \
                     wo der Fluss zu Ende ist. Und falls ein gewisser Fiete nach mir fragt: Er soll sich beeilen. Der Apfelkuchen \
                     wird kalt.“";

/// Square metres of a home where one can step back far enough to see the whole board.
pub const BOARD_SPACE: f32 = 30.0;
/// Its width and height.
pub const BOARD: [i32; 2] = [4, 2];

/// How far the player is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wreck {
    /// Marla asked for the board, and has got it.
    pub asked: bool,
    pub board: bool,
    /// How many of `FINDS` were found, and how many of them Marla has seen; one more once the message is read.
    pub found: usize,
    pub hung: usize,
}

impl Wreck {
    /// The first ones are found, and all of them hang on the board.
    pub fn after(finds: usize) -> Self {
        let hung = finds + (finds == FINDS.len()) as usize;
        Self { asked: true, board: true, found: finds, hung }
    }

    /// What is searched for now. Behind the lens lie the worlds that only it opens.
    pub fn next(&self) -> Option<usize> {
        let open = self.found <= LENS || self.has_lens();
        (self.board && open && self.found < FINDS.len()).then_some(self.found)
    }

    /// Marla has not seen everything yet.
    pub fn is_new(&self) -> bool {
        self.found + (self.found == FINDS.len()) as usize > self.hung
    }

    /// Marla's next words, if there is something to say; `board` hangs in the home and has enough space.
    pub fn tell(&mut self, board: bool) -> Option<&'static str> {
        if !self.asked || !board && (!self.board || self.is_new()) {
            self.asked = true;
            return Some(ASKED);
        }
        if !self.board {
            self.board = true;
            return Some(HANGS);
        }
        self.is_new().then(|| {
            self.hung += 1;
            FINDS.get(self.hung - 1).map_or(TRUDE, |f| f.said)
        })
    }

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
    let [x, z] = Generator::new(seed, 0).start();
    let g = Generator::new(seed, FINDS[n].world);
    let [x, z] = nearest([x, z + FINDS[n].south], |x, z| {
        let y = g.height(x, z);
        let flat = |[dx, dz]: [i32; 2]| (g.height(x + dx, z + dz) - y).abs() <= 1;
        (2.0..7.0).contains(&g.shore(x, z))
            && y >= -1
            && [[1, 0], [-1, 0], [0, 1], [0, -1]].into_iter().all(flat)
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
                assert!((2.0..7.0).contains(&g.shore(x, z)), "seed {seed}, {}: {x} {z}", find.name);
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
        assert_eq!((w.next(), w.tell(false)), (None, Some(ASKED)));
        assert_eq!((w.tell(false), w.next()), (Some(ASKED), None), "still no board");
        assert_eq!((w.tell(true), w.next(), w.tell(true)), (Some(HANGS), Some(0), None));
        assert_eq!(w.tell(false), None, "nothing to hang up");
        w.found = 6;
        assert_eq!(w.next(), None, "the lens comes first");
        assert_eq!(w.tell(false), Some(ASKED), "the board is gone");
        for find in &FINDS[..6] {
            assert!(!w.has_lens());
            assert_eq!(w.tell(true), Some(find.said));
        }
        assert!(w.has_lens() && w.has_compass() && w.has_bell());
        assert_eq!(w.next(), Some(6));
        w.found = 8;
        let last = [w.tell(true), w.tell(true), w.tell(true), w.tell(true)];
        assert_eq!(last, [Some(FINDS[6].said), Some(FINDS[7].said), Some(TRUDE), None]);
        assert_eq!((w, w.next()), (Wreck::after(8), None));
        // Whoever comes back after weeks still knows what it is about.
        assert!(
            FINDS
                .iter()
                .all(|f| f.text.contains("Marla") && f.text.contains("Welt +") | f.text.contains("Heimat"))
        );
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
