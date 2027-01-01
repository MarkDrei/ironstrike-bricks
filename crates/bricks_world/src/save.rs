//! Save format: text lines "key values". Unknown keys are skipped and missing ones keep their
//! default, so newer versions can add lines and still read old saves. The terrain is not saved, it
//! follows from the seed; only changed blocks are, 4 characters each.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::str::FromStr;

use crate::chest::Chest;
use crate::items::Slot;
use crate::residents::{PEOPLE, Resident};
use crate::showcase::SHOWCASE;
use crate::skills::SKILLS;
use crate::store::ChunkEdits;
use crate::story::{Goal, LETTERS, NARRATIONS, TALKS, letter_bits};
use crate::wreck::{DEEP, SHIP, Wreck};
use crate::{Block, ChunkPos, Inventory, Item, Needs, Parts, Skills, Story};

/// Changes per parallel world and chunk.
pub type Edits = BTreeMap<i32, HashMap<ChunkPos, ChunkEdits>>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Save {
    /// What the player calls this world; empty in older saves.
    pub name: String,
    /// When it was saved, in seconds since 1970.
    pub played: u64,
    pub seed: u64,
    /// Parallel world the player is in.
    pub world: i32,
    /// Feet position, yaw, pitch.
    pub player: Option<[f32; 5]>,
    pub hours: Option<f32>,
    /// The boat: x, z, yaw.
    pub boat: Option<[f32; 3]>,
    /// The player sits in the boat.
    pub aboard: bool,
    /// What the player carries in this world.
    pub inventory: Inventory,
    /// What waits in the others, and what is in the boat.
    pub away: BTreeMap<i32, Inventory>,
    pub chest: Chest,
    pub skills: Skills,
    pub needs: Needs,
    /// `None` in a new game (and in saves older than the story).
    pub story: Option<Story>,
    /// From before the camp at the beach was built of blocks (2026-12-30).
    pub old: bool,
    /// Board parts per parallel world.
    pub buildings: BTreeMap<i32, Parts>,
    pub residents: Vec<Resident>,
}

const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

impl Save {
    pub fn write(&self, edits: &Edits) -> String {
        let Self { name, played, seed, world, .. } = self;
        let mut out = format!("bricks 1\nname {name}\nplayed {played}\nseed {seed}\nworld {world}\n");
        let mut floats = |key: &str, values: &[f32]| {
            out += key;
            for v in values {
                let _ = write!(out, " {v}");
            }
            out.push('\n');
        };
        if let Some(p) = &self.player {
            floats("player", p);
        }
        if let Some(h) = self.hours {
            floats("hours", &[h]);
        }
        if let Some(b) = &self.boat {
            floats("boat", b);
        }
        floats("life", &[self.needs.life]);
        floats("needs", &[self.needs.food, self.needs.unease]);
        floats("strong", &[self.needs.strong]);
        if self.aboard {
            out += "aboard yes\n";
        }
        if let Some(s) = &self.story {
            // By name, so that new chapters can come in between.
            for (key, bits) in [("letters", s.found), ("done", s.done)] {
                let names = LETTERS.iter().enumerate().filter(|(i, _)| bits & 1 << i != 0);
                let names: Vec<_> = names.map(|(_, l)| l.id).collect();
                let _ = writeln!(out, "{key} {}", names.join(" "));
            }
            if s.visited {
                out += "visited yes\n";
            }
            if s.talks > 0 {
                let _ = writeln!(out, "heard {}", TALKS[s.talks - 1]);
            }
            for (key, bits) in [("met", s.met), ("moved", s.moved), ("arrived", s.arrived)]
                .into_iter()
                .filter(|(_, b)| *b != 0)
            {
                let names: Vec<_> = PEOPLE.iter().filter(|p| bits & p.who.bit() != 0).map(|p| p.id).collect();
                let _ = writeln!(out, "{key} {}", names.join(" "));
            }
            if s.housed {
                out += "housed yes\n";
            }
            let _ = writeln!(out, "party {}", s.party);
            let told = NARRATIONS.iter().enumerate().filter(|(i, _)| s.told & 1 << i != 0);
            let _ = writeln!(out, "told {}", told.map(|(_, n)| n.id).collect::<Vec<_>>().join(" "));
            let _ = writeln!(out, "sides {}", s.sides);
            let _ = writeln!(out, "seals {}", s.seals);
            for (key, w) in [("wreck", s.wreck), ("deep", s.deep)] {
                let _ = writeln!(out, "{key} {} {} {} {}", w.asked as u8, w.board as u8, w.found, w.hung);
            }
            if s.anchored {
                out += "anchored yes\n";
            }
            if s.key {
                out += "key yes\n";
            }
            let _ = writeln!(out, "painted {}", s.painted);
            let _ = writeln!(out, "signs {}", s.signs);
            let _ = writeln!(out, "linings {}", s.linings);
            let _ = writeln!(out, "active {}", s.active.map_or("-".into(), |g| g.id()));
        }
        for (i, slot) in self.inventory.slots.iter().enumerate() {
            if let Some((item, n)) = slot {
                let _ = writeln!(out, "item {i} {} {n}", item.id());
            }
        }
        for (world, bag) in &self.away {
            for (i, (item, n)) in bag.slots.iter().enumerate().filter_map(|(i, s)| Some((i, (*s)?))) {
                let _ = writeln!(out, "away {world} {i} {} {n}", item.id());
            }
        }
        for (i, (item, n)) in self.chest.iter().enumerate().filter_map(|(i, s)| Some((i, (*s)?))) {
            let _ = writeln!(out, "chest {i} {} {n}", item.id());
        }
        for ((_, id, ..), practice) in SKILLS.iter().zip(self.skills.0) {
            let _ = writeln!(out, "skill {id} {practice}");
        }
        // The showcase is built again on every visit.
        for r in &self.residents {
            let ([x, y, z], id) = (r.bed, r.who.person().id);
            let [happy, gift, away] = [r.happy, r.gift, r.away].map(i32::from);
            let _ = writeln!(out, "resident {id} {} {x} {y} {z} {happy} {gift} {away}", r.world);
        }
        for (world, parts) in self.buildings.iter().filter(|(w, _)| **w != SHOWCASE) {
            parts.write(*world, &mut out);
        }
        for (world, chunks) in edits.iter().filter(|(w, _)| **w != SHOWCASE) {
            for (p, blocks) in chunks {
                let _ = write!(out, "edits {world} {} {} {} ", p.x, p.y, p.z);
                for (&i, &b) in blocks {
                    let v = (i as u32) << 8 | b as u32;
                    out.extend([18, 12, 6, 0].map(|s| DIGITS[(v >> s) as usize & 63] as char));
                }
                out.push('\n');
            }
        }
        out
    }

    /// `None` if this is not a save or a damaged one.
    pub fn read(text: &str) -> Option<(Save, Edits)> {
        let mut lines = text.lines();
        if lines.next()? != "bricks 1" {
            return None;
        }
        let (mut save, mut edits) = (Save::default(), Edits::new());
        let mut narrated = false;
        for line in lines {
            let (key, rest) = line.split_once(' ')?;
            match key {
                "name" => save.name = rest.into(),
                "played" => save.played = rest.parse().ok()?,
                "seed" => save.seed = rest.parse().ok()?,
                "world" => save.world = rest.parse().ok()?,
                "player" => save.player = Some(numbers(rest)?),
                "hours" => save.hours = Some(rest.parse().ok()?),
                "boat" => save.boat = Some(numbers(rest)?),
                "aboard" => save.aboard = true,
                "life" => save.needs.life = rest.parse().ok()?,
                "strong" => save.needs.strong = rest.parse().ok()?,
                "needs" => [save.needs.food, save.needs.unease] = numbers(rest)?,
                "letters" => save.story.get_or_insert_default().found = letter_bits(rest.split(' ')),
                "done" => save.story.get_or_insert_default().done = letter_bits(rest.split(' ')),
                "visited" => save.story.get_or_insert_default().visited = true,
                "heard" => {
                    let last = TALKS.iter().position(|id| *id == rest);
                    save.story.get_or_insert_default().talks = last.map_or(0, |i| i + 1);
                }
                "met" => save.story.get_or_insert_default().met = who_bits(rest),
                "moved" => save.story.get_or_insert_default().moved = who_bits(rest),
                "arrived" => save.story.get_or_insert_default().arrived = who_bits(rest),
                "housed" => save.story.get_or_insert_default().housed = true,
                "told" => {
                    narrated = true;
                    let has = |n: &str| rest.split(' ').any(|id| id == n);
                    let bits = NARRATIONS.iter().enumerate().filter(|(_, n)| has(n.id));
                    save.story.get_or_insert_default().told = bits.fold(0, |all, (i, _)| all | 1 << i);
                }
                "party" => save.story.get_or_insert_default().party = rest.parse().ok()?,
                // Until 2026-12-29: numbers of the first six letters and four talks.
                "story" => {
                    let [found, done, visited] = numbers::<u32, 3>(rest)?;
                    let found = (1 << found.min(6)) - 1;
                    save.old = true;
                    save.story = Some(Story {
                        found,
                        done: done & 63,
                        visited: visited != 0,
                        active: None,
                        ..Story::default()
                    });
                }
                "talks" => {
                    save.story.get_or_insert_default().talks = rest.parse::<usize>().ok()?.min(4);
                }
                "sides" => save.story.get_or_insert_default().sides = rest.parse().ok()?,
                "anchored" => save.story.get_or_insert_default().anchored = true,
                "key" => save.story.get_or_insert_default().key = true,
                "wreck" | "deep" => {
                    let n: Vec<usize> = rest.split(' ').map(|v| v.parse().ok()).collect::<Option<_>>()?;
                    let &[asked, board, found, hung] = &n[..] else { return None };
                    let story = save.story.get_or_insert_default();
                    let (line, state) =
                        if key == "deep" { (DEEP, &mut story.deep) } else { (SHIP, &mut story.wreck) };
                    let found = found.min(line.finds().len());
                    *state = Wreck { asked: asked != 0, board: board != 0, found, hung };
                }
                "seals" => save.story.get_or_insert_default().seals = rest.parse().ok()?,
                "painted" => save.story.get_or_insert_default().painted = rest.parse().ok()?,
                "signs" => save.story.get_or_insert_default().signs = rest.parse().ok()?,
                "linings" => save.story.get_or_insert_default().linings = rest.parse().ok()?,
                "active" => save.story.get_or_insert_default().active = Goal::from_id(rest),
                "item" => fill(&mut save.inventory.slots, rest)?,
                "chest" => fill(&mut save.chest, rest)?,
                "away" => {
                    let (world, rest) = rest.split_once(' ')?;
                    fill(&mut save.away.entry(world.parse().ok()?).or_default().slots, rest)?;
                }
                "skill" => {
                    let (id, practice) = rest.split_once(' ')?;
                    if let Some(i) = SKILLS.iter().position(|s| s.1 == id) {
                        save.skills.0[i] = practice.parse().ok()?;
                    }
                }
                "resident" => {
                    let (id, rest) = rest.split_once(' ')?;
                    let [world, x, y, z, happy, gift, away] = numbers::<i32, 7>(rest)?;
                    let [happy, gift, mut away] = [happy, gift, away].map(|v| v != 0);
                    // Until 2026-12-31 these two could live below; now they look for a home above.
                    away |= world < 0 && ["marla", "bolko"].contains(&id);
                    if let Some(p) = PEOPLE.iter().find(|p| p.id == id) {
                        let bed = [x, y, z];
                        save.residents.push(Resident { who: p.who, world, bed, happy, gift, away });
                    }
                }
                "part" => {
                    let (world, slot, part) = Parts::read(rest)?;
                    save.buildings.entry(world).or_default().0.insert(slot, part);
                }
                "edits" => {
                    let (place, blocks) = rest.rsplit_once(' ')?;
                    let [world, x, y, z] = numbers(place)?;
                    let chunk = edits.entry(world).or_default().entry(ChunkPos::new(x, y, z)).or_default();
                    for four in blocks.as_bytes().chunks(4) {
                        let v = four.iter().try_fold(0u32, |v, c| {
                            Some(v << 6 | DIGITS.iter().position(|d| d == c)? as u32)
                        })?;
                        if four.len() < 4 || v >> 8 >= 1 << 15 {
                            return None;
                        }
                        chunk.insert((v >> 8) as u16, Block::from_number(v as u8)?);
                    }
                }
                _ => {}
            }
        }
        // From the time when everybody knew how to make a hammer. Without any part there is no door
        // either, so nobody could move in to teach it.
        let old = save.old && (save.buildings.is_empty() || save.inventory.count(Item::Hammer) > 0);
        if let Some(story) = save.story.as_mut().filter(|_| old) {
            story.sides |= 1;
        }
        // From the time before the narrator.
        if let Some(story) = save.story.as_mut().filter(|_| !narrated) {
            story.skip_narrations();
        }
        Some((save, edits))
    }

    /// Only name, time and seed: quick, for the list of worlds.
    pub fn head(text: &str) -> Option<(String, u64, u64)> {
        let (mut name, mut played, mut seed) = (String::new(), 0, None);
        for line in text.strip_prefix("bricks 1\n")?.lines().take(4) {
            match line.split_once(' ')? {
                ("name", rest) => name = rest.into(),
                ("played", rest) => played = rest.parse().ok()?,
                ("seed", rest) => seed = Some(rest.parse().ok()?),
                _ => {}
            }
        }
        Some((name, played, seed?))
    }

    /// The same save with another name.
    pub fn renamed(text: &str, name: &str) -> String {
        let mut lines = text.lines().filter(|l| !l.starts_with("name "));
        let first = lines.next().unwrap_or_default();
        let rest: String = lines.flat_map(|l| [l, "\n"]).collect();
        format!("{first}\nname {name}\n{rest}")
    }
}

/// Reads "slot item number".
fn fill(slots: &mut [Slot], text: &str) -> Option<()> {
    let [slot, id, n] = text.split(' ').collect::<Vec<_>>().try_into().ok()?;
    *slots.get_mut(slot.parse::<usize>().ok()?)? = Item::from_id(id).zip(n.parse().ok());
    Some(())
}

/// One bit for each of these residents.
fn who_bits(ids: &str) -> u32 {
    PEOPLE.iter().filter(|p| ids.split(' ').any(|id| id == p.id)).fold(0, |all, p| all | p.who.bit())
}

/// Exactly N numbers separated by spaces.
fn numbers<T: FromStr, const N: usize>(text: &str) -> Option<[T; N]> {
    let v: Option<Vec<T>> = text.split(' ').map(|n| n.parse().ok()).collect();
    v?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parts::{self, Kind, Layer, Part};
    use crate::residents::Who;

    fn example() -> (Save, Edits) {
        let mut inventory = Inventory::default();
        inventory.add(Item::Boat, 2);
        inventory.add(Item::Block(Block::Wood), 120);
        let slot = parts::Slot { at: [-2, 5, 7], layer: Layer::EdgeZ };
        let part = Part { kind: Kind::Door, turn: 0, open: true, paint: 1 };
        let save = Save {
            name: "Fietes Bucht ä 2".into(),
            played: 1_800_000_000,
            away: BTreeMap::from([(0, inventory.clone()), (3, inventory.clone())]),
            chest: [None, Some((Item::Berries, 7)), None],
            inventory,
            needs: Needs { life: 80.0, food: 42.5, unease: 7.0, strong: 31.5, ..Needs::default() },
            skills: Skills([1.5, 0.0, 77.25, 1e4, 0.0, 3.0, 0.5, 2.0]),
            seed: u64::MAX - 5,
            story: Some(Story {
                found: 0b1000011,
                done: 5,
                visited: true,
                talks: 2,
                sides: 1,
                linings: 9,
                met: 5,
                moved: 4,
                arrived: 6,
                housed: true,
                party: 3,
                fire_lacks: 0,
                grove: false,
                below: false,
                told: 0b1011,
                seals: 0b101,
                wreck: Wreck { asked: true, board: true, found: 3, hung: 2 },
                deep: Wreck { asked: true, board: true, found: 2, hung: 1 },
                anchored: true,
                key: true,
                painted: 0b10,
                signs: 2,
                led: false,
                hungry: false,
                emptied: false,
                refilled: false,
                trail: None,
                active: Some(Goal::House),
            }),
            old: false,
            world: -2,
            player: Some([1.5, -0.25, 100_000.1, 0.6, -0.15]),
            hours: Some(13.37),
            boat: Some([3.0, -4.5, 0.1]),
            aboard: true,
            residents: vec![Resident {
                happy: true,
                away: true,
                ..Resident::new(PEOPLE[1].who, -2, [-7, 3, 90])
            }],
            buildings: BTreeMap::from([(-1, Parts(BTreeMap::from([(slot, part)])))]),
        };
        let mut edits = Edits::new();
        let blocks = ChunkEdits::from([(0, Block::Air), (32767, Block::Ash), (4242, Block::Wood)]);
        edits.entry(-2).or_default().insert(ChunkPos::new(-7, -2, 9), blocks);
        edits.entry(0).or_default().insert(ChunkPos::new(0, 4, 0), ChunkEdits::from([(77, Block::Water)]));
        (save, edits)
    }

    #[test]
    fn round_trip() {
        let (save, edits) = example();
        assert_eq!(Save::read(&save.write(&edits)), Some((save, edits)));
    }

    #[test]
    fn worlds_are_listed_and_renamed_without_reading_all() {
        let (mut save, edits) = example();
        let text = save.write(&edits);
        assert_eq!(Save::head(&text), Some((save.name.clone(), save.played, save.seed)));
        save.name = "Anders".into();
        assert_eq!(Save::read(&Save::renamed(&text, "Anders")), Some((save, edits)));
        // From before there were names.
        let old = "bricks 1\nseed 7\nworld 0\n";
        assert_eq!(Save::head(old), Some((String::new(), 0, 7)));
        assert_eq!(Save::head(&Save::renamed(old, "Alt")), Some(("Alt".into(), 0, 7)));
        assert_eq!(Save::head("etwas anderes"), None);
    }

    #[test]
    fn marla_and_bolko_leave_the_worlds_below() {
        let (mut save, edits) = example();
        let lives = |who, world| Resident::new(who, world, [1, 2, 3]);
        save.residents = vec![lives(Who::Bolko, -1), lives(Who::Bolko, 0), lives(Who::Iron, -1)];
        let (read, _) = Save::read(&save.write(&edits)).unwrap();
        assert_eq!(read.residents.iter().map(|r| r.away).collect::<Vec<_>>(), [true, false, false]);
    }

    #[test]
    fn unknown_lines_are_skipped_and_damage_is_noticed() {
        let (save, edits) = example();
        let text = save.write(&edits);
        assert_eq!(Save::read(&(text.clone() + "airship 1 2 3\n")), Some((save, edits)));
        assert_eq!(Save::read(""), None);
        assert_eq!(Save::read("something else"), None);
        assert_eq!(Save::read(&text[..text.len() - 2]), None);
    }

    #[test]
    fn old_saves_know_how_to_make_a_hammer() {
        let door = crate::parts::part(Kind::Door);
        let slot = parts::Slot { at: [0, 1, 0], layer: Layer::EdgeX };
        let sides = |parts: &[(parts::Slot, Part)], item: Option<Item>| {
            let mut save = Save { story: Some(Story::default()), ..Save::default() };
            if !parts.is_empty() {
                save.buildings.insert(0, Parts(parts.iter().copied().collect()));
            }
            if let Some(i) = item {
                save.inventory.add(i, 1);
            }
            // As it was written then.
            let text = save.write(&Edits::new());
            let new = Save::read(&text).unwrap().0;
            assert_eq!((new.old, new.story.unwrap().sides), (false, 0), "a new game never knows it");
            Save::read(&text.replace("\nletters \n", "\nstory 0 0 0\n").replace("\ndone \n", "\n"))
                .unwrap()
                .0
                .story
                .unwrap()
                .sides
        };
        assert_eq!(sides(&[(slot, door)], None), 0, "a new game");
        assert_eq!(sides(&[(slot, door)], Some(Item::Hammer)), 1);
        assert_eq!(sides(&[], None), 1, "no door to begin with");
    }

    #[test]
    fn older_progress_in_the_story_is_kept() {
        let (save, _) = Save::read("bricks 1\nseed 1\nstory 6 63 1\ntalks 9\n").expect("a save");
        let story = save.story.expect("a story");
        assert_eq!((story.found, story.done, story.visited, story.talks), (63, 63, true, 4));
        assert_eq!((story.narration(0), story.narration(1)), (None, None), "all of that is long ago");
    }
}
