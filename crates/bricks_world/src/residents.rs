//! Residents: people who move in by themselves where the player builds a home (`rooms.rs`). Who wants
//! to live where, what they wish for and what they offer.

use std::collections::{BTreeMap, VecDeque};

use crate::items::{Material as M, Tool as T};
use crate::parts::{Aabb, Kind, boxes};
use crate::rooms::Home;
use crate::wreck::BOARD_SPACE;
use crate::{Block, Inventory, Item, Story, World};

/// Residents stay this close to their bed.
const ROAM: i32 = 8;
const SIDES: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];

type Cell = [i32; 3];

/// A home as the one who sleeps in this bed sees it.
#[derive(Clone, Debug, Default)]
pub struct Place {
    pub home: Home,
    /// Where one can walk from the bed: height of the floor, and the cells beside it.
    pub floor: BTreeMap<Cell, (f32, Vec<Cell>)>,
    /// Where somebody comes in.
    pub entry: Option<Cell>,
    windows: bool,
    workbench: bool,
    /// Marla's board hangs here.
    pub board: bool,
    /// A light outside, next to a door.
    entrance_lit: bool,
    /// Not in the gloom of the worlds below.
    pub peaceful: bool,
}

/// The space that somebody takes who walks from one point to another.
fn space(a: [f32; 3], b: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let (low, high) = ([-0.28, 0.1, -0.28], [0.28, 1.75, 0.28]);
    (std::array::from_fn(|i| a[i].min(b[i]) + low[i]), std::array::from_fn(|i| a[i].max(b[i]) + high[i]))
}

/// Middle of a cell, at this height.
pub fn feet([x, _, z]: Cell, height: f32) -> [f32; 3] {
    [x as f32 + 0.5, height, z as f32 + 0.5]
}

impl World {
    /// Height of the floor where a person fits into a cell.
    fn footing(&self, cell @ [x, y, z]: Cell, parts: &[Aabb]) -> Option<f32> {
        if [y, y + 1].iter().any(|&y| self.block(x, y, z) != Some(Block::Air)) {
            return None;
        }
        let at = feet(cell, y as f32);
        let ([x0, _, z0], [x1, _, z1]) = space(at, at);
        let under = parts.iter().filter(|b| b.overlaps([x0, at[1] - 0.05, z0], [x1, at[1] + 0.2, z1]));
        let boards = under.map(|b| b.max[1]).filter(|top| *top < at[1] + 0.2).max_by(f32::total_cmp);
        let ground = self.block(x, y - 1, z).is_some_and(|b| b.is_cube() && b.is_solid());
        let height = boards.or(ground.then_some(at[1]))?;
        self.is_way(cell, height, cell, height, parts).then_some(height)
    }

    fn is_way(&self, a: Cell, ha: f32, b: Cell, hb: f32, parts: &[Aabb]) -> bool {
        let (min, max) = space(feet(a, ha), feet(b, hb));
        !parts.iter().any(|b| b.overlaps(min, max))
    }

    /// The home around a bed.
    pub fn place(&self, bed @ [x, y, z]: Cell) -> Option<Place> {
        let middle = feet(bed, y as f32);
        let home = self.home(middle, &[])?;
        let near = self.parts().boxes_near([middle[0], middle[1] + 1.0, middle[2]], ROAM as f32 + 1.0);
        let mut floor = BTreeMap::new();
        // From beside the bed as far as the feet carry.
        let beside = (-2..=2).flat_map(|dx| (-2..=2).map(move |dz| [x + dx, y, z + dz]));
        let mut start: Vec<Cell> = beside.filter(|c| home.cells.contains(c)).collect();
        start.sort_by_key(|c| (c[0] - x).abs() + (c[2] - z).abs());
        let start = start.into_iter().find_map(|c| Some((c, self.footing(c, &near)?)));
        let mut todo = VecDeque::from_iter(start);
        while let Some((c, height)) = todo.pop_front() {
            if floor.contains_key(&c) {
                continue;
            }
            let mut ways = Vec::new();
            for [dx, dz] in SIDES {
                let next = [c[0] + dx, y, c[2] + dz];
                let far = (next[0] - x).abs().max((next[2] - z).abs()) > ROAM;
                if !far
                    && home.cells.contains(&next)
                    && let Some(there) = self.footing(next, &near)
                    && self.is_way(c, height, next, there, &near)
                {
                    ways.push(next);
                    todo.push_back((next, there));
                }
            }
            floor.insert(c, (height, ways));
        }

        let is = |[x, y, z]: Cell, block| self.block(x, y, z) == Some(block);
        // Every way in, one metre above its floor.
        let mut doors: Vec<Cell> = home.doorways.iter().map(|&[x, y, z]| [x, y + 1, z]).collect();
        let mut place = Place {
            peaceful: self.generator.world >= 0 || self.peace.depth([middle[0], middle[2]]) > 0.0,
            board: home.cells.iter().any(|&c| is(c, Block::Board)),
            workbench: home.cells.iter().any(|&c| is(c, Block::Workbench)),
            floor,
            ..Default::default()
        };
        for (slot, part) in self.parts().beside(middle, 48.0) {
            let window = matches!(part.kind, Kind::Window | Kind::RoundWindow);
            if !window && !part.kind.is_door() {
                continue;
            }
            // The middle of the part, one metre above its floor.
            let all = boxes(slot, part);
            let mean = |a: usize| {
                all.iter().map(|b| (b.min[a] + b.max[a]) / 2.0).sum::<f32>() / all.len().max(1) as f32
            };
            let [px, py, pz] = [mean(0).floor() as i32, slot.at[1] + 1, mean(2).floor() as i32];
            let mut around = (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| [px + dx, py, pz + dz]));
            if !around.any(|c| home.cells.contains(&c)) {
                continue;
            }
            place.windows |= window;
            if part.kind.is_door() {
                doors.push([px, py, pz]);
            }
        }
        for [px, py, pz] in doors {
            place.entrance_lit |= (-3..=3)
                .flat_map(|dx| (-3..=3).map(move |dz| [px + dx, pz + dz]))
                .flat_map(|[x, z]| (-1..=2).map(move |up| [x, py + up, z]))
                .any(|c| (is(c, Block::Torch) || is(c, Block::Glowcap)) && !home.cells.contains(&c));
            let far = |c: &Cell| (c[0] - px).pow(2) + (c[2] - pz).pow(2);
            place.entry = place.floor.keys().copied().chain(place.entry).min_by_key(far);
        }
        place.home = home;
        Some(place)
    }

    /// Heads of all beds in this world whose surroundings are loaded.
    pub fn beds(&self) -> Vec<Cell> {
        self.placed(Block::BedHead)
    }

    /// The same for any block that only the player sets.
    pub fn placed(&self, block: Block) -> Vec<Cell> {
        let around = |x: i32, z: i32| (-1..=1).all(|a| (-1..=1).all(|b| self.is_loaded([x + a, z + b])));
        let size = crate::CHUNK_SIZE as i32;
        let mut all = self.placed_in(self.generator.world, block);
        all.retain(|[x, _, z]| around(x.div_euclid(size), z.div_euclid(size)));
        all
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Who {
    Marla,
    Bolko,
    Nimm,
    /// The first of Nimm's siblings, found in the mine (`ruins.rs`).
    Lumm,
    /// The second, in the painted cave.
    Fenn,
    /// The third, in the singing ice.
    Ilk,
    /// Marla's mirror image: for her the shipwreck ended worse (user decision 2026-12-31). Lives below home only.
    Mirror,
    /// Bolko's: the one project he finished is himself (`iron.rs`). Lives below home only too.
    Iron,
    /// Lives alone in the woods of home, in a house of his own (`korbin.rs`).
    Korbin,
    /// His mirror image, hungry and grim, in the same place below (`hunt.rs`).
    Hunter,
    /// Knut Ballast, who lines the chest of the boat, and his mirror image below (`knut.rs`).
    Smuggler,
    Pirate,
}

/// What a resident asks for once living there.
#[derive(Debug, PartialEq)]
pub enum Wish {
    EntranceTorch,
    Window,
    Bring(&'static [(Item, u32)]),
}

/// Give the first, get the second.
pub type Trade = ((Item, u32), (Item, u32));

pub struct Person {
    pub who: Who,
    pub id: &'static str,
    pub name: &'static str,
    /// At the fire: greeting and what is needed, a reminder, at the party, and the note in the log book.
    pub seeks: [&'static str; 2],
    pub again: &'static str,
    pub party: &'static str,
    pub needs: &'static str,
    /// Said when moving in.
    pub hello: &'static str,
    pub wish: Wish,
    /// How the wish is told, and the words when it is fulfilled.
    pub asks: &'static str,
    pub thanks: &'static str,
    pub reward: (Item, u32),
    /// Small talk before and after the wish is fulfilled.
    pub talk: [&'static [&'static str]; 2],
    /// Offered after the wish is fulfilled.
    pub trades: &'static [Trade],
    /// A present every morning, after the wish.
    pub gift: Option<(Item, u32)>,
}

const PLANKS: Item = Item::Block(Block::Planks);
const GRANITE: Item = Item::Block(Block::Granite);

/// Nimm's words with a present, and when moving below.
pub const GIFT: &str = "Das ist für dich.";
pub const STAYS: &str = "Ein Himmel. Hier unten. ... Nimm bleibt.";

/// The most demanding first: who moves in depends on what is in the house.
pub const PEOPLE: [Person; 12] = [
    Person {
        who: Who::Korbin,
        id: "korbin",
        name: "Korbin",
        // What he wants is in `korbin.rs`; he never moves in.
        seeks: ["", ""],
        again: "",
        party: "Zehn Minuten sind um. ... Ich bleibe noch zehn.",
        needs: "",
        hello: "",
        wish: Wish::EntranceTorch,
        asks: "",
        thanks: "",
        reward: (PLANKS, 0),
        talk: [
            &[],
            &[
                "Du bist noch da. Das ist in Ordnung.",
                "Gerda lässt grüßen. Sie hat vier Äpfel gezählt. Ich sage nichts dazu.",
                "Ottokar hat geblüht. Nur kurz. Er wollte nicht, dass es jemand erfährt.",
            ],
        ],
        trades: &[],
        gift: None,
    },
    Person {
        who: Who::Hunter,
        id: "jaeger",
        name: "Korbin",
        // What he wants is in `hunt.rs`; he never moves in.
        seeks: ["", ""],
        again: "",
        party: "",
        needs: "",
        hello: "",
        wish: Wish::EntranceTorch,
        asks: "",
        thanks: "",
        reward: (PLANKS, 0),
        talk: [
            &[],
            &[
                "Ich habe heute eine Made freigelassen. Man wird weich.",
                "Nimm nur, was du auch isst. Ich weiß, wovon ich rede.",
                "Wenn du irgendwo einen Samen findest, zeig ihn mir nicht. ... Doch. Zeig ihn mir.",
            ],
        ],
        trades: &[],
        gift: None,
    },
    Person {
        who: Who::Smuggler,
        id: "knut",
        name: "Knut",
        // What he wants is in `knut.rs`; he never moves in.
        seeks: ["", ""],
        again: "",
        party: "",
        needs: "",
        hello: "",
        wish: Wish::EntranceTorch,
        asks: "",
        thanks: "",
        reward: (PLANKS, 0),
        talk: [
            &[],
            &[
                "Schönes Wetter zum Schmuggeln. Ich meine: zum Angeln.",
                "In der linken Tasche ist Tee, in der rechten auch. In der dritten ist ein Geheimnis. Es ist Tee.",
                "Wenn dich jemand nach mir fragt: Ich bin ein Schrank.",
            ],
        ],
        trades: &[],
        gift: None,
    },
    Person {
        who: Who::Pirate,
        id: "pirat",
        name: "Knut",
        // What he wants is in `knut.rs`; he never moves in.
        seeks: ["", ""],
        again: "",
        party: "",
        needs: "",
        hello: "",
        wish: Wish::EntranceTorch,
        asks: "",
        thanks: "",
        reward: (PLANKS, 0),
        talk: [
            &[],
            &[
                "Ich habe gestern einen Löffel über Bord geworfen. Das Schiff hat sich bewegt! Einen Fingerbreit. Morgen werfe ich eine Gabel.",
                "Viertausendzweihundertzehn. ... Der Löffel fehlt mir. Aber nur ein bisschen.",
                "Du nimmst nichts mit und kommst trotzdem wieder. Das verstehe ich nicht. ... Bleib ruhig noch.",
            ],
        ],
        trades: &[],
        gift: None,
    },
    Person {
        who: Who::Mirror,
        id: "mirror",
        name: "Die andere Marla",
        // Never sits at the fire.
        seeks: ["", ""],
        again: "",
        party: "",
        needs: "",
        hello: "Ein Haus. Für mich? ... Dann stelle ich die Krücken mal in die Ecke.",
        wish: Wish::EntranceTorch,
        asks: "Häng eine Fackel draußen an den Eingang, ja? Mit Krücken ist jeder Stein im Dunkeln ein Berg.",
        thanks: "Ein Licht am Eingang. ... Lass es brennen. Ich mache keins mehr aus. Hier, Treibholz. Es ist von meinem Schiff.",
        reward: (PLANKS, 16),
        talk: [
            &["Ich heiße Marla. Ich hatte mal ein Schiff. Jetzt habe ich zwei Krücken."],
            &[
                "Ich heiße Marla. Ich hatte mal ein Schiff. Jetzt habe ich zwei Krücken.",
                "Mein linkes Bein hat das Meer behalten. Ich habe nicht danach gefragt.",
                "Andere sagen, das Meer schuldet ihnen etwas. Bei mir ist es andersherum.",
                "Der Himmelsbaum macht es hell hier. Daran muss ich mich erst gewöhnen.",
            ],
        ],
        trades: &[],
        gift: None,
    },
    Person {
        who: Who::Iron,
        id: "iron",
        name: "Der andere Bolko",
        // Said where he stood still.
        seeks: [
            "Klick. ... Danke. Ich stand hier vier Jahre, zwei Monate und neun Tage. Ich bin Bolko. Ich habe alles fertig \
             gebaut. Zuletzt mich.",
            "Ich brauche ein Haus unter einem Himmelsbaum, mit Bett, Licht und Werkbank. Das Bett ist Gewohnheit. Ich schlafe \
             nicht mehr.",
        ],
        again: "",
        party: "",
        needs: "Der andere Bolko steht in Welt -1 am Fluss. Er braucht dort ein Haus unter einem Himmelsbaum, mit Bett, Licht und \
                Werkbank.",
        hello: "Bett, Licht, Werkbank. Alles vorhanden. Ich ziehe ein.",
        wish: Wish::Bring(&[(Item::Tallow, 4)]),
        asks: "Mein linkes Knie quietscht. Bring mir 4 Talg.",
        thanks: "Kein Quietschen mehr. Jetzt höre ich wieder, wie es in mir tickt.",
        reward: (Item::Tool(T::Sword, M::Copper), 1),
        talk: [
            &["Ich vergesse nichts mehr. Das war der Plan. Es war kein guter Plan."],
            &[
                "Ich vergesse nichts mehr. Das war der Plan. Es war kein guter Plan.",
                "Alles hier ist fertig. Mir fällt nur nichts Neues mehr ein.",
                "Zieh mich bitte ab und zu auf. Drei Umdrehungen. Nicht vier.",
                "Der Arm war zuerst dran. Dann das Bein. Dann wusste ich nicht, wie man aufhört.",
            ],
        ],
        // Only what enemies leave behind counts for him.
        trades: &[
            ((Item::SkyShard, 6), (Item::Tool(T::Sword, M::Iron), 1)),
            ((Item::ToughRoot, 5), (Item::Tool(T::Axe, M::Iron), 1)),
            ((Item::BogPearl, 4), (Item::Tool(T::Shovel, M::Iron), 1)),
            ((Item::StoneHeart, 4), (Item::Tool(T::Pickaxe, M::Silver), 1)),
        ],
        gift: None,
    },
    Person {
        who: Who::Lumm,
        id: "lumm",
        name: "Lumm",
        seeks: [
            "Luft! Und oben ist sogar ein Rand am Dunkel. Danke! Ich bin Lumm. Ich gehe immer vor. Diesmal ist der Berg \
             hinter mir zugefallen. Fenn und Ilk waren schon weiter unten. Fenn malt überall Zeichen hin, die finden wir.",
            "Nimm lebt? Und unter einem Himmel? Da will ich hin! Bau mir ein Haus unter einem Himmelsbaum, mit Bett und \
             Licht. Ich warte hier am Feuer. Wegrennen habe ich genug geübt.",
        ],
        again: "Ich passe auf das Feuer auf. Sobald unter dem Himmelsbaum ein Bett frei ist, bin ich da.",
        party: "Ein Fest! Ich tanze vor, ihr macht nach.",
        needs: "Lumm wartet am Feuer vor dem Bergwerk in Welt -2 und möchte zu Nimm: ein Haus mit Bett und Licht unter einem \
                Himmelsbaum, unterhalb der Heimat.",
        hello: "Das ist er? Der ganze Himmel? Ich gehe schon mal vor. Ach nein. Ich bleibe!",
        wish: Wish::Bring(&[(Item::Block(Block::Torch), 8)]),
        asks: "Bring mir 8 Fackeln, ja? Ich gehe nie wieder irgendwo vor, ohne dass hinter mir Licht ist.",
        thanks: "Acht! Eine für jede Hand und sechs zum Angeben. Hier, behauene Steine aus der Festung. Ich weiß jetzt, wie das \
                 geht. Ich hatte Zeit.",
        reward: (Item::Block(Block::Ashlar), 16),
        talk: [
            &[
                "Ich habe geklopft. Dreimal, Pause, dreimal. Der Berg hat nie geantwortet. Du schon.",
                "Nimm hat sich früher hinter mir versteckt. Jetzt hat Nimm ein Haus. Ich bin stolz und etwas neidisch.",
            ],
            &[
                "Wer vorgeht, sieht alles zuerst. Auch die Wand.",
                "Fenn malt, wenn Fenn Angst hat. Such nach Bildern, dann findest du Fenn.",
                "Ilk summt. Immer. Wenn es irgendwo summt und keine Mücke ist, ruf mich.",
                "Meine Stirnlampe leuchtet wieder. Ich glaube, sie mag den Himmel.",
            ],
        ],
        trades: &[
            ((Item::Block(Block::Stone), 12), (Item::Block(Block::Ashlar), 12)),
            ((Item::Block(Block::Slate), 8), (Item::Block(Block::Darkstone), 8)),
            ((Item::Block(Block::Sandstone), 10), (Item::Block(Block::Sunstone), 10)),
        ],
        gift: None,
    },
    Person {
        who: Who::Fenn,
        id: "fenn",
        name: "Fenn",
        seeks: [
            "So viel Weiß. Da passt noch viel drauf. Ich bin Fenn. Danke, dass du meine Bilder gelesen hast. Ilk ist weitergegangen, \
             immer dem Summen nach. Ich war zu langsam. Ich musste noch etwas fertig malen.",
            "Lumm wohnt bei Nimm? Unter einem Himmel? Ich habe nur noch Schwarz und Blau, für einen Himmel reicht das nicht. Baust \
             du mir dort ein Haus mit Bett und Licht? Ich warte hier und male das Feuer.",
        ],
        again: "Das Feuer hält nie still. Es ist mein schwierigstes Modell. Sobald ein Bett frei ist, komme ich.",
        party: "Bleibt alle so stehen! Nein, nicht so. So wie eben.",
        needs: "Fenn wartet am Feuer vor der gemalten Höhle in Welt -3 und möchte zu Nimm und Lumm: ein Haus mit Bett und Licht unter \
                einem Himmelsbaum, unterhalb der Heimat.",
        hello: "Diese Wände! Alle leer! Ich verspreche nichts.",
        wish: Wish::Bring(&[(Item::Berries, 6), (Item::Block(Block::Glowcap), 3)]),
        asks: "Mir fehlt Farbe. 6 Beeren für Violett und 3 Leuchtpilze für alles, was leuchten soll. Bringst du mir welche?",
        thanks: "Das ist das schönste Violett, das ich je fast gegessen hätte. Hier, die Steine habe ich angemalt. Es hält ewig. Ich \
                 habe es an Lumms Stiefeln ausprobiert.",
        reward: (Item::Block(Block::Redstone), 16),
        talk: [
            &[
                "In der Höhle war es dunkel. Da habe ich mir Türen gemalt. Man fühlt sich gleich weniger eingesperrt.",
                "Zähl immer die Hände. Vier heißt: Hier sind wir richtig.",
            ],
            &[
                "Lumm sagt, ich male Lumm zu klein. Ich male nur, was ich sehe.",
                "Früher habe ich gemalt, wenn ich Angst hatte. Jetzt male ich trotzdem. Merkwürdig.",
                "Ganz hinten in der Höhle ist ein Hammer in einem Stern. Den habe ich nicht erfunden. Den habe ich gesehen.",
                "Der Himmel hat jeden Abend eine andere Farbe. Wer soll denn da fertig werden?",
            ],
        ],
        trades: &[
            ((Item::Block(Block::Ashlar), 10), (Item::Block(Block::Redstone), 10)),
            ((Item::Block(Block::Stone), 10), (Item::Block(Block::Mossstone), 10)),
            ((Item::Berries, 4), (Item::Block(Block::Glowcap), 2)),
        ],
        gift: None,
    },
    Person {
        who: Who::Ilk,
        id: "ilk",
        name: "Ilk",
        seeks: [
            "Hier draußen klingt alles größer. Ich bin Ilk. Danke fürs Mitsingen! Das Eis in der Halle hat mir immer geantwortet, aber \
             allein bin ich nie bis zum Ende des Liedes gekommen. Es braucht eine zweite Stimme.",
            "Nimm, Lumm und Fenn wohnen zusammen unter einem Himmelsbaum? Dann fehle nur noch ich! Baust du mir dort ein Haus mit Bett \
             und Licht? Ich warte hier am Feuer und summe.",
        ],
        again: "Das Feuer knistert im Takt. Fast. Sobald unter dem Himmelsbaum ein Bett frei ist, komme ich.",
        party: "Ich singe! Nimm, du darfst dir die Ohren zuhalten.",
        needs: "Ilk wartet am Feuer vor der singenden Halle in Welt -4 und möchte zu Nimm, Lumm und Fenn: ein Haus mit Bett und Licht \
                unter einem Himmelsbaum, unterhalb der Heimat.",
        hello: "Hör mal, wie das hier hallt! Gar nicht. Wie gemütlich!",
        wish: Wish::Bring(&[(PLANKS, 6), (Item::Stick, 4)]),
        asks: "Ich möchte eine Trommel bauen. Dafür brauche ich 6 Bretter und 4 Stöcke. Lumm hat sich schon Moos in die Ohren gesteckt.",
        thanks: "Bumm! Hörst du? Genau der Ton hat gefehlt. Hier, kleine Kristalle aus der Eishalle. Singen können sie noch nicht. Sie üben.",
        reward: (Item::Block(Block::CrystalBlue), 6),
        talk: [
            &[
                "Nimm, Lumm und Fenn reden alle gleichzeitig. Das ist auch eine Art Lied.",
                "Ich höre dich schon, wenn du noch im Boot sitzt. Dein Ruder ist ein bisschen verstimmt.",
            ],
            &[
                "Die Himmelsfresser sind taub. Ich bin einmal singend an einem vorbeigegangen. Er schlief. Ich glaube, er träumte von Licht.",
                "Wer im Dunkeln singt, den finden nur Freunde. Du bist der Beweis.",
                "Das Eis in der Halle von Welt -4 singt jetzt allein weiter. Es hat lange genug geübt.",
                "Lumm klopft, Fenn malt, Nimm zählt Fackeln. Ich summe. Jetzt weißt du immer, wer gerade Angst hat.",
            ],
        ],
        trades: &[
            ((Item::Berries, 6), (Item::Block(Block::CrystalRose), 2)),
            ((Item::Block(Block::Glowcap), 3), (Item::Block(Block::CrystalMint), 3)),
            ((Item::Block(Block::Ice), 12), (Item::Block(Block::CrystalBlue), 3)),
        ],
        gift: None,
    },
    Person {
        who: Who::Nimm,
        id: "nimm",
        name: "Nimm",
        seeks: [
            "... Nicht erschrecken. Nimm sitzt nur hier. Nimm ist nicht allein losgegangen. ... Nur allein \
             angekommen.",
            "Du warst woanders. Nimm riecht das. ... Gibt es bei dir ein Haus mit viel Licht? Vier Lichter. Dann hat \
             die Dunkelheit keinen Platz zum Sitzen.",
        ],
        again: "Nimm wartet auf ein helles Haus. Nimm kann das gut.",
        party: "So viele Stimmen. Und keine davon ist eine Fackel.",
        needs: "Nimm sucht ein helles Haus: Wände, Dach, eine Tür oder einen Durchgang, ein Bett und vier Lichter. \
                Wo es steht, ist egal.",
        hello: "... hell. Hier ist es hell. Darf Nimm bleiben?",
        wish: Wish::Window,
        asks: "Nimm hat den Himmel noch nie gesehen. Ein Fenster wäre schön. Ein kleines. Zum Schauen.",
        thanks: "Ein Fenster. Und dahinter der Himmel. Er hört ja gar nicht auf. ... Danke. Nimm erzählt dir jetzt, was unten ist.",
        reward: (Item::Block(Block::Glowcap), 4),
        talk: [
            &[
                "... psst. Die Fackel spricht. Sie sagt immer das Gleiche.",
                "Unten ist Licht etwas, das andere haben.",
                "Nimm zählt die Fackeln. Dann noch einmal. Es sind noch alle da.",
            ],
            &[
                "Die Schatten unten fürchten Feuer. Bleib bei der Fackel, dann bleiben sie weg.",
                "Der Fluss ist in allen Welten derselbe. Nur auf ihm kommst du hinüber.",
                "Je tiefer die Welt, desto schwerer die Schritte. Die aus Stein kommen erst ganz unten.",
                "Heute war der Himmel rosa. Niemand hat etwas gesagt. Macht er das öfter?",
            ],
        ],
        trades: &[],
        gift: Some((Item::Block(Block::Glowcap), 1)),
    },
    Person {
        who: Who::Bolko,
        id: "bolko",
        name: "Bolko",
        seeks: [
            "Ah, da bist du ja! Kennen wir uns? Nein? Gut, dann habe ich nichts vergessen.",
            "Jemand hier baut Häuser, habe ich gehört. Ich brauche nur Bett, Licht und eine Werkbank. Dafür bekommst \
             du meinen Hammer. Sobald ich ihn finde.",
        ],
        again: "Ein Haus mit Bett, Licht und Werkbank. Ich habe es mir aufgeschrieben. Auf der Hand. Von jemand anderem.",
        party: "Ich habe etwas für das Fest gebaut! Es ist noch im Test. Geh lieber einen Schritt zurück.",
        needs: "Bolko sucht ein Haus mit Bett, Licht und Werkbank. Wo es steht, ist egal. Dafür verspricht er seinen \
                Bauhammer, mit dem man ganze Wände setzt.",
        hello: "Eine Werkbank! Und ein Bett daneben! Ich nehme es. Wo war ich? Egal, ich fange neu an.",
        wish: Wish::Bring(&[(GRANITE, 6), (Item::Stick, 4)]),
        asks: "Ich baue etwas Großes. Was, sehe ich dann. Bring mir 6 Granit und 4 Stöcke, ja?",
        thanks: "Dein Granit ist verbaut! Es ist eine Spitzhacke geworden. Ich wollte einen Löffel.",
        reward: (Item::Tool(T::Pickaxe, M::Granite), 1),
        talk: [
            &[
                "Drei Projekte gleichzeitig ist die richtige Zahl. Bei vier verliert man den Überblick.",
                "Nicht anfassen! Das ist fertig. Fast. Das ist der Anfang.",
                "Hast du meinen Hammer gesehen? Er war eben noch in meiner anderen Hand.",
            ],
            &[
                "Granit hält länger als meine Geduld. Bring mir welchen, dann baue ich dir etwas.",
                "Der Apparat läuft! Also, er ist weggelaufen. Er kommt bestimmt wieder.",
                "Ich erfinde gerade etwas gegen Vergesslichkeit. Glaube ich.",
            ],
        ],
        trades: &[
            ((GRANITE, 6), (Item::Tool(T::Pickaxe, M::Granite), 1)),
            ((GRANITE, 5), (Item::Tool(T::Axe, M::Granite), 1)),
            ((GRANITE, 4), (Item::Tool(T::Shovel, M::Granite), 1)),
            ((GRANITE, 5), (Item::Tool(T::Sword, M::Granite), 1)),
        ],
        gift: None,
    },
    Person {
        who: Who::Marla,
        id: "marla",
        name: "Marla",
        seeks: [
            "Setz dich. Die Bank ist trocken, das ist mehr, als ich von meinem letzten Schiff sagen kann.",
            "Ich suche was Festes. Vier Wände, Dach, ein Loch zum Rausgehen, Bett und Licht. Wo, ist mir egal. \
             Hauptsache, es schwimmt nicht.",
        ],
        again: "Und? Steht schon ein Haus für mich? Ich frage nicht aus Ungeduld. Doch, eigentlich schon.",
        party: "Musik, Feuer, trockene Füße. Sag dem Meer, es ist nicht eingeladen.",
        needs: "Marla sucht ein Zuhause: Wände, Dach, eine Tür oder einen Durchgang von zwei Blöcken Höhe, 12 m² Platz, \
                ein Bett und ein Licht. Wo es steht, ist egal.",
        hello: "Dach, Bett, Licht. Drei mehr als auf meinem letzten Schiff. Ich bleibe.",
        wish: Wish::EntranceTorch,
        asks: "Häng mir eine Fackel draußen neben den Eingang. Ich bin nachts schon gegen genug Türen gelaufen.",
        thanks: "Eine Fackel am Eingang! Jetzt finde ich auch nachts heim. Hier, das Boot kam heute an Land. Fast ohne Löcher.",
        reward: (Item::Boat, 1),
        talk: [
            &[
                "Das Meer schuldet mir noch einen Schuh. Seit elf Jahren.",
                "Ich sammle, was angespült wird. Mich zum Beispiel.",
                "Schiffbruch ist halb so schlimm. Die andere Hälfte ist nass.",
            ],
            &[
                "Heute kam ein Schuh an Land. Links. Mir fehlt der rechte. Das Meer macht das mit Absicht.",
                "Flaschenpost ist auch nur Müll mit Gefühl. Ich hebe jede auf.",
                "Beeren gegen Bretter? Das Holz ist gut abgelagert. Unter Wasser, aber abgelagert.",
            ],
        ],
        trades: &[
            ((Item::Berries, 6), (PLANKS, 8)),
            ((Item::Block(Block::Sand), 12), (Item::Tallow, 2)),
            ((PLANKS, 20), (GRANITE, 6)),
        ],
        gift: None,
    },
];

impl Who {
    /// Those who come to the fire at home.
    pub const ALL: [Who; 3] = [Who::Marla, Who::Bolko, Who::Nimm];

    /// Of Nimm, lost in the worlds below, in the order they are found.
    pub const SIBLINGS: [Who; 3] = [Who::Lumm, Who::Fenn, Who::Ilk];

    pub fn bit(self) -> u32 {
        1 << self as u32
    }

    fn is_homeless(self, residents: &[Resident]) -> bool {
        residents.iter().all(|r| r.who != self || r.away)
    }

    /// Has told what kind of home it should be.
    pub fn is_known(self, residents: &[Resident], met: u32) -> bool {
        met & self.bit() != 0 || residents.iter().any(|r| r.who == self)
    }

    pub fn person(self) -> &'static Person {
        PEOPLE.iter().find(|p| p.who == self).unwrap_or(&PEOPLE[0])
    }

    /// Whether this one would move in there.
    pub fn likes(self, place: &Place) -> bool {
        match self {
            Who::Marla => true,
            Who::Bolko | Who::Iron => place.workbench,
            Who::Nimm => place.home.lights >= 4,
            // Also has to be below home, see `newcomer`.
            Who::Lumm | Who::Fenn | Who::Ilk => place.peaceful,
            // With crutches, and with a wall for her board.
            Who::Korbin | Who::Hunter | Who::Smuggler | Who::Pirate => false,
            Who::Mirror => place.entrance_lit && place.home.area >= BOARD_SPACE,
        }
    }
}

/// One who has moved in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resident {
    pub who: Who,
    /// Parallel world and head of the own bed.
    pub world: i32,
    pub bed: Cell,
    /// The wish is fulfilled.
    pub happy: bool,
    /// Has a present for the player.
    pub gift: bool,
    /// Lost the bed and waits for a new home.
    pub away: bool,
}

/// Who moves in at this bed now. Only those who are known: they told about it at the fire (`met`, one bit each) or have
/// lived somewhere before.
pub fn newcomer(world: i32, bed: Cell, place: &Place, residents: &[Resident], met: u32) -> Option<Who> {
    let taken = residents.iter().any(|r| !r.away && (r.world, r.bed) == (world, bed));
    let fits = !taken && place.home.is_livable() && place.peaceful;
    let mut all = PEOPLE.iter().map(|p| p.who);
    // Marla and Bolko stay above, their mirror images and the siblings below.
    let right = |w: Who| match w {
        Who::Marla | Who::Bolko => world >= 0,
        Who::Nimm => true,
        // Have a house of their own.
        Who::Korbin | Who::Hunter | Who::Smuggler | Who::Pirate => false,
        _ => world < 0,
    };
    all.find(|&w| {
        fits && right(w) && w.is_homeless(residents) && w.is_known(residents, met) && w.likes(place)
    })
}

/// Nimm goes back down from a home above, into a bright one with a window under the new sky.
pub fn returns(world: i32, bed: Cell, place: &Place, residents: &[Resident]) -> bool {
    let taken = residents.iter().any(|r| !r.away && (r.world, r.bed) == (world, bed));
    let fits = place.home.is_livable() && place.peaceful && place.windows && Who::Nimm.likes(place);
    let above = residents.iter().any(|r| r.who == Who::Nimm && !r.away && r.world >= 0);
    world < 0 && !taken && fits && above
}

/// Evenings from one party to the next.
const PARTY_EVERY: u32 = 7;

/// Who sits at the fire this night, if anybody still needs a home. Those who have not told yet come first, then they take turns.
pub fn guest(night: u32, story: &Story, residents: &[Resident]) -> Option<Who> {
    let comes = |w: &Who| {
        let free = match w {
            Who::Marla => true,
            Who::Bolko => story.housed,
            Who::Nimm => story.travelled(),
            Who::Lumm
            | Who::Fenn
            | Who::Ilk
            | Who::Mirror
            | Who::Iron
            | Who::Korbin
            | Who::Hunter
            | Who::Smuggler
            | Who::Pirate => false,
        };
        w.is_homeless(residents) && (free || w.is_known(residents, story.met))
    };
    let (known, new): (Vec<Who>, Vec<Who>) =
        Who::ALL.into_iter().filter(comes).partition(|w| w.is_known(residents, story.met));
    let turn = if new.is_empty() { known } else { new };
    turn.get(night as usize % turn.len().max(1)).copied()
}

/// Asked once every evening: once everybody has a home they celebrate, and again every few days.
pub fn party(story: &mut Story, residents: &[Resident]) -> bool {
    if Who::ALL.iter().any(|w| w.is_homeless(residents)) {
        return false;
    }
    let now = story.party == 0;
    story.party = if now { PARTY_EVERY } else { story.party } - 1;
    now
}

impl Resident {
    pub fn new(who: Who, world: i32, bed: Cell) -> Self {
        Self { who, world, bed, happy: false, gift: false, away: false }
    }

    /// Fulfil the wish if possible: takes what was asked for and gives the reward.
    pub fn fulfil(&mut self, place: Option<&Place>, bag: &mut Inventory) -> bool {
        let person = self.who.person();
        let mut after = bag.clone();
        let done = match person.wish {
            Wish::EntranceTorch => place.is_some_and(|p| p.entrance_lit),
            Wish::Window => place.is_some_and(|p| p.windows),
            Wish::Bring(things) => things.iter().all(|&(item, n)| {
                let enough = after.count(item) >= n;
                after.remove(item, n);
                enough
            }),
        };
        if self.happy || !done || after.add(person.reward.0, person.reward.1) > 0 {
            return false;
        }
        *bag = after;
        self.happy = true;
        self.gift = person.gift.is_some();
        true
    }
}

/// Swap things; false if something is missing or does not fit.
pub fn trade(bag: &mut Inventory, &((give, n), (get, m)): &Trade) -> bool {
    let mut after = bag.clone();
    after.remove(give, n);
    let done = bag.count(give) >= n && after.add(get, m) == 0;
    if done {
        *bag = after;
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Generator;
    use crate::parts::house;
    use crate::showcase::{GROUND as G, SHOWCASE};

    const BED: Cell = [0, G, 0];

    /// 4 x 4 m around the origin with its door to +z, on the lawn of the showcase.
    fn hut() -> World {
        let mut w = World::new(Generator::new(1, SHOWCASE));
        for x in -2..3 {
            (-2..3).for_each(|z| w.load([x, z]));
        }
        w.parts_mut().build(&house([0, G, 0], [2, 2], [1.0, 5.0, 50.0]));
        // A bush grows there.
        w.set(1, G, 0, Block::Air);
        for (c, b) in [(BED, Block::BedHead), ([0, G, 1], Block::BedFoot), ([3, G + 1, 0], Block::Torch)] {
            assert!(w.set(c[0], c[1], c[2], b));
        }
        w
    }

    #[test]
    fn siblings_only_live_below_home_and_are_no_guests_there() {
        let place = hut().place(BED).unwrap();
        assert_eq!(newcomer(-1, BED, &place, &[], Who::Fenn.bit()), Some(Who::Fenn));
        assert_eq!(newcomer(0, BED, &place, &[], Who::Fenn.bit()), None);
        let met = Who::Lumm.bit();
        assert_eq!(newcomer(0, BED, &place, &[], met), None);
        assert_eq!(newcomer(-1, BED, &place, &[], met), Some(Who::Lumm));
        assert_eq!(newcomer(-1, BED, &Place { peaceful: false, ..place }, &[], met), None);
        let story = Story { met, ..Story::default() };
        assert!((0..6).all(|night| guest(night, &story, &[]) != Some(Who::Lumm)));
    }

    fn comes(w: &World, residents: &[Resident]) -> Option<Who> {
        newcomer(SHOWCASE, BED, &w.place(BED).unwrap(), residents, u32::MAX)
    }

    fn living(who: Who, bed: Cell) -> Resident {
        Resident::new(who, SHOWCASE, bed)
    }

    #[test]
    fn a_hut_is_a_place_to_walk_in() {
        let w = hut();
        assert_eq!(w.beds(), [BED]);
        let place = w.place(BED).unwrap();
        // Sixteen cells without bed and torch; the feet stand on the boards.
        assert_eq!(place.floor.len(), 13, "{:?}", place.floor);
        assert!(
            place.floor.values().all(|(h, ways)| *h > G as f32 && *h < G as f32 + 0.2 && !ways.is_empty())
        );
        assert_eq!(place.entry.unwrap()[2], 3, "beside the door");
        assert_eq!(comes(&w, &[]), Some(Who::Marla));
    }

    #[test]
    fn a_doorway_is_an_entrance_too() {
        let mut w = hut();
        // Stones instead of the front wall, with a hole of 1 x 2 blocks.
        w.parts_mut().0.retain(|s, _| (s.at[1], s.at[2], s.layer) != (G, 4, crate::parts::Layer::EdgeX));
        assert!(!w.place(BED).unwrap().home.is_closed());
        for (x, y) in (0..4).flat_map(|x| (G..G + 3).map(move |y| (x, y))) {
            w.set(x, y, 4, if x == 1 && y < G + 2 { Block::Air } else { Block::Stone });
        }
        let place = w.place(BED).unwrap();
        assert!(place.home.is_livable(), "{}", place.home.text());
        assert_eq!((place.entry, place.entrance_lit), (Some([1, G, 4]), false));
        w.set(3, G + 1, 5, Block::Torch);
        assert!(w.place(BED).unwrap().entrance_lit);
        assert_eq!(comes(&w, &[]), Some(Who::Marla));
    }

    #[test]
    fn strangers_do_not_move_in() {
        let (w, away) = (hut(), Resident { away: true, ..living(Who::Marla, BED) });
        let place = w.place(BED).unwrap();
        let comes = |met, residents: &[Resident]| newcomer(SHOWCASE, BED, &place, residents, met);
        assert_eq!(comes(Who::Bolko.bit() | Who::Nimm.bit(), &[]), None);
        assert_eq!(comes(Who::Marla.bit(), &[]), Some(Who::Marla));
        assert_eq!(comes(0, &[away]), Some(Who::Marla), "lived here before");
    }

    #[test]
    fn travellers_come_one_after_the_other_and_celebrate_together() {
        use crate::story::Deed;
        let mut s = Story::default();
        let nights = |s: &Story, r: &[Resident]| (0..4).map(|n| guest(n, s, r)).collect::<Vec<_>>();
        let (marla, bolko, nimm) = (Some(Who::Marla), Some(Who::Bolko), Some(Who::Nimm));
        assert_eq!(nights(&s, &[]), [marla; 4], "from the first evening on");
        s.met |= Who::Marla.bit();
        assert_eq!(nights(&s, &[]), [marla; 4], "until she has a home");
        s.housed = true;
        assert_eq!(nights(&s, &[]), [bolko; 4], "new ones first");
        s.deed(Deed::Entered(-1));
        assert_eq!(nights(&s, &[]), [bolko, nimm, bolko, nimm]);
        s.met = 7;
        assert_eq!(nights(&s, &[]), [marla, bolko, nimm, marla]);
        let mut all = vec![living(Who::Marla, BED), living(Who::Nimm, [9, G, 9])];
        assert_eq!(nights(&s, &all), [bolko; 4]);
        assert!(!party(&mut s, &all));
        all.push(living(Who::Bolko, [90, G, 90]));
        assert_eq!(nights(&s, &all), [None; 4]);
        let parties: Vec<_> = (0..15).filter(|_| party(&mut s, &all)).collect();
        assert_eq!(parties, [0, 7, 14]);
        all[0].away = true;
        assert_eq!((guest(0, &s, &all), party(&mut s, &all)), (marla, false));
    }

    #[test]
    fn everyone_stays_in_the_own_room() {
        let mut w = hut();
        let first = w.parts().clone();
        w.parts_mut().build(&house([0, G, 4], [2, 6], [1.0, 5.0, 50.0]));
        // The wall between them is the one with the door.
        w.parts_mut().0.extend(first.0);
        w.parts_mut().0.values_mut().filter(|p| p.kind.is_door()).for_each(|p| p.open = true);
        let place = w.place(BED).unwrap();
        assert!(place.home.area > 30.0 && place.floor.keys().all(|c| c[2] < 4), "{:?}", place.floor);
    }

    #[test]
    fn furniture_decides_who_comes_and_everyone_comes_once() {
        let mut w = hut();
        w.set(3, G, 2, Block::Workbench);
        assert_eq!(comes(&w, &[]), Some(Who::Bolko));
        assert_eq!(comes(&w, &[living(Who::Bolko, [90, G, 90])]), Some(Who::Marla));
        for z in 1..4 {
            w.set(3, G + 1, z, Block::Torch);
        }
        assert_eq!(comes(&w, &[]), Some(Who::Nimm));
        assert_eq!(comes(&w, &[living(Who::Nimm, BED)]), None, "the bed is taken");
        let homeless = Resident { away: true, ..living(Who::Nimm, BED) };
        assert_eq!(comes(&w, &[homeless]), Some(Who::Nimm));
        // Without a roof nobody comes.
        w.parts_mut().0.retain(|_, p| p.kind != Kind::Roof);
        assert_eq!(comes(&w, &[]), None);
    }

    #[test]
    fn wishes_come_true() {
        let mut w = hut();
        let mut bag = Inventory::default();
        let mut marla = living(Who::Marla, BED);
        assert!(!marla.fulfil(w.place(BED).as_ref(), &mut bag), "the light inside does not count");
        w.set(1, G + 1, 4, Block::Torch);
        assert!(marla.fulfil(w.place(BED).as_ref(), &mut bag) && marla.happy);
        assert_eq!(bag.count(Item::Boat), 1);
        assert!(!marla.fulfil(w.place(BED).as_ref(), &mut bag), "only once");

        let mut nimm = living(Who::Nimm, BED);
        let glass = |k| matches!(k, Kind::Window | Kind::RoundWindow);
        let with_windows = w.parts().clone();
        w.parts_mut().0.values_mut().filter(|p| glass(p.kind)).for_each(|p| p.kind = Kind::Wall);
        assert!(!nimm.fulfil(w.place(BED).as_ref(), &mut bag));
        *w.parts_mut() = with_windows;
        assert!(nimm.fulfil(w.place(BED).as_ref(), &mut bag) && nimm.gift);

        let mut bolko = living(Who::Bolko, BED);
        bag.add(GRANITE, 7);
        assert!(!bolko.fulfil(None, &mut bag) && bag.count(GRANITE) == 7, "sticks are missing");
        bag.add(Item::Stick, 4);
        assert!(bolko.fulfil(None, &mut bag) && bag.count(GRANITE) == 1);
    }

    #[test]
    fn trades_take_and_give() {
        let mut bag = Inventory::default();
        let deal = &Who::Marla.person().trades[0];
        bag.add(Item::Berries, 5);
        assert!(!trade(&mut bag, deal) && bag.count(Item::Berries) == 5);
        bag.add(Item::Berries, 1);
        assert!(trade(&mut bag, deal));
        assert_eq!((bag.count(Item::Berries), bag.count(PLANKS)), (0, 8));
    }

    #[test]
    fn below_they_live_only_under_a_sky_tree() {
        let mut w = hut();
        for dy in 0..2 {
            assert!(w.set(3, G + dy, 3, Block::Torch) && w.set(0, G + dy + 1, 3, Block::Torch));
        }
        let mut place = w.place(BED).unwrap();
        assert!(place.peaceful && place.home.lights >= 4, "{}", place.home.lights);
        place.windows = true;
        let above = living(Who::Nimm, [50, G, 50]);
        assert!(returns(-1, BED, &place, &[above]) && !returns(2, BED, &place, &[above]));
        assert!(!returns(-1, BED, &place, &[]), "nobody to move");
        assert!(!returns(-1, BED, &place, &[Resident { world: -1, ..above }]), "lives below already");
        assert_eq!(newcomer(-1, BED, &place, &[], 7), Some(Who::Nimm));
        // Marla stays above; for her mirror image it has to be large and lit.
        let who =
            |world, place: &Place| newcomer(world, BED, place, &[], Who::Marla.bit() | Who::Mirror.bit());
        (place.entrance_lit, place.home.area) = (true, 20.0);
        assert_eq!((who(0, &place), who(-1, &place)), (Some(Who::Marla), None));
        place.home.area = BOARD_SPACE;
        assert_eq!((who(0, &place), who(-1, &place)), (Some(Who::Marla), Some(Who::Mirror)));
        // Bolko's wants a workbench, and nothing of what belongs to the other.
        let who = |world, place: &Place| newcomer(world, BED, place, &[], Who::Bolko.bit() | Who::Iron.bit());
        assert_eq!((who(0, &place), who(-1, &place)), (None, None));
        place.workbench = true;
        assert_eq!((who(0, &place), who(-1, &place)), (Some(Who::Bolko), Some(Who::Iron)));
        place.peaceful = false;
        assert!(newcomer(-1, BED, &place, &[], 7).is_none() && !returns(-1, BED, &place, &[above]));
    }
}
