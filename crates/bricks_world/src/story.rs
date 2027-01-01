//! Letters in bottles that tell a story, teach recipes and set the next task. The texts are in
//! `docs/story.md`, which is also the script for the recorded voices.

use crate::beach;
use crate::camp::{CAMP_WORLD, camp_place};
use crate::iron;
use crate::items::{Material, Recipe, Tool};
use crate::knut::{LININGS, LOOT, TOOLS, TREASURE};
use crate::korbin;
use crate::residents::{PEOPLE, Who};
use crate::ruins::{self, Site};
use crate::wreck::{DEEP, FINDS, LENS, LOGBOOK, Line, SHIP, SNUFFER, Wreck, find_place};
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
    /// Talked to this resident.
    Met(Who),
    /// Came to the writer's camp.
    Camped,
    /// Brought Bolko what he needs for the glass.
    Glass,
    /// Nimm asked for a sky in the worlds below.
    Sky,
    /// Nimm asked for the seals.
    Seals,
    /// Took a light from the flame behind the gate.
    Flame,
    /// Led one of Nimm's siblings to the open.
    Freed(Who),
    /// Brought Lumm what the light for world -3 needs.
    Lamp,
    /// Fenn told where the star fell; took the hammer out of it; broke open one of the closed chambers.
    Star,
    Hammer,
    Vault(usize),
    /// Brought Fenn the ore for the sign on the lantern; played Ilk's song to its end.
    Sign,
    Song,
    /// Bolko's mirror image explained how to build of iron.
    Ironwork,
    /// A sapling has become a tree. For that Korbin gives the rake, and then wants grain, carrots and bread (`korbin.rs`).
    Grown,
    Rake,
    Grain,
    Carrots,
    /// Bolko drew the plan of the oven.
    Oven,
    Bread,
    /// Korbin came to the party.
    Feast,
    /// The same below (`hunt.rs`): a knife, the plan of the grill from Bolko's mirror image, and three kinds of meat.
    Knife,
    Grill,
    Hare,
    Venison,
    Boar,
    Supper,
}

/// How a letter gets to the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    /// Floats at the bank, once the tasks of those before are done.
    Bottle,
    /// The ferryman hands it over when he is paid.
    Ferryman,
    /// Lies in the camp.
    Camp,
}

pub struct Letter {
    /// Section in `docs/story.md` and name of the recording.
    pub id: &'static str,
    pub title: &'static str,
    pub source: Source,
    /// What to do after reading it; the last one has none yet.
    pub task: &'static str,
    teaches: &'static [Item],
    goal: fn(Deed) -> bool,
}

impl Letter {
    /// The title without the day it was written.
    pub fn name(&self) -> &'static str {
        self.title.rsplit(": ").next().unwrap_or(self.title)
    }
}

/// Something that may be done besides the story, for a small reward. Never needed to go on.
pub struct Side {
    pub title: &'static str,
    /// Empty: not in the log book, as another quest tells about it.
    pub text: &'static str,
    /// Offered after this many letters.
    from: u32,
    pub goal: fn(Deed) -> bool,
    pub reward: Option<(Item, u32)>,
    teaches: &'static [Item],
    /// Words of the resident who is met for it.
    pub said: &'static str,
}

/// Only append: saved games know them by their number.
pub const SIDES: &[Side] = &[
    Side {
        title: "Bolkos Hammer",
        text: "",
        from: 0,
        goal: |d| d == Deed::Met(Who::Bolko),
        reward: Some((Item::Hammer, 1)),
        teaches: &[Item::Hammer],
        said: "Du baust Block für Block? Wie niedlich! Hier, mein Bauhammer. Mit dem setzt du ganze Wände, \
           Türen und Dächer. Die Zeichnung liegt bei, falls du ihn verlierst. Ich verliere ihn dauernd.",
    },
    Side {
        title: "Klares Glas",
        text: "",
        from: 0,
        goal: |d| d == Deed::Glass,
        reward: None,
        teaches: &[],
        said: "Das klare Glas für deine Bootslaterne ist fertig! Man sieht gar nicht, dass es da ist. Darum bin ich eben auch \
           dagegengelaufen. Setz es in deine Laterne, dann leuchtet sie zwei Welten weiter.",
    },
    Side {
        title: "Blaues Licht",
        text: "",
        from: 0,
        goal: |d| d == Deed::Met(Who::Nimm),
        reward: None,
        teaches: &[],
        said: "Drei waren bei Nimm. Lumm, Fenn und Ilk, die Geschwister. Dann kamen die Himmelsfresser, und alle sind \
               gerannt. ... Hier, ein Pilz von unten, für deine Laterne. Sein blaues Licht bringt dich eine Welt tiefer. \
               Suchst du sie? Nimm traut sich noch nicht.",
    },
    Side {
        title: "Ein Himmel für unten",
        text: "",
        from: 0,
        goal: |d| d == Deed::Sky,
        reward: None,
        teaches: &[Item::Block(Block::SkyTree)],
        said: "Unten gab es auch einmal einen Himmel. ... Sie haben ihn gegessen, Stück für Stück. Die Schatten tragen \
               die Splitter noch in sich. Hol sie zurück. Einen Himmel kann man pflanzen. Nimm hat dir aufgemalt, wie.",
    },
    Side {
        title: "Drei Siegel",
        text: "",
        from: 0,
        goal: |d| d == Deed::Seals,
        reward: None,
        teaches: &[],
        said: "Nimm hat die Spur von Lumm, Fenn und Ilk gefunden. Sie sind durch ein Tor gegangen, irgendwo hier. Dann hat es jemand hinter ihnen \
               versiegelt. ... Drei Siegel. Eins liegt im Schnee, eins im Sand, eins im Moor. Hol sie. Wo das Tor steht, \
               weiß Nimm nicht. Aber die drei sind neugierig. Sie haben bestimmt etwas dagelassen.",
    },
    Side {
        title: "Die dunkle Flamme",
        text: "",
        from: 0,
        goal: |d| d == Deed::Flame,
        reward: None,
        teaches: &[],
        said: "",
    },
    Side {
        title: "Klopfen im Berg",
        text: "",
        from: 0,
        goal: |d| d == Deed::Freed(Who::Lumm),
        reward: None,
        teaches: &[],
        said: "",
    },
    Side {
        title: "Lumms Stirnlampe",
        text: "",
        from: 0,
        goal: |d| d == Deed::Lamp,
        reward: None,
        teaches: &[],
        said: "Drei Herzen, ein Kristall, und klick! Hier, meine Stirnlampe gehört jetzt in deine Bootslaterne. Sie bringt dich \
               in Welt -3. Ich brauche sie nicht mehr. Hier ist ja Himmel. Such nach Bildern am Fluss. Fenn kann keine leere \
               Wand sehen.",
    },
    Side {
        title: "Die gemalte Höhle",
        text: "",
        from: 0,
        goal: |d| d == Deed::Freed(Who::Fenn),
        reward: None,
        teaches: &[],
        said: "",
    },
    Side {
        title: "Der Hammer im Stern",
        text: "",
        from: 0,
        goal: |d| d == Deed::Star,
        reward: None,
        teaches: &[],
        said: "In meiner Höhle habe ich einen Hammer in einem Stern gemalt. Den gibt es wirklich! In Welt -3 ist ein Stern ins Eis \
               gefallen, und in ihm steckt der Sternhammer. Er zerbricht sogar Nachtstein. Aus Nachtstein sind die drei \
               verschlossenen Kammern in den alten Bauten von Welt -1. Ich hätte ihn ja geholt. Aber da stehen Steinlinge.",
    },
    Side {
        title: "Der Sternhammer",
        text: "",
        from: 0,
        goal: |d| d == Deed::Hammer,
        reward: None,
        teaches: &[],
        said: "",
    },
    Side {
        title: "Die Kammer der Festung",
        text: "",
        from: 0,
        goal: |d| d == Deed::Vault(0),
        reward: None,
        teaches: &[],
        said: "",
    },
    Side {
        title: "Die Kammer des Grabmals",
        text: "",
        from: 0,
        goal: |d| d == Deed::Vault(1),
        reward: None,
        teaches: &[],
        said: "",
    },
    Side {
        title: "Die Kammer des Tempels",
        text: "",
        from: 0,
        goal: |d| d == Deed::Vault(2),
        reward: None,
        teaches: &[],
        said: "",
    },
    Side {
        title: "Fenns Zeichen",
        text: "",
        from: 0,
        goal: |d| d == Deed::Sign,
        reward: None,
        teaches: &[],
        said: "Das glitzert! Halt die Laterne still. So: vier Hände, und darüber ein Ton. Töne kann man malen, man muss nur leise dabei \
               sein. Mit diesem Zeichen findet deine Bootslaterne in Welt -4. Dort summt Ilk. Geh dahin, wo es lauter wird.",
    },
    Side {
        title: "Ilks Lied",
        text: "",
        from: 0,
        goal: |d| d == Deed::Song,
        reward: None,
        teaches: &[],
        said: "",
    },
    Side {
        title: "Das singende Eis",
        text: "",
        from: 0,
        goal: |d| d == Deed::Freed(Who::Ilk),
        reward: None,
        teaches: &[],
        said: "",
    },
    Side {
        title: "Eisenwerk",
        text: "",
        from: 0,
        goal: |d| d == Deed::Ironwork,
        reward: None,
        teaches: &[],
        said: "Deine Häuser sind aus Holz. Holz gibt nach. Hier ist meine Zeichnung für Häuser aus Eisen: Platten, Nieten, Zahnräder. \
               Stell deinen Bauhammer von Holz auf Eisen um, dann baut er so. Es kostet gleich viele Bretter. Ich habe \
               nachgezählt.",
    },
    Side {
        title: "Ein neuer Apfelbaum",
        text: "",
        from: 0,
        goal: |d| d == Deed::Grown,
        reward: None,
        teaches: &[],
        said: "",
    },
    Side {
        title: "Korbins Harke",
        text: "",
        from: 0,
        goal: |d| d == Deed::Rake,
        reward: Some((Item::Rake, 1)),
        teaches: &[Item::Rake],
        said: "Er steht. Und du hast ihn nicht einmal angebrüllt, damit er schneller wächst. Gut. Ich bin Korbin. Korbin Moos. Zwanzig Jahre \
               hatte ich keinen Besuch. Es war herrlich. Hier, eine Harke und die Zeichnung dazu. Kratz damit Gras auf, dann wird \
               es Acker. Nicht streicheln. Kratzen.",
    },
    Side {
        title: "Die letzten wilden Ähren",
        text: "",
        from: 0,
        goal: |d| d == Deed::Grain,
        reward: None,
        teaches: &[],
        said: "Da seid ihr ja! Nicht du. Die Ähren. Steck sie in den Acker und warte zwei Nächte. Nicht ziehen. Gras wächst nicht \
               schneller, wenn man daran zieht, und Getreide ist auch nur Gras mit Ehrgeiz.",
    },
    Side {
        title: "Die letzten Karotten",
        text: "",
        from: 0,
        goal: |d| d == Deed::Carrots,
        reward: Some((Item::Block(Block::CarrotSprout), 3)),
        teaches: &[],
        said: "Orange! Ich hatte vergessen, dass es das gibt. Samen in den Acker, eine Nacht, fertig. Und rede mit ihnen. Nichts \
               Persönliches. Wetter.",
    },
    Side {
        title: "Bolkos Ofen",
        text: "",
        from: 0,
        goal: |d| d == Deed::Oven,
        reward: None,
        teaches: &[Item::Block(Block::Oven)],
        said: "Ein Ofen für Brot? Habe ich längst erfunden! Es sollte ein Helm werden. Hier ist die Zeichnung: 12 Steine und 2 Kohle, an \
               der Werkbank. Die Öffnung gehört nach vorn. Beim ersten war sie oben.",
    },
    Side {
        title: "Ein Brot für Korbin",
        text: "",
        from: 0,
        goal: |d| d == Deed::Bread,
        reward: None,
        teaches: &[],
        said: "Das riecht nach früher. Früher saßen da noch Leute dabei. ... Am Feuer, sagst du? Abends? Alle? ... Ich komme. Zehn \
               Minuten. Ich stelle mich hinter einen Baum.",
    },
    Side {
        title: "Korbin am Feuer",
        text: "",
        from: 0,
        goal: |d| d == Deed::Feast,
        reward: None,
        teaches: &[],
        said: "",
    },
    Side {
        title: "Ein Messer für die Jagd",
        text: "",
        from: 0,
        goal: |d| d == Deed::Knife,
        reward: Some((Item::Knife, 1)),
        teaches: &[Item::Knife],
        said: "Hier wächst nichts mehr. Kein Apfel, keine Ähre, nichts. Ich esse, was unter Steinen wohnt. Manchmal auch den \
               Stein. Einmal noch ein ordentliches Stück Fleisch, mehr will ich nicht. Nimm mein Messer, meine Hände zittern zu \
               sehr. Und ein paar Maden für den Weg.",
    },
    Side {
        title: "Der Spieß, der sich dreht",
        text: "",
        from: 0,
        goal: |d| d == Deed::Grill,
        reward: None,
        teaches: &[Item::Block(Block::Grill), Item::RoastHare, Item::RoastVenison],
        said: "Fleisch braten. Das habe ich vor vier Jahren gelöst. Der Spieß dreht sich allein. Man zieht ihn auf, wie mich. Hier \
               ist die Zeichnung: 8 Steine, 4 Stöcke und 2 Kohle, an der Werkbank. Drei Umdrehungen. Nicht vier.",
    },
    Side {
        title: "Ein Hasenbraten",
        text: "",
        from: 0,
        goal: |d| d == Deed::Hare,
        reward: None,
        teaches: &[],
        said: "Heiß. ... Heiß! ... Ich hatte vergessen, dass Essen warm sein kann. Ich weine nicht. Das ist der Rauch.",
    },
    Side {
        title: "Ein Hirschbraten",
        text: "",
        from: 0,
        goal: |d| d == Deed::Venison,
        reward: None,
        teaches: &[],
        said: "Das ist ... ein ordentliches Stück Fleisch. Das erste seit elf Wintern. Ich habe es den Maden gesagt. Sie sind \
               erleichtert.",
    },
    Side {
        title: "Fleisch vom Moorschwein",
        text: "",
        from: 0,
        goal: |d| d == Deed::Boar,
        reward: None,
        teaches: &[Item::DriedBoar],
        said: "Dünne Streifen, viel Rauch, viel Geduld. Auf dem Grill, mit einer Kohle. Dörrfleisch macht stark, und es hält \
               länger als wir. Du bist zur Seite gegangen. Klug.",
    },
    Side {
        title: "Der letzte Samen",
        text: "",
        from: 0,
        goal: |d| d == Deed::Supper,
        reward: None,
        teaches: &[],
        said: "Hier wächst nichts mehr, das habe ich dir gesagt. Ich habe nicht gesagt, warum. ... Es gab noch einen Samen. Den \
               letzten. Drei Winter habe ich ihn bewacht. Im vierten hatte ich Hunger. ... Er hat nach nichts geschmeckt. ... So. \
               Jetzt weiß es jemand. Iss, bevor es kalt wird.",
    },
];
/// The numbers of the two that belong to the lantern of the boat.
const GLASS: usize = 1;
const BLUE: usize = 2;
const SKY: usize = 3;
const SEALS: usize = 4;
const FLAME: usize = 5;
const LUMM: usize = 6;
const LAMP: usize = 7;
const FENN: usize = 8;
const STAR: usize = 9;
const HAMMER: usize = 10;
/// And two more for the others.
const VAULT: usize = 11;
const SIGN: usize = 14;
const SONG: usize = 15;
const ILK: usize = 16;
const IRONWORK: usize = 17;
/// On the walls of the closed chambers, in the order of `Site::ALL`.
pub const INSCRIPTIONS: [&str; 3] = [
    "In der Kammer der Festung steht: „Hier liegt unser Silber. Die Himmelsfresser holen alles, was glänzt. Darum haben wir es \
     eingemauert.“",
    "In der Kammer des Grabmals steht: „Die Himmelsfresser finden jedes Licht. Aber sie sind taub. Wer im Dunkeln singt, den \
     finden nur Freunde.“",
    "In der Kammer des Tempels steht: „Nachtstein war einmal Himmel. Was herunterfällt, fressen die Himmelsfresser nicht mehr.“",
];
/// What Lumm needs for the light, and how Lumm asks for it.
pub const HEARTS: (Item, u32) = (Item::StoneHeart, 3);
pub const HEARTS_ASKED: &str = "Fenn ist noch tiefer, und so weit reicht deine dunkle Flamme nicht. Aber meine Stirnlampe schafft das, \
                                wenn sie stärker wird. Bring mir 3 Steinherzen! Steinlinge haben welche, in Welt -2. Freiwillig \
                                geben sie die nicht her.";
/// What Fenn needs for the sign on the lantern, and how Fenn asks for it.
pub const ORE: (Item, u32) = (Item::Block(Block::StarOre), 1);
pub const ORE_ASKED: &str = "Ilk ist noch tiefer, in Welt -4. So weit reicht Lumms Stirnlampe nicht. Ich kenne ein Zeichen, das hilft, aber es \
                             hält nur mit Farbe aus Sternerz. Bring mir 1 Sternerz! In der Kammer im Tempel von Welt -1 liegt welches. \
                             Hast du es schon verbraucht: Im gefallenen Stern in Welt -3 steckt noch ein Stück.";
/// Ilk in the hall: when the player comes close, asks to play, once the song is done, and for a wrong note or a round.
pub const SINGING: [&str; 5] = [
    "Hm, hm, hmm. Oh! Da draußen ist jemand! Kannst du singen?",
    "Ich bin Ilk. Das Eis hier singt mit mir, und solange das Lied nicht fertig ist, lässt es mich nicht hinaus. Schau, welche \
     Kristalle leuchten, und tipp sie in derselben Reihenfolge an!",
    "Das ganze Lied! Hast du gehört, wie die Wand mitgesungen hat? Dann gehen wir. Ich summe, damit du weißt, dass ich noch \
     hinter dir bin.",
    "Fast! Hör noch einmal zu.",
    "Ja! Und jetzt kommt ein Ton dazu.",
];
/// Fenn in the cave: when the player comes close, asks for colour, and once the pictures are bright.
pub const HIDING: [&str; 3] = [
    "Pst! Bist du echt oder habe ich dich gemalt?",
    "Ich bin Fenn. Dort draußen in der Galerie sind meine drei Bilder verblasst, und ohne sie traue ich mich nicht hinaus. Malst \
     du sie nach? Mit einem Leuchtpilz geht das ganz leicht: einfach auf das Bild tupfen.",
    "Alle drei leuchten! Und die Wände auch! Dann gehen wir. Du vorne, ich gleich hinter dir.",
];
/// Said when a memory is bright again, in their order.
pub const MEMORIES: [&str; 3] = [
    "Das Bild leuchtet wieder: vier Kinder in einem Boot, unter einem Himmel voller Sterne.",
    "Das Bild leuchtet wieder: Ilk singt, Lumm zeigt nach vorn, und Nimm hält sich die Ohren zu.",
    "Das Bild leuchtet wieder: ein Haus mit vier Fenstern. In jedem ist Licht.",
];
/// Lumm in the mine: through the rubble, when found, on the way out, and when it gets too dark or the player is too far away.
pub const RESCUE: [&str; 4] = [
    "Hallo? Hallo! Hier! Ich bin nicht der Berg! Kannst du graben?",
    "Du bist kein Steinling! Meine Lampe ist fast aus, und im Dunkeln laufe ich keinen Schritt mehr. Stell Fackeln auf, dann \
     gehe ich hinter dir her. Ausnahmsweise.",
    "Ich bin direkt hinter dir.",
    "Zu dunkel! Stell hier eine Fackel auf, dann komme ich.",
];
/// What Nimm's siblings left where the seals were, in the order of `Site::ALL`. Together they tell where the gate is.
const TRACES: [&str; 3] = [
    "Neben dem Frostsiegel lag ein kleiner Schal. Er gehört Lumm. In die Wand ist geritzt: „Das Tor steckt im Fels, in \
     den Bergen.“",
    "Über dem Sonnensiegel hat Fenn etwas gemalt: vier kleine Gestalten vor einem runden Tor. Darunter steht: „Zwischen \
     zwei Reihen toter Feuer hindurch.“",
    "Beim Flutsiegel steht ein Lied, das Ilk immer gesummt hat: „Vom Anfang aus nach WAY, dann leuchtet der schwarze \
     Stein.“",
];
/// What Bolko needs for the glass, and how he asks for it.
pub const SILVER: (Item, u32) = (Item::Block(Block::SilverWood), 6);
pub const GLASS_ASKED: &str = "Deine Bootslaterne ist ja ganz trüb! Ich mache dir klares Glas. Dafür braucht man Sand und Asche, \
                               aber richtig klar wird es nur mit Asche von der Silberbuche. Die wächst am Ufer von Welt +1. \
                               Bring mir 6 Silberholz! Sand habe ich. In den Schuhen.";

const fn tool(t: Tool, m: Material) -> Item {
    Item::Tool(t, m)
}

/// In the order of the story. Saved games know them by `id`, so new ones may come in between.
pub const LETTERS: [Letter; 8] = [
    Letter {
        id: "brief_1",
        title: "Tag 3: Die Werkbank",
        source: Source::Bottle,
        task: "Bau eine Werkbank und stell sie auf",
        teaches: &[Item::Block(Block::Workbench)],
        goal: |d| d == Deed::Built(Block::Workbench),
    },
    Letter {
        id: "brief_2",
        title: "Tag 5: Zu viele Beeren",
        source: Source::Bottle,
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
            Item::Shield(Material::Wood),
        ],
        goal: |d| matches!(d, Deed::Made(Item::Tool(Tool::Pickaxe, _))),
    },
    Letter {
        id: "brief_3",
        title: "Tag 6: Die Nacht",
        source: Source::Bottle,
        task: "Stell eine Fackel auf",
        teaches: &[Item::Block(Block::Torch)],
        goal: |d| d == Deed::Built(Block::Torch),
    },
    Letter {
        id: "brief_4",
        title: "Tag 11: Das Haus",
        source: Source::Bottle,
        task: "Schlaf eine Nacht in einem Bett",
        teaches: &[Item::Block(Block::BedHead)],
        goal: |d| d == Deed::Slept,
    },
    Letter {
        id: "brief_5",
        title: "Trude",
        source: Source::Bottle,
        task: "Bau ein Ruderboot und fahr damit",
        teaches: &[Item::Boat],
        goal: |d| d == Deed::Rowed,
    },
    Letter {
        id: "brief_6",
        title: "Derselbe Fluss",
        source: Source::Bottle,
        task: "Fahr mit dem Boot in eine andere Welt",
        teaches: &[],
        goal: |d| matches!(d, Deed::Entered(n) if n != 0),
    },
    Letter {
        id: "brief_7",
        title: "Bezahlt",
        source: Source::Ferryman,
        task: "Fahr in Welt +4 und such Fietes Lager am Ufer",
        teaches: &[],
        goal: |d| d == Deed::Camped,
    },
    Letter {
        id: "brief_8",
        title: "Zwei Becher",
        source: Source::Camp,
        task: "",
        teaches: &[],
        goal: |_| false,
    },
];

/// What the ferryman says, one after the other. Saved games know them by name.
pub const TALKS: [&str; 8] = [
    "faehrmann_1",
    "faehrmann_2",
    "faehrmann_3",
    "faehrmann_licht",
    "faehrmann_4",
    "faehrmann_5",
    "faehrmann_6",
    // Paid.
    "faehrmann_7",
];
/// What his mirror image in the worlds below says, over and over. He knows nothing of the one above.
pub const DEEP_TALKS: [&str; 5] =
    ["faehrmann_unten_1", "faehrmann_unten_2", "faehrmann_unten_3", "faehrmann_unten_4", "faehrmann_unten_5"];
/// The river ends here for now.
const END: i32 = 7;
/// With this one he lights the lantern of the player's boat.
const LIGHT: usize = 3;
/// With this one he asks for the flowers, and does so until he has them.
const DEMAND: usize = 6;
/// What the writer owes him.
pub const DEBT: (Item, u32) = (Item::Block(Block::Emberflower), 3);

/// Something the narrator says once, as soon as this is true (also given: the world where the player is).
pub struct Narration {
    pub id: &'static str,
    when: fn(&Story, i32) -> bool,
}

/// The first one opens the game: the first bottle floats only after it. Saved games know them by name.
pub const NARRATIONS: [Narration; 11] = [
    Narration { id: "erzaehler_ankunft", when: |_, _| true },
    Narration { id: "erzaehler_fiete", when: |s, _| s.visited },
    Narration { id: "erzaehler_zuhause", when: |s, _| s.housed },
    Narration { id: "erzaehler_nachbar", when: |s, _| s.moved != 0 },
    Narration { id: "erzaehler_leer", when: |s, _| s.emptied },
    Narration { id: "erzaehler_wieder", when: |s, _| s.refilled },
    Narration { id: "erzaehler_welten", when: |_, world| world > 0 },
    Narration { id: "erzaehler_unten", when: |_, world| world < 0 },
    Narration { id: "erzaehler_alle", when: |s, _| Who::ALL.iter().all(|w| s.moved & w.bit() != 0) },
    Narration { id: "erzaehler_lager", when: |s, _| s.has_letter("brief_8") },
    Narration { id: "erzaehler_hunger", when: |s, _| s.hungry },
];

/// The words of a section of `docs/story.md`.
pub fn text(id: &str) -> String {
    let section = TEXTS.split("\n### ").find(|s| s.lines().next() == Some(id)).unwrap_or_default();
    let lines: Vec<&str> = section.lines().filter_map(|l| l.strip_prefix("> ")).collect();
    lines.join(" ")
}

/// How far the player is in the story.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Story {
    /// One bit per letter that was found.
    pub found: u32,
    /// One bit per letter whose task was done, also when that happened before finding it.
    pub done: u32,
    /// The player is hungry right now (`needs::HUNGRY`), not saved.
    pub hungry: bool,
    /// The bag is empty, for the things stayed in another world; or here they are again. Not saved.
    pub emptied: bool,
    pub refilled: bool,
    /// The writer's house was visited.
    pub visited: bool,
    /// How many of `TALKS` were heard.
    pub talks: usize,
    /// One bit per entry of `SIDES` that was done.
    pub sides: u32,
    /// One bit per `Who`: told at the fire what kind of home it should be, and has one now.
    pub met: u32,
    pub moved: u32,
    /// The same for those whose arrival was shown.
    pub arrived: u32,
    /// There is a home that somebody could live in.
    pub housed: bool,
    /// Evenings until the next party.
    pub party: u32,
    /// What the place at the fire lacks (`beach::lacks`). Seen in the world, not saved.
    pub fire_lacks: u8,
    /// A sky tree stands in a world below, and Nimm lives in one. Seen in the world, not saved.
    pub grove: bool,
    pub below: bool,
    /// One bit per entry of `NARRATIONS` that was heard.
    pub told: u32,
    /// One bit per seal that was found, in the order of `Site::ALL`.
    pub seals: u32,
    /// Marla's ship, and the pieces of it that sank below.
    pub wreck: Wreck,
    pub deep: Wreck,
    /// The anchor was thrown today.
    pub anchored: bool,
    /// Has the key for the back of Bolko's mirror image. Once he is wound up he is one of `met`.
    pub key: bool,
    /// One bit per entry of `LININGS` in the chest of the boat.
    pub linings: u32,
    /// How many of Korbin's signs were read, in their order.
    pub signs: usize,
    /// One bit per memory in the cave that the player painted again.
    pub painted: u32,
    /// Lumm or Fenn comes along. Not saved: then it begins again where they were found.
    pub led: bool,
    /// The last picture on the way to the cave that was seen: from there it goes on. Not saved.
    pub trail: Option<[i32; 2]>,
    /// The quest the player is shown the way to.
    pub active: Option<Goal>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal {
    Bottle,
    Ferryman,
    /// Flowers for him.
    Debt,
    /// For the lantern, from Bolko.
    Glass,
    House,
    /// The task of a letter.
    Task(usize),
    /// Number in `SIDES`.
    Side(usize),
    /// A home for somebody who asked at the fire.
    Guest(Who),
    /// A place where they can come to.
    Fireside,
    /// A tree and a home below, for Nimm.
    Sky,
    /// Lumm, Fenn and Ilk.
    Siblings,
    /// Number of a seal, and what they open.
    Seal(usize),
    Gate,
    /// Lumm knocks in there.
    Mine,
    /// For Bolko's mirror image: find the key and wind him up.
    Key,
    /// For Marla's mirror image: a home below, a board in it, and what was found for it.
    Descent,
    Deep,
    Confess,
    /// For Marla: build it, search for this one of `FINDS`, bring what was found.
    Board,
    Find(usize),
    Show,
    /// Something for Lumm's lamp, and where it leads: Fenn's pictures.
    Lamp,
    Cave,
    /// The star hammer, and what it opens.
    Hammer,
    Vaults,
    /// Ore for Fenn, and where it leads: Ilk's hall.
    Sign,
    Song,
    /// The way back to the start, always there.
    Start,
    /// For Korbin: where his signs lead, and what he wants: a tree, grain, carrots, an oven, bread, company.
    Signs,
    Garden(usize),
    /// For his mirror image: a grill, a hare, a stag, a boar, a supper.
    Hunt(usize),
    /// The ship of Knut Ballast above (0) or below, and what he lines the chest of the boat with.
    Ship(usize),
    Lining(usize),
}

impl Goal {
    pub fn id(self) -> String {
        match self {
            Self::Bottle => "bottle".into(),
            Self::Ferryman => "ferryman".into(),
            Self::Debt => "debt".into(),
            Self::Glass => "glass".into(),
            Self::House => "house".into(),
            Self::Task(n) => LETTERS[n].id.into(),
            Self::Side(n) => format!("side{n}"),
            Self::Guest(who) => who.person().id.into(),
            Self::Fireside => "fireside".into(),
            Self::Sky => "sky".into(),
            Self::Siblings => "siblings".into(),
            Self::Seal(n) => format!("seal{n}"),
            Self::Gate => "gate".into(),
            Self::Mine => "mine".into(),
            Self::Key => "key".into(),
            Self::Descent => "descent".into(),
            Self::Deep => "deep".into(),
            Self::Confess => "confess".into(),
            Self::Board => "board".into(),
            Self::Find(n) => format!("find{n}"),
            Self::Show => "show".into(),
            Self::Lamp => "lamp".into(),
            Self::Cave => "cave".into(),
            Self::Hammer => "hammer".into(),
            Self::Vaults => "vaults".into(),
            Self::Sign => "sign".into(),
            Self::Song => "song".into(),
            Self::Start => "start".into(),
            Self::Signs => "signs".into(),
            Self::Garden(n) => format!("garden{n}"),
            Self::Hunt(n) => format!("hunt{n}"),
            Self::Ship(n) => format!("ship{n}"),
            Self::Lining(n) => format!("lining{n}"),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        let number = |key| id.strip_prefix(key).and_then(|n| n.parse().ok());
        match id {
            "bottle" => Some(Self::Bottle),
            "ferryman" => Some(Self::Ferryman),
            "debt" => Some(Self::Debt),
            "glass" => Some(Self::Glass),
            "house" => Some(Self::House),
            "fireside" => Some(Self::Fireside),
            "sky" => Some(Self::Sky),
            "siblings" => Some(Self::Siblings),
            "gate" => Some(Self::Gate),
            "mine" => Some(Self::Mine),
            "key" => Some(Self::Key),
            "descent" => Some(Self::Descent),
            "deep" => Some(Self::Deep),
            "confess" => Some(Self::Confess),
            "board" => Some(Self::Board),
            "show" => Some(Self::Show),
            "lamp" => Some(Self::Lamp),
            "cave" => Some(Self::Cave),
            "hammer" => Some(Self::Hammer),
            "vaults" => Some(Self::Vaults),
            "sign" => Some(Self::Sign),
            "song" => Some(Self::Song),
            "start" => Some(Self::Start),
            "signs" => Some(Self::Signs),
            _ => {
                let guest = PEOPLE.iter().find(|p| p.id == id).map(|p| Self::Guest(p.who));
                let task = LETTERS.iter().position(|l| l.id == id).map(Self::Task);
                task.or(guest)
                    .or(number("side").map(Self::Side))
                    .or(number("seal").filter(|n| *n < 3).map(Self::Seal))
                    .or(number("ship").filter(|n| *n < 2).map(Self::Ship))
                    .or(number("lining").filter(|n| *n < LININGS.len()).map(Self::Lining))
                    .or(number("hunt").filter(|n| *n < HUNT.len()).map(Self::Hunt))
                    .or(number("garden").filter(|n| *n < GARDEN.len()).map(Self::Garden))
                    .or(number("find").filter(|n| *n < FINDS.len()).map(Self::Find))
            }
        }
    }
}

/// An entry of the log book, with the place where it is, if there is one.
#[derive(Clone, Debug, PartialEq)]
pub struct Quest {
    pub goal: Goal,
    pub title: String,
    pub text: String,
    /// x and z in the parallel world with this number.
    pub place: Option<[f32; 2]>,
    pub world: i32,
    pub done: bool,
    /// Number of the letter it belongs to.
    pub letter: Option<usize>,
}

/// All but the last belong to the main story and go on side by side.
pub const CHAPTERS: [&str; 8] = [
    "Fietes Spur",
    "Die Reisenden",
    "Nimms Geschwister",
    "Am Wegesrand",
    "Marlas Schiff",
    "Lass es wachsen",
    "Ein ordentliches Stück Fleisch",
    "Knuts Schmuggeltruhe",
];
/// The deed that ends each `Goal::Hunt` and `Goal::Garden`.
const HUNT: [Deed; 5] = [Deed::Grill, Deed::Hare, Deed::Venison, Deed::Boar, Deed::Supper];
const GARDEN: [Deed; 6] = [Deed::Rake, Deed::Grain, Deed::Carrots, Deed::Oven, Deed::Bread, Deed::Feast];

impl Quest {
    /// No task, but the way back is always in the log book.
    pub fn start(generator: &Generator) -> Self {
        let text = "Hier hat deine Reise begonnen, und hier wachst du nach bösen Träumen auf. Der Start liegt in der Heimat. In \
                    anderen Welten führt der Weg zur selben Stelle, von dort bringt dich das Boot heim.";
        let place = Some(generator.start().map(|v| v as f32 + 0.5));
        let title = "Zurück zum Start".into();
        Quest { goal: Goal::Start, title, text: text.into(), place, world: 0, done: false, letter: None }
    }

    /// Not part of the story.
    pub fn is_side(&self) -> bool {
        matches!(self.goal, Goal::Side(_))
    }

    /// Becomes the active one by itself when it is new: the main story does, but not what was only taken apart.
    pub fn leads(&self) -> bool {
        !self.done
            && !self.is_side()
            && !matches!(
                self.goal,
                Goal::Fireside | Goal::Siblings | Goal::Start | Goal::Signs | Goal::Ship(_)
            )
    }

    /// Its part of the log book.
    pub fn chapter(&self) -> &'static str {
        CHAPTERS[match self.goal {
            Goal::Start => return "Jederzeit",
            Goal::Side(_) => 3,
            Goal::Signs | Goal::Garden(_) => 5,
            Goal::Hunt(_) => 6,
            Goal::Ship(_) | Goal::Lining(_) => 7,
            Goal::Board | Goal::Find(_) | Goal::Show | Goal::Descent | Goal::Deep | Goal::Confess => 4,
            Goal::Siblings
            | Goal::Seal(_)
            | Goal::Gate
            | Goal::Mine
            | Goal::Lamp
            | Goal::Cave
            | Goal::Hammer
            | Goal::Vaults
            | Goal::Sign
            | Goal::Song => 2,
            Goal::Guest(who) if Who::SIBLINGS.contains(&who) => 2,
            Goal::Guest(_) | Goal::Fireside | Goal::Sky | Goal::Key => 1,
            _ => 0,
        }]
    }
}

/// One bit for each of these letters.
pub fn letter_bits<'a>(ids: impl Iterator<Item = &'a str>) -> u32 {
    ids.filter_map(|id| LETTERS.iter().position(|l| l.id == id)).fold(0, |all, i| all | 1 << i)
}

impl Story {
    /// The first letters are found and their tasks done, but the last one of the ferryman or the camp
    /// has its task still open.
    pub fn after(letters: usize) -> Self {
        let bottle = |i: usize| LETTERS[i].source == Source::Bottle;
        let all = LETTERS.len();
        let mut story = Self {
            found: (1 << letters) - 1,
            done: (0..letters).filter(|&i| bottle(i) || i + 1 < letters).fold(0, |d, i| d | 1 << i),
            talks: if letters > 0 && !bottle(letters - 1) { TALKS.len() } else { 0 },
            // All recipes: those of residents too.
            sides: if (letters..all).any(bottle) { 0 } else { u32::MAX },
            active: None,
            ..Self::default()
        };
        story.skip_narrations();
        story
    }

    /// Nothing is told about what happened long ago.
    pub fn skip_narrations(&mut self) {
        while let Some(n) = self.narration(self.travelled() as i32) {
            self.told |= 1 << n;
        }
    }

    /// What the narrator has to say now.
    pub fn narration(&self, world: i32) -> Option<usize> {
        NARRATIONS.iter().enumerate().position(|(i, n)| self.told & 1 << i == 0 && (n.when)(self, world))
    }

    fn has_letter(&self, id: &str) -> bool {
        self.found & letter_bits([id].into_iter()) != 0
    }

    /// Number of the bottle that is waiting at the shore.
    pub fn bottle(&self) -> Option<usize> {
        if self.told & 1 == 0 {
            return None;
        }
        let mut bottles = (0..LETTERS.len()).filter(|&i| LETTERS[i].source == Source::Bottle);
        let next = bottles.find(|i| (self.found & self.done) & 1 << i == 0)?;
        (self.found & 1 << next == 0).then_some(next)
    }

    /// Number of a letter that is handed over now.
    pub fn handed(&self) -> Option<usize> {
        (0..LETTERS.len()).filter(|i| self.found & 1 << i == 0).find(|&i| match LETTERS[i].source {
            Source::Bottle => false,
            Source::Ferryman => self.talks == TALKS.len(),
            Source::Camp => self.found & self.done & 1 << (i - 1) != 0,
        })
    }

    pub fn find(&mut self, letter: usize) {
        self.found |= 1 << letter;
    }

    /// Tell the story what happened; gives the letter whose task that finished.
    pub fn deed(&mut self, deed: Deed) -> Option<usize> {
        let before = self.done;
        for (i, letter) in LETTERS.iter().enumerate() {
            self.done |= ((letter.goal)(deed) as u32) << i;
        }
        (0..LETTERS.len()).find(|i| self.found & self.done & !before & 1 << i != 0)
    }

    /// The same for the quests besides the story: those that this finished.
    pub fn side_deed(&mut self, deed: Deed) -> Vec<&'static Side> {
        let mut finished = Vec::new();
        for (i, side) in SIDES.iter().enumerate() {
            if self.found.count_ones() >= side.from && self.sides & 1 << i == 0 && (side.goal)(deed) {
                self.sides |= 1 << i;
                finished.push(side);
            }
        }
        finished
    }

    /// Whether this would finish one of them for the first time.
    pub fn side_deed_is_new(mut self, deed: Deed) -> bool {
        !self.side_deed(deed).is_empty()
    }

    /// He comes to those who have rowed a boat after the letter about it.
    pub fn ferryman(&self) -> bool {
        self.found & self.done & letter_bits(["brief_5"].into_iter()) != 0
    }

    /// Has been in another parallel world, also before the letter about it.
    pub fn travelled(&self) -> bool {
        self.done & letter_bits(["brief_6"].into_iter()) != 0
    }

    /// Which of `FINDS` are searched for now, above and below. Behind the lens lie the worlds that only it opens.
    pub fn sought(&self) -> [Option<usize>; 2] {
        let above = SHIP.next(&self.wreck).filter(|n| *n <= LENS || self.wreck.has_lens());
        let below = DEEP.next(&self.deep).filter(|n| *n != SNUFFER || self.wreck.hung > LOGBOOK);
        [above, below]
    }

    /// Marla's mirror image looks for a home below.
    pub fn has_mirror(&self) -> bool {
        self.wreck.board && (self.below || self.deep.asked)
    }

    /// Bolko's mirror image stands on a bank below, for those who know Bolko.
    pub fn has_iron(&self) -> bool {
        let known = (self.met | self.moved) & Who::Bolko.bit() != 0;
        self.below && known || self.key || self.is_wound()
    }

    /// He was wound up.
    pub fn is_wound(&self) -> bool {
        self.met & Who::Iron.bit() != 0
    }

    /// He explained how to build of iron: the third colour of the board parts.
    pub fn has_ironwork(&self) -> bool {
        self.sides & 1 << IRONWORK != 0
    }

    /// The clock of the ship ticks when enemies are near.
    pub fn has_clock(&self) -> bool {
        self.deep.hung > 0
    }

    /// The anchor can be thrown now: it pulls the player home from below, once a day.
    pub fn has_anchor(&self) -> bool {
        self.deep.hung > 1 && !self.anchored
    }

    /// Berta's shadow keeps enemies away from Marla's home below.
    pub fn has_shadow(&self) -> bool {
        self.deep.hung > 2
    }

    /// Whether one of `SIDES` that ends with this is done.
    pub fn has(&self, deed: Deed) -> bool {
        SIDES.iter().enumerate().any(|(i, s)| self.sides & 1 << i != 0 && (s.goal)(deed))
    }

    /// Bolko draws the oven once Korbin wants bread.
    pub fn wants_oven(&self) -> bool {
        self.has(Deed::Carrots) && !self.has(Deed::Oven)
    }

    /// His mirror image draws the grill once Korbin below wants meat.
    pub fn wants_grill(&self) -> bool {
        self.has(Deed::Knife) && !self.has(Deed::Grill)
    }

    fn is_lit(&self) -> bool {
        self.talks > LIGHT
    }

    /// The lowest and the highest world the light of the boat reaches. It follows from the story, nothing is saved.
    pub fn reach(&self) -> [i32; 2] {
        let up = match () {
            _ if self.talks == TALKS.len() && self.wreck.has_lens() => END,
            _ if self.talks == TALKS.len() => 4,
            _ if self.sides & 1 << GLASS != 0 => 3,
            _ => self.is_lit() as i32,
        };
        let low = match () {
            _ if self.sides & 1 << SIGN != 0 => -4,
            _ if self.sides & 1 << LAMP != 0 => -3,
            _ if self.sides & 1 << FLAME != 0 => -2,
            _ => -((self.sides >> BLUE & 1) as i32),
        };
        [low, up]
    }

    /// Whether the boat gets from one world to the next, or why not. Homewards it always does.
    pub fn crosses(&self, from: i32, to: i32) -> Result<(), &'static str> {
        let [low, high] = self.reach();
        if to.abs() < from.abs() || (low..=high).contains(&to) {
            return Ok(());
        }
        Err(match () {
            _ if to < -4 => "So tief reicht auch Fenns Zeichen nicht. Darunter ist es noch dunkler.",
            _ if to < -3 => "So tief reicht auch Lumms Stirnlampe nicht. Fenn kennt ein Zeichen, das hilft.",
            _ if to < -2 => "So tief reicht die dunkle Flamme nicht. Lumm versteht etwas von Lampen.",
            _ if to < 0 && low < 0 => {
                "So tief reicht das blaue Licht nicht. Nimm weiß vielleicht, wohin die Geschwister gegangen sind."
            }
            _ if to < 0 => "Unten bleibt alles schwarz. Das Licht dafür kennt nur, wer von dort kommt.",
            _ if high == 0 => {
                "Der Nebel lässt dich nicht durch. Ohne Licht am Boot findet der Fluss dich nicht."
            }
            _ if high == END => {
                "Weiter oben verliert sich der Fluss im Nebel. Dort geht es noch nicht weiter."
            }
            _ if high == 4 => {
                "So weit reicht die Glutflamme nicht. Marla erzählt von einem Schiff, dessen Leuchtfeuer weiter trug."
            }
            _ if high == 1 => "So weit reicht die ruhige Flamme nicht. Bolko versteht etwas von klarem Glas.",
            _ => "So weit reicht dein Licht nicht. Der Fährmann wartet auf drei Glutblumen.",
        })
    }

    /// Bolko can improve the lantern.
    pub fn wants_glass(&self) -> bool {
        self.is_lit() && self.sides & 1 << GLASS == 0
    }

    /// Nimm, once happy above, thinks of those below.
    pub fn wants_sky(&self) -> bool {
        self.sides & 1 << BLUE != 0 && !self.knows_sky()
    }

    pub fn knows_sky(&self) -> bool {
        self.sides & 1 << SKY != 0
    }

    /// Nimm lives below and looks for the others.
    pub fn wants_seals(&self) -> bool {
        self.below && self.sides & 1 << SEALS == 0
    }

    /// This one of Nimm's siblings was led to the open.
    pub fn is_free(&self, who: Who) -> bool {
        let side = match who {
            Who::Fenn => FENN,
            Who::Ilk => ILK,
            _ => LUMM,
        };
        self.sides & 1 << side != 0
    }

    /// Fenn lives below and tells about the last picture.
    pub fn wants_star(&self) -> bool {
        self.moved & Who::Fenn.bit() != 0 && self.sides & 1 << STAR == 0
    }

    /// Fenn, once the hammer is found, thinks of Ilk.
    pub fn wants_ore(&self) -> bool {
        self.moved & Who::Fenn.bit() != 0 && self.sides & 1 << HAMMER != 0 && self.sides & 1 << SIGN == 0
    }

    /// Ilk's song was played to its end.
    pub fn is_sung(&self) -> bool {
        self.sides & 1 << SONG != 0
    }

    /// Lumm lives below and thinks of Fenn.
    pub fn wants_hearts(&self) -> bool {
        self.moved & Who::Lumm.bit() != 0 && self.sides & 1 << LAMP == 0
    }

    /// What was found next to this seal.
    pub fn trace(&self, seal: usize, generator: &Generator) -> String {
        let [x, _, z] = Site::Gate.place(generator.seed);
        let [sx, sz] = generator.start();
        let [dx, dz] = [(x - sx) as f32, (z - sz) as f32];
        // North is -z.
        const WINDS: [&str; 8] =
            ["Norden", "Nordosten", "Osten", "Südosten", "Süden", "Südwesten", "Westen", "Nordwesten"];
        let wind = (dx.atan2(-dz) / std::f32::consts::FRAC_PI_4).round() as i32;
        let way = format!(
            "{}, {} mal hundert Schritte",
            WINDS[wind.rem_euclid(8) as usize],
            (dx.hypot(dz) / 100.0).round()
        );
        TRACES[seal].replace("WAY", &way)
    }

    /// The next words of the ferryman to a player with this many flowers, and how many he takes.
    pub fn listen(&mut self, flowers: u32) -> (&'static str, u32) {
        let (say, takes) = match self.talks {
            n if n <= DEMAND => (n, 0),
            n if n == DEMAND + 1 && flowers >= DEBT.1 => (n, DEBT.1),
            n if n == DEMAND + 1 => (DEMAND, 0),
            // They are quits, he only repeats how the river works.
            _ => (2, 0),
        };
        self.talks = self.talks.max(say + 1);
        (TALKS[say], takes)
    }

    /// There are recipes in letters that were not found yet.
    pub fn more_recipes(&self) -> bool {
        LETTERS.iter().enumerate().any(|(i, l)| !l.teaches.is_empty() && self.found & 1 << i == 0)
    }

    /// Recipes are learnt from letters and residents; all others are known from the start.
    pub fn knows(&self, recipe: &Recipe) -> bool {
        if recipe.result == Item::Block(Block::Board) {
            // Or everything was opened for testing.
            return self.wreck.asked || self.sides == u32::MAX;
        }
        if let Some(i) = SIDES.iter().position(|s| s.teaches.contains(&recipe.result)) {
            return self.sides & 1 << i != 0;
        }
        LETTERS
            .iter()
            .position(|l| l.teaches.contains(&recipe.result))
            .is_none_or(|i| self.found & 1 << i != 0)
    }

    /// The log book: everything that is known by now, done or not.
    pub fn quests(&self, generator: &Generator) -> Vec<Quest> {
        let mut all = Vec::new();
        let mut add = |goal, title: &str, text: String, place, done, letter| {
            all.push(Quest { goal, title: title.into(), text, place, world: 0, done, letter });
        };
        for (i, letter) in LETTERS.iter().enumerate().filter(|(i, _)| self.found & 1 << i != 0) {
            let (text, done) = match letter.task {
                "" => {
                    ("Fiete ist weitergefahren, bis der Fluss zu Ende ist. Fortsetzung folgt.".into(), true)
                }
                task => {
                    let done = self.done & 1 << i != 0;
                    let dark = letter.id == "brief_6" && !done && !self.is_lit();
                    let hint = if dark {
                        " Deiner Bootslaterne fehlt noch ein Licht, der Fährmann weiß mehr."
                    } else {
                        ""
                    };
                    (format!("{task}.{hint}"), done)
                }
            };
            add(Goal::Task(i), letter.name(), text, None, done, Some(i));
        }
        if let Some(n) = self.bottle() {
            let (title, text) = if n == 0 {
                ("Etwas glitzert", "Am Ufer glitzert etwas im Wasser. Sieh nach, was da treibt.")
            } else {
                ("Die nächste Flaschenpost", "Weiter flussabwärts glitzert wieder etwas am Ufer.")
            };
            let place = Some(bottle_place(generator, n));
            add(Goal::Bottle, title, text.into(), place, false, None);
        }
        if self.has_letter("brief_4") {
            let [x, _, z] = house_place(generator);
            let text = "Fiete schreibt von einem Haus, dessen Dach er zweimal gebaut hat. Das Bett soll noch stehen.";
            let place = Some([x as f32 + 3.5, z as f32 + 3.0]);
            add(Goal::House, "Das Haus flussabwärts", text.into(), place, self.visited, Some(3));
        }
        if self.ferryman() {
            let text = if self.talks == 0 {
                "In der Dämmerung wartet jemand auf dem Fluss, nahe bei Fietes Haus."
            } else {
                "Er kennt Fiete. Hör ihm weiter zu, von der Dämmerung bis zum Morgen."
            };
            let done = self.talks > DEMAND;
            add(Goal::Ferryman, "Der Fährmann", text.into(), Some(ferryman_place(generator)), done, None);
        }
        if self.is_lit() && self.travelled() {
            let text = "Die ruhige Flamme am Boot reicht nur bis Welt +1. Bolko kann klares Glas dafür machen, sobald er \
                        ein Zuhause hat. Er braucht 6 Silberholz dafür. Silberbuchen stehen nur in Welt +1, \
                        nahe am Ufer. Mit nach Hause kommt das Holz in der Truhe im Boot.";
            add(Goal::Glass, "Klares Glas", text.into(), None, !self.wants_glass(), None);
        }
        if self.talks > DEMAND {
            let light =
                if self.reach()[1] < 2 { "So weit kommst du erst mit klarem Glas von Bolko. " } else { "" };
            let text = format!(
                "Fiete schuldet dem Fährmann drei Fahrten, er will drei Glutblumen dafür. Sie wachsen nur in Welt +2 \
                 und +3. {light}Er wartet nachts, nahe bei Fietes Haus."
            );
            add(Goal::Debt, "Drei Glutblumen", text, None, self.talks == TALKS.len(), None);
        }
        if self.has_iron() {
            let [he, shop] = iron::places(generator.seed);
            let (text, [x, _, z]) = if self.key {
                let text = "In Welt -1 steht am Fluss ein Mann, halb Mensch, halb Maschine, und rührt sich nicht. Du hast den \
                            Aufziehschlüssel für seinen Rücken gefunden. Geh zu dem Mann und zieh ihn auf.";
                (text, he)
            } else {
                let text = "In Welt -1 steht am Fluss ein Mann, halb Mensch, halb Maschine. Er rührt sich nicht. In seinem Rücken \
                            fehlt der Aufziehschlüssel. Er muss ganz in der Nähe liegen, in einer verlassenen Werkstatt.";
                (text, shop)
            };
            let place = Some([x as f32 + 0.5, z as f32 + 0.5]);
            add(Goal::Key, "Der Mann, der stillsteht", text.into(), place, self.is_wound(), None);
        }
        let guests = Who::ALL.into_iter().chain([Who::Iron]).chain(Who::SIBLINGS);
        for who in guests.filter(|w| self.met & w.bit() != 0) {
            let person = who.person();
            let name = if who == Who::Iron { "den anderen Bolko" } else { person.name };
            let title = format!("Ein Zuhause für {name}");
            add(Goal::Guest(who), &title, person.needs.into(), None, self.moved & who.bit() != 0, None);
        }
        if self.knows_sky() {
            let text = if self.grove || self.below {
                "Unter dem Himmelsbaum ist es friedlich. Bau dort ein Haus für Nimm: ein Bett, vier Lichter, ein Fenster. Am \
                 Tag zieht Nimm um. Weitere Himmelsbäume gleich daneben machen das friedliche Land größer."
                    .into()
            } else {
                let light = if self.reach()[1] < 2 { " (erst mit klarem Glas von Bolko)" } else { "" };
                format!(
                    "Bau an der Werkbank einen Himmelsbaum und pflanz ihn in Welt -1. Du brauchst 3 Himmelssplitter von \
                     Schatten, sie meiden Feuer, 2 zähe Wurzeln von Wurzelkriechern im Dämmerwald, 1 Moorperle von einer \
                     Kröte im Moor und 1 Glutblume aus Welt +2 oder +3{light}. In Welt -1 kommen sie alle nur nachts."
                )
            };
            add(Goal::Sky, "Ein Himmel für unten", text, None, self.below, None);
        }
        if self.sides & 1 << BLUE != 0 {
            let all = Who::SIBLINGS.iter().all(|w| self.is_free(*w));
            let text = format!(
                "Lumm, Fenn und Ilk sind mit Nimm vor den Himmelsfressern geflohen und irgendwo unten verloren gegangen. \
                 Gefunden: {} von 3.{}",
                Who::SIBLINGS.iter().filter(|w| self.is_free(**w)).count(),
                match () {
                    _ if all =>
                        " Alle drei sind wieder da. Was die Himmelsfresser sind, weiß noch niemand. Fortsetzung folgt.",
                    _ if self.is_free(Who::Fenn) => " Ilk ist noch tiefer unten.",
                    _ if self.is_free(Who::Lumm) => " Fenn und Ilk sind noch tiefer unten.",
                    _ => "",
                }
            );
            add(Goal::Siblings, "Lumm, Fenn und Ilk", text, None, all, None);
        }
        for (i, site) in Site::ALL.into_iter().take(3).enumerate() {
            let found = self.seals & 1 << i != 0;
            if self.sides & 1 << SEALS == 0 && !found {
                continue;
            }
            let (title, text) = [
                (
                    "Das Frostsiegel",
                    "Im Schnee von Welt -1 steht eine alte Festung. Das Siegel liegt oben im Bergfried, in einer Kammer aus \
                     schwarzem Stein. Kapuzenwachen gehen dort um, auch am Tag.",
                ),
                (
                    "Das Sonnensiegel",
                    "In der Wüste von Welt -1 führt eine Pyramide tief unter den Sand. Unten ist es immer Nacht. Nimm Fackeln \
                     mit: Die Schatten meiden das Licht.",
                ),
                (
                    "Das Flutsiegel",
                    "Im Moor von Welt -1 steht ein Tempel in einem Teich. Das Becken in seinem Boden führt in eine geflutete \
                     Kammer. Man muss tauchen, und dort unten ist jemand.",
                ),
            ][i];
            let text = if found { self.trace(i, generator) } else { text.into() };
            let [x, _, z] = site.place(generator.seed);
            add(Goal::Seal(i), title, text, Some([x as f32 + 0.5, z as f32 + 0.5]), found, None);
        }
        if self.seals != 0 {
            let traces: Vec<_> =
                (0..3).filter(|i| self.seals & 1 << i != 0).map(|i| self.trace(i, generator)).collect();
            let all = self.seals == 7;
            let text = if all {
                "Setz die drei Siegel in das Tor ein. ".into()
            } else {
                format!("Es fehlen noch {} von 3 Siegeln. ", 3 - self.seals.count_ones())
            };
            // Only who has read everything knows where it is.
            let [x, _, z] = Site::Gate.place(generator.seed);
            let place = all.then_some([x as f32 + 0.5, z as f32 + 4.5]);
            let done = self.sides & 1 << FLAME != 0;
            add(Goal::Gate, "Das versiegelte Tor", text + &traces.join(" "), place, done, None);
        }
        if self.sides & 1 << FLAME != 0 {
            let text = "In Welt -2 hat jemand Pfeile auf Steine gemalt, vom Fluss bis zu einem verlassenen Bergwerk. Darin klopft \
                        es: dreimal, Pause, dreimal. Folge dem Klopfen nach Westen, grab dich durch den Einsturz und bring heraus, \
                        wer dort festsitzt. Nimm viele Fackeln mit, Steinlinge gehen dort um.";
            let [x, _, z] = Site::Mine.place(generator.seed);
            let place = Some([x as f32 + 0.5, z as f32 + 3.5]);
            add(Goal::Mine, "Klopfen im Berg", text.into(), place, self.is_free(Who::Lumm), None);
        }
        if self.moved & Who::Lumm.bit() != 0 || self.sides & 1 << LAMP != 0 {
            let text = "Lumm will die eigene Stirnlampe in deine Bootslaterne setzen, damit du in Welt -3 kommst. Dafür braucht Lumm \
                        3 Steinherzen. Steinlinge tragen sie, es gibt sie ab Welt -2, zum Beispiel im Bergwerk. Jeden Tag kommen \
                        neue.";
            let heavy = if self.linings & LOOT == 0 {
                " Steinherzen hält deine Bootstruhe erst mit einem Wurzelgeflecht fest. Das macht Knut, der Pirat am Ufer von Welt -1."
            } else {
                ""
            };
            add(
                Goal::Lamp,
                "Lumms Stirnlampe",
                format!("{text}{heavy}"),
                None,
                self.sides & 1 << LAMP != 0,
                None,
            );
        }
        if self.sides & 1 << LAMP != 0 {
            let text = "In Welt -3 hat Fenn leuchtende Bilder gemalt. Jedes zeigt, wohin es als Nächstes geht, das erste steht am \
                        Ufer. Am Ende liegt eine Höhle im Eis. Dort ist nicht jede Tür eine Tür: Zähl die Hände.";
            let [x, z] = self.trail.unwrap_or_else(|| ruins::bank(generator));
            let place = Some([x as f32 + 0.5, z as f32 + 0.5]);
            add(Goal::Cave, "Die gemalte Höhle", text.into(), place, self.is_free(Who::Fenn), None);
        }
        let has_hammer = self.sides & 1 << HAMMER != 0;
        if has_hammer || self.sides & 1 << STAR != 0 {
            let text = "In Welt -3 ist ein Stern ins Eis gefallen. In ihm steckt der Sternhammer, das einzige Werkzeug, das Nachtstein \
                        zerbricht. Steinlinge bewachen den Krater. Sie sind stark, aber langsam.";
            let [x, _, z] = Site::Crater.place(generator.seed);
            add(
                Goal::Hammer,
                "Der Hammer im Stern",
                text.into(),
                Some([x as f32 + 0.5, z as f32 + 0.5]),
                has_hammer,
                None,
            );
        }
        if has_hammer {
            let closed: Vec<_> = (0..3).filter(|i| self.sides & 1 << (VAULT + i) == 0).collect();
            let text = format!(
                "In Welt -1 ist in der Festung, im Grabmal und im Tempel je eine Kammer aus Nachtstein verschlossen. Nimm den \
                 Sternhammer in die Hand und brich die Wand mit den leuchtenden Zeichen auf. Geöffnet: {} von 3. Hast du den \
                 Sternhammer verloren, liegt im Krater in Welt -3 wieder einer.{}",
                3 - closed.len(),
                if self.linings & TOOLS == 0 {
                    " Werkzeug hält deine Bootstruhe erst mit Steinherzen im Boden fest. Das macht Knut, der Pirat am Ufer von Welt -1."
                } else {
                    ""
                }
            );
            let place = closed.first().map(|&i| Site::ALL[i].place(generator.seed));
            let place = place.map(|[x, _, z]| [x as f32 + 0.5, z as f32 + 0.5]);
            add(Goal::Vaults, "Drei verschlossene Kammern", text, place, closed.is_empty(), None);
        }
        let has_sign = self.sides & 1 << SIGN != 0;
        if has_sign || self.wants_ore() {
            let text = "Fenn will ein Zeichen auf deine Bootslaterne malen, damit du in Welt -4 zu Ilk kommst. Dafür braucht Fenn 1 Sternerz. \
                        Es liegt in der Kammer im Tempel von Welt -1, hinter Nachtstein. Hast du es schon verbraucht, tipp auf den \
                        gefallenen Stern in Welt -3: Dort steckt noch ein Stück.";
            let heavy = if self.linings & TREASURE == 0 {
                " In eine andere Welt trägt deine Bootstruhe Sternerz erst mit Eisen und Kristallen. Das macht Knut, der Schmuggler am \
                 Ufer der Heimat."
            } else {
                ""
            };
            add(Goal::Sign, "Fenns Zeichen", format!("{text}{heavy}"), None, has_sign, None);
        }
        if has_sign {
            let text = "In Welt -4 summt Ilk, das letzte von Nimms Geschwistern. Geh dahin, wo das Summen lauter wird. Die kleinen Noten in \
                        der Luft fliegen auch dorthin. Am Ende liegt eine Halle aus Eis mit fünf Kristallen: Tipp sie in der \
                        Reihenfolge an, in der sie aufleuchten.";
            add(Goal::Song, "Das singende Eis", text.into(), None, self.is_free(Who::Ilk), None);
        }
        if self.wreck.asked {
            let text = "Marlas Schiff ist vor elf Jahren zerbrochen. Alles, was davon übrig ist, soll an eine große Wandtafel. Bau sie an \
                        der Werkbank aus 16 Brettern und 4 Stöcken und häng sie in Marlas Zuhause an eine freie Wand, 4 Blöcke \
                        breit und 2 hoch. Das Zuhause braucht dafür 30 m². Sag Marla dann Bescheid.";
            add(Goal::Board, "Eine Wand für Marla", text.into(), None, self.wreck.board, None);
        }
        if self.has_mirror() {
            let text = "Nimm hat unten in Welt -1 eine zweite Marla gesehen, mit Krücken und ohne Zuhause. Für sie ging der Schiffbruch \
                        schlimmer aus. Bau ihr dort unter einem Himmelsbaum ein Zuhause mit 30 m², einem Bett, Licht und einer Fackel am \
                        Eingang.";
            let there = self.moved & Who::Mirror.bit() != 0;
            add(Goal::Descent, "Die andere Marla", text.into(), None, there, None);
        }
        if self.deep.asked {
            let text = "Die andere Marla in Welt -1 will aufhängen, was von ihrem zerbrochenen Schiff gesunken ist. Bau ihr eine Wandtafel, an \
                        der Werkbank aus 16 Brettern und 4 Stöcken, und häng sie in ihrem Zuhause an eine freie Wand, 4 Blöcke breit \
                        und 2 hoch. Sag ihr dann Bescheid.";
            add(Goal::Deep, "Die dunkle Wandtafel", text.into(), None, self.deep.board, None);
        }
        let ship = (0..self.wreck.found).chain(self.sought()[0]);
        let deep = DEEP.first..DEEP.first + self.deep.found;
        for n in ship.chain(deep).chain(self.sought()[1]) {
            let [x, _, z] = find_place(generator.seed, n).map(|v| v as f32 + 0.5);
            let found = n < self.wreck.found || (DEEP.first..DEEP.first + self.deep.found).contains(&n);
            add(Goal::Find(n), FINDS[n].name, FINDS[n].text.into(), Some([x, z]), found, None);
        }
        if DEEP.next(&self.deep) == Some(SNUFFER) && self.sought()[1].is_none() {
            let text = "Die andere Marla verschweigt, wer beim Schiffbruch mit an Bord war. Im Logbuch von Marlas Schiff steht es. Es liegt in Welt +5. \
                        Zeig es der Marla in der Heimat, dann geht es hier unten weiter.";
            add(Goal::Find(SNUFFER), "Was Marla verschweigt", text.into(), None, false, None);
        }
        let names = |line: &'static Line, w: Wreck| {
            let new = line.finds().iter().take(w.found).skip(w.hung).map(|f| f.name);
            new.collect::<Vec<_>>().join(", ")
        };
        if SHIP.is_new(&self.wreck) {
            let names = names(&SHIP, self.wreck);
            let text = if names.is_empty() {
                "In Marlas rechtem Schuh steckt eine Nachricht von Trude. Hör zu, was darin steht.".into()
            } else {
                format!(
                    "Du hast etwas von Marlas zerbrochenem Schiff gefunden: {names}. Zeig es Marla, es kommt an die Wandtafel."
                )
            };
            add(Goal::Show, "Fundstücke für Marla", text, None, false, None);
        }
        if DEEP.is_new(&self.deep) {
            let text = format!(
                "Du hast unten etwas vom zerbrochenen Schiff gefunden: {}. Zeig es der anderen Marla in Welt -1, es kommt an die \
                 dunkle Wandtafel.",
                names(&DEEP, self.deep)
            );
            add(Goal::Confess, "Fundstücke für die andere Marla", text, None, false, None);
        }
        let knows_korbin = self.met & Who::Korbin.bit() != 0;
        if self.signs > 0 || knows_korbin {
            let text = "Jemand hat Schilder neben die wilden Apfelbäume gestellt. Auf dem ersten steht, dass der Baum Gerda heißt und die \
                        Äpfel mitzählt. Geh von Schild zu Schild und sieh nach, wer dort wohnt.";
            let next = korbin::signs(generator.seed).get(self.signs).copied();
            let [x, _, z] = next.unwrap_or_else(|| Site::Den.place(generator.seed));
            let place = Some([x as f32 + 0.5, z as f32 + if next.is_some() { 0.5 } else { -1.5 }]);
            add(Goal::Signs, "Gerda zählt mit", text.into(), place, knows_korbin, None);
        }
        for (i, deed) in GARDEN.into_iter().enumerate() {
            // Each begins where the one before ends.
            if !(knows_korbin && (i == 0 || self.has(GARDEN[i - 1]))) {
                break;
            }
            let high = self.reach()[1];
            let (title, text) = match i {
                0 if self.has(Deed::Grown) => (
                    "Ein Baum für Korbin",
                    "Aus deinem Setzling ist über Nacht ein Apfelbaum geworden. Das wollte Korbin, der hinter seiner Tür unter dem \
                     großen Baum im Wald wohnt. Klopf noch einmal bei Korbin."
                        .into(),
                ),
                0 => (
                    "Ein Baum für Korbin",
                    "Im Wald der Heimat wohnt Korbin unter einem großen Baum und macht die Tür nicht auf. Erst soll ein neuer Apfelbaum \
                     stehen. Bau Apfellaub mit Äpfeln ab, das gibt einen Setzling. Pflanz den Setzling auf Gras und lass ihn über \
                     Nacht wachsen."
                        .into(),
                ),
                1 => (
                    "Die letzten wilden Ähren",
                    format!(
                        "Korbin will auf einem Acker Getreide säen. Die letzten wilden Ähren stehen in einer Steppe in Welt +1{}. \
                         Pflück mindestens 3 Getreide und bring es Korbin in den Wald der Heimat.",
                        if high < 1 { " (dafür braucht deine Bootslaterne das Licht vom Fährmann)" } else { "" }
                    ),
                ),
                2 => (
                    "Was die Hasen wissen",
                    format!(
                        "Korbin sucht die letzten Karotten. Sie wachsen in Welt +3{}, und nur die Hasen wissen, wo. Geh langsam hinter den \
                         Hasen her, dann führen sie dich hin. Bring Korbin eine Karotte.",
                        if high < 3 { " (erst mit klarem Glas von Bolko)" } else { "" }
                    ),
                ),
                3 => (
                    "Ein Ofen von Bolko",
                    "Korbin möchte an einem frischen Brot riechen. Dafür braucht es einen Ofen, und den kann Bolko aufzeichnen. Besuch \
                     Bolko in seinem Zuhause. Hat Bolko noch keins, bau ihm eins mit Bett, Licht und Werkbank."
                        .into(),
                ),
                4 => (
                    "Nur daran riechen",
                    "Bau an der Werkbank Bolkos Ofen aus 12 Steinen und 2 Kohle und stell ihn auf. Back darin ein Brot aus 3 Getreide \
                     und bring es Korbin in den Wald der Heimat."
                        .into(),
                ),
                _ => (
                    "Zehn Minuten am Feuer",
                    "Korbin will zum Fest der Bewohner kommen, zum ersten Mal seit zwanzig Jahren unter Leute. Gefeiert wird abends am Feuer, \
                     sobald Marla, Bolko und Nimm alle ein Zuhause haben. Setz dich dazu und sprich Korbin an."
                        .into(),
                ),
            };
            let at = match i {
                0 if !self.has(Deed::Grown) => None,
                0 | 4 => Some(Site::Den.place(generator.seed)),
                1 => Some(Site::Grain.place(generator.seed)),
                2 => Some(korbin::hares(generator.seed)),
                _ => None,
            };
            // In front of his door.
            let front = if matches!(i, 0 | 4) { -1.5 } else { 0.5 };
            let place = at.map(|[x, _, z]| [x as f32 + 0.5, z as f32 + front]);
            add(Goal::Garden(i), title, text, place, self.has(deed), None);
        }
        for (i, deed) in HUNT.into_iter().enumerate() {
            if !self.has(if i == 0 { Deed::Knife } else { HUNT[i - 1] }) {
                break;
            }
            let low = self.reach()[0];
            let deep =
                |world| if low > world { " (so tief reicht deine Bootslaterne noch nicht)" } else { "" };
            let (title, text) = match i {
                0 => (
                    "Der Spieß, der sich dreht",
                    "Korbin in Welt -1 isst Maden und wünscht sich Fleisch, aber gebraten. Den Grill dafür kann der andere Bolko \
                     aufzeichnen, der in Welt -1. Erfüll ihm seinen Wunsch, wenn er noch einen hat, und besuch ihn in seinem Zuhause. \
                     Hat er noch keins, bau ihm eins mit Bett, Licht und Werkbank unter einem Himmelsbaum."
                        .into(),
                ),
                1 => (
                    "Nur seine Ohren",
                    "Korbin in Welt -1 möchte einen Hasenbraten. Durch Welt -1 hoppelt hin und wieder ein dürrer Hase. Schleich dich an \
                     (C halten, am Handy den Stick nur leicht schieben) und nimm das Jagdmesser mit. Brate das Fleisch auf dem Grill aus 8 \
                     Steinen, 4 Stöcken und 2 Kohle und bring es Korbin."
                        .into(),
                ),
                2 => (
                    "Er hört sogar Hunger",
                    format!(
                        "Korbin in Welt -1 möchte einen Hirschbraten. Selten zieht ein dürrer Hirsch durch Welt -2{}. Schleich dich ganz \
                         langsam an (C halten, am Handy den Stick nur leicht schieben): Ein Schlag, den er nicht kommen sieht, trifft \
                         dreimal so hart. Brate das Fleisch auf dem Grill und bring es Korbin.",
                        deep(-2)
                    ),
                ),
                3 => (
                    "Wenn es scharrt",
                    format!(
                        "Korbin in Welt -1 möchte Fleisch vom Moorschwein, roh, zum Dörren. Es lebt in Welt -3{} und tiefer und wehrt \
                         sich. Erst scharrt es, dann rennt es geradeaus: Geh zur Seite und schlag zu, wenn es verschnauft.",
                        deep(-3)
                    ),
                ),
                _ => (
                    "Essen wie Leute",
                    "Korbin in Welt -1 will feiern und dir etwas sagen. Bring einen Hirschbraten mit: Der dürre Hirsch lebt in Welt -2, \
                     gebraten wird er auf dem Grill."
                        .into(),
                ),
            };
            let [x, _, z] = Site::Burrow.place(generator.seed).map(|v| v as f32);
            let place = matches!(i, 1 | 4).then_some([x + 0.5, z - 1.5]);
            add(Goal::Hunt(i), title, text, place, self.has(deed), None);
        }
        for (i, who) in [Who::Smuggler, Who::Pirate].into_iter().enumerate() {
            let known = self.met & who.bit() != 0;
            if !(known || if i == 0 { self.has_smuggler() } else { self.reach()[0] < 0 }) {
                continue;
            }
            let (title, text) = [
                (
                    "Das Schiff auf dem Kopf",
                    "Am Ufer der Heimat liegt ein Schiff mit dem Kiel nach oben, und daraus ragt ein Ofenrohr. Seit du in einer anderen \
                     Welt warst, steht dort jemand vor der Tür. Sieh nach, wer in einem umgedrehten Schiff wohnt.",
                ),
                (
                    "Das volle Schiff",
                    "Am Ufer von Welt -1 liegt ein Schiff auf Grund, so voll, dass Gold über den Rand quillt. Ganz oben sitzt jemand und \
                     zählt. Geh über die Planke hinauf und sieh nach, wem das alles gehört.",
                ),
            ][i];
            let [x, _, z] = crate::knut::stands(generator.seed, who);
            // Below at the foot of the plank.
            let place = Some([x, if i == 0 { z } else { z - 4.5 }]);
            add(Goal::Ship(i), title, text.into(), place, known, None);
            let next = self.next_lining(who).unwrap_or(LININGS.len());
            for (n, l) in LININGS.iter().enumerate().filter(|(n, l)| known && l.who == who && *n <= next) {
                let [low, high] = self.reach();
                let far = if (low..=high).contains(&l.far.0) { "" } else { l.far.1 };
                add(Goal::Lining(n), l.title, format!("{}{far}", l.text), None, n != next, None);
            }
        }
        if self.fire_lacks != 0 {
            let text = format!(
                "Abends kommen Reisende ans Feuer, wenn sie irgendwo in der Heimat einen Platz dafür finden. Es fehlt: {}.",
                beach::lacks(self.fire_lacks)
            );
            add(Goal::Fireside, "Ein Platz am Feuer", text, None, false, None);
        }
        let told = |s: &Side| !s.text.is_empty() && self.found.count_ones() >= s.from;
        for (i, side) in SIDES.iter().enumerate().filter(|(_, s)| told(s)) {
            add(Goal::Side(i), side.title, side.text.into(), None, self.sides & 1 << i != 0, None);
        }
        // The light for the first journey is where the ferryman is.
        if self.ferryman() && !self.is_lit() {
            for quest in all.iter_mut().filter(|q| !q.done && q.letter == Some(5)) {
                quest.place = Some(ferryman_place(generator));
            }
        }
        for quest in all.iter_mut() {
            quest.world = match quest.goal {
                Goal::Seal(_) | Goal::Gate => Site::Gate.world(),
                Goal::Mine => Site::Mine.world(),
                Goal::Find(n) => FINDS[n].world,
                Goal::Key => iron::WORLD,
                Goal::Cave => Site::Cave.world(),
                Goal::Hammer => Site::Crater.world(),
                Goal::Vaults => Site::Fortress.world(),
                Goal::Song => Site::Hall.world(),
                Goal::Hunt(1 | 4) => Site::Burrow.world(),
                Goal::Ship(1) => Site::Hoard.world(),
                Goal::Garden(1) => Site::Grain.world(),
                Goal::Garden(2) => Site::Carrots.world(),
                _ => quest.world,
            };
        }
        for quest in
            all.iter_mut().filter(|q| !q.done && q.letter.is_some_and(|i| LETTERS[i].id == "brief_7"))
        {
            let [x, _, z] = camp_place(generator.seed);
            (quest.place, quest.world) = (Some([x, z].map(|v| v as f32 + 0.5)), CAMP_WORLD);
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
pub(crate) fn nearest([x, z]: [i32; 2], fits: impl Fn(i32, i32) -> bool) -> [i32; 2] {
    (0..200i32)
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
                let window = y == 2
                    && (edge_x && (z == 2 || z == 4) || z == 0 && x == 5 || z == d && (x == 1 || x == 6));
                // Without a door, but it counts as one (`rooms.rs`).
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
            assert!(
                t.len() > 150 && l.task.len() + t.len() < 640 && !t.contains("Regie") && !t.contains('>'),
                "{}: {t}",
                l.id
            );
        }
        assert!(TALKS.iter().chain(&DEEP_TALKS).all(|id| text(id).len() > 40));
        assert!(text("traum").starts_with("Ganz ruhig"));
        assert_eq!(text("nichts"), "");
    }

    #[test]
    fn one_letter_leads_to_the_next() {
        let g = Generator::new(1234, 0);
        let mut s = Story::default();
        assert_eq!((s.bottle(), s.narration(0)), (None, Some(0)), "first the narrator");
        s.told = 1;
        // Without those that wait for ore in the bag.
        let plain = || RECIPES.iter().filter(|r| r.is_listed(&Default::default()));
        let (known, all) = (|s: &Story| plain().filter(|r| s.knows(r)).count(), plain().count());
        let open =
            |s: &Story| s.quests(&g).into_iter().filter(|q| !q.done && !q.is_side()).collect::<Vec<_>>();
        assert_eq!((s.bottle(), known(&s), s.active), (Some(0), 4, None));
        // Done too early still counts.
        assert_eq!(s.deed(Deed::Built(Block::Torch)), None);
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
            assert_eq!(open(&s).iter().any(|q| q.goal == Goal::Ferryman), i == 5);
            if i == 5 {
                s.talks = 7;
            }
            assert_eq!(s.bottle(), Some(i));
            assert!(open(&s)[0].place.is_some());
            s.find(i);
            if i != 2 {
                assert_eq!(s.bottle(), None);
                assert_eq!(open(&s)[0].goal, Goal::Task(i));
                assert_eq!((s.deed(deed), s.deed(deed)), (Some(i), None));
            }
        }
        assert_eq!(
            (s.bottle(), known(&s)),
            (None, all - 7),
            "all but hammer, sky tree, board, rake, oven and what belongs to the hunt"
        );
        s.side_deed(Deed::Met(Who::Bolko));
        s.side_deed(Deed::Glass);
        assert_eq!(known(&s), all - 6);
        s.wreck = Wreck { asked: true, ..Wreck::default() };
        assert_eq!(known(&s), all - 5);
        s.wreck = SHIP.after(8);
        s.side_deed(Deed::Sky);
        (s.below, s.moved) = (true, Who::Mirror.bit());
        s.side_deed(Deed::Rake);
        s.side_deed(Deed::Oven);
        for deed in [Deed::Knife, Deed::Grill, Deed::Boar] {
            s.side_deed(deed);
        }
        assert_eq!(known(&s), all);
        // That line has a test of its own.
        s.sides &= !(63 << (SIDES.len() - 6));
        s.visited = true;
        assert_eq!(open(&s).iter().map(|q| q.goal).collect::<Vec<_>>(), [Goal::Debt, Goal::Ship(0)]);
        // Everything stays in the log book: six tasks, the house, the ferryman, the glass, the sky, the board and
        // what hangs there.
        assert_eq!(s.quests(&g).iter().filter(|q| q.done && !q.is_side()).count(), 20);
    }

    #[test]
    fn the_man_who_stands_still_needs_his_key() {
        let g = Generator::new(731, 0);
        let mut s = Story { below: true, ..Story::after(6) };
        let open = |s: &Story| {
            let key = |q: &Quest| !q.done && matches!(q.goal, Goal::Key | Goal::Guest(Who::Iron));
            s.quests(&g).into_iter().filter(key).map(|q| (q.goal, q.world, q.place)).collect::<Vec<_>>()
        };
        assert_eq!(open(&s), [], "who does not know Bolko would not know him either");
        s.moved = Who::Bolko.bit();
        let at = iron::places(731).map(|[x, _, z]| Some([x as f32 + 0.5, z as f32 + 0.5]));
        assert_eq!(open(&s), [(Goal::Key, -1, at[1])]);
        s.key = true;
        assert_eq!(open(&s), [(Goal::Key, -1, at[0])]);
        s.met |= Who::Iron.bit();
        assert_eq!(open(&s), [(Goal::Guest(Who::Iron), 0, None)]);
        s.moved |= Who::Iron.bit();
        assert_eq!(open(&s), []);
    }

    #[test]
    fn the_other_marla_wants_what_sank() {
        let g = Generator::new(731, 0);
        let mut s = Story { wreck: SHIP.after(3), ..Story::after(6) };
        let open = |s: &Story| {
            let all = s.quests(&g).into_iter().filter(|q| !q.done && q.chapter() == CHAPTERS[4]);
            all.map(|q| (q.goal, q.world, q.place.is_some())).collect::<Vec<_>>()
        };
        let bell = (Goal::Find(3), 3, true);
        assert_eq!(open(&s), [bell]);
        s.below = true;
        assert_eq!(open(&s), [(Goal::Descent, 0, false), bell]);
        s.moved = Who::Mirror.bit();
        DEEP.tell(&mut s.deep, false);
        assert_eq!(open(&s), [(Goal::Deep, 0, false), bell]);
        s.deep = DEEP.after(0);
        assert_eq!(open(&s), [bell, (Goal::Find(8), -1, true)]);
        assert!(!s.has_clock());
        s.deep = DEEP.after(3);
        assert!(s.has_clock() && s.has_anchor() && s.has_shadow());
        assert!(!Story { anchored: true, ..s }.has_anchor());
        assert!(!open(&s)[1].2, "first the log book");
        s.wreck = SHIP.after(7);
        assert_eq!(open(&s), [(Goal::Find(7), 7, true), (Goal::Find(SNUFFER), -4, true)]);
        s.deep.found = 4;
        assert_eq!(open(&s)[1].0, Goal::Confess);
        // Without a home she looks for one again.
        s.moved = 0;
        assert_eq!(open(&s)[0].0, Goal::Descent);
        (s.deep, s.moved) = (DEEP.after(4), Who::Mirror.bit());
        assert_eq!(open(&s), [(Goal::Find(7), 7, true)]);
    }

    #[test]
    fn the_debt_is_paid_and_the_trail_leads_to_the_camp() {
        let g = Generator::new(731, 0);
        let mut s = Story { visited: true, ..Story::after(6) };
        for id in &TALKS[..7] {
            assert_eq!(s.listen(9), (*id, 0), "first he tells what for");
        }
        assert_eq!(s.listen(2), ("faehrmann_6", 0), "too few");
        assert_eq!(s.handed(), None);
        assert_eq!(s.listen(3), ("faehrmann_7", 3));
        assert_eq!(s.listen(3), ("faehrmann_3", 0), "never twice");
        assert_eq!(s.handed(), Some(6));
        s.find(6);
        let quest = s.quests(&g).into_iter().find(|q| !q.done && !q.is_side()).expect("the camp");
        let [x, _, z] = camp_place(731);
        assert_eq!((quest.goal, quest.world), (Goal::Task(6), CAMP_WORLD));
        assert_eq!(quest.place, Some([x as f32 + 0.5, z as f32 + 0.5]));
        assert_eq!((s.handed(), s.deed(Deed::Camped), s.handed()), (None, Some(6), Some(7)));
        s.find(7);
        assert_eq!((s.handed(), s.bottle()), (None, None));
        s.below = true;
        s.seals = 7;
        (s.met, s.linings) = (Who::Smuggler.bit() | Who::Pirate.bit(), 31);
        assert!(s.quests(&g).iter().all(|q| q.done || q.goal == Goal::Siblings), "to be continued");
        assert_eq!(Story::after(7).handed(), None, "for testing the camp");
    }

    #[test]
    fn the_light_of_the_boat_opens_the_worlds_one_after_the_other() {
        let mut s = Story { sides: 0, ..Story::after(6) };
        let open =
            |s: &Story| (-3..=5).filter(|&n: &i32| s.crosses(n - n.signum(), n).is_ok()).collect::<Vec<_>>();
        assert_eq!(open(&s), [0], "dark");
        assert!(
            s.crosses(0, 1).unwrap_err().contains("Ohne Licht") && s.crosses(4, 3).is_ok(),
            "always back"
        );
        while s.listen(0).0 != "faehrmann_licht" {
            assert!(!s.wants_glass());
        }
        assert_eq!(open(&s), [0, 1]);
        assert!(s.wants_glass() && s.crosses(1, 2).unwrap_err().contains("Bolko"));
        assert_eq!(s.side_deed(Deed::Glass).len(), 1);
        assert_eq!((open(&s), s.wants_glass()), (vec![0, 1, 2, 3], false));
        assert!(s.crosses(3, 4).unwrap_err().contains("Glutblumen"));
        while s.listen(DEBT.1).1 == 0 {}
        assert_eq!(open(&s), [0, 1, 2, 3, 4]);
        assert!(s.crosses(4, 5).unwrap_err().contains("Marla"));
        s.wreck = SHIP.after(6);
        assert_eq!(open(&s), [0, 1, 2, 3, 4, 5]);
        assert!(s.crosses(6, 7).is_ok() && s.crosses(7, 8).is_err());
        assert!(s.crosses(0, -1).is_err());
        s.side_deed(Deed::Met(Who::Nimm));
        assert_eq!(open(&s), [-1, 0, 1, 2, 3, 4, 5]);
        assert!(s.crosses(-1, -2).unwrap_err().contains("blaue") && s.crosses(-5, -4).is_ok());
        s.side_deed(Deed::Flame);
        assert_eq!(open(&s), [-2, -1, 0, 1, 2, 3, 4, 5]);
        assert!(s.crosses(-2, -3).unwrap_err().contains("dunkle Flamme"));
    }

    #[test]
    fn the_narrator_tells_everything_once() {
        assert!(NARRATIONS.iter().all(|n| text(n.id).len() > 80), "texts");
        let mut s = Story { visited: true, housed: true, moved: 1, ..Story::default() };
        let mut heard = Vec::new();
        for world in [0, 1, -1, 0] {
            (s.emptied, s.refilled) = (world == 1, heard.len() > 6);
            while let Some(n) = s.narration(world) {
                s.told |= 1 << n;
                heard.push(n);
            }
        }
        assert_eq!(heard, [0, 1, 2, 3, 4, 6, 7, 5]);
        s.moved = 7;
        assert_eq!(s.narration(0), Some(8));
        assert_eq!([0, 6, 8].map(|n| Story::after(n).narration(1)), [Some(6), None, None], "nothing old");
    }

    #[test]
    fn a_side_quest_is_done_once() {
        let mut s = Story::default();
        let met = Deed::Met(Who::Bolko);
        assert_eq!(s.side_deed(met)[0].reward, Some((Item::Hammer, 1)));
        assert!(s.side_deed(met).is_empty() && s.sides == 1);
        assert!(s.deed(met).is_none(), "the letters do not care");
    }

    #[test]
    fn those_who_asked_are_in_the_log_book() {
        let g = Generator::new(1234, 0);
        let mut s =
            Story { met: Who::Marla.bit() | Who::Nimm.bit(), moved: Who::Nimm.bit(), ..Story::default() };
        let listed = |s: &Story| {
            let all = s.quests(&g).into_iter().filter(|q| q.chapter() == CHAPTERS[1]);
            all.map(|q| (q.goal, q.done)).collect::<Vec<_>>()
        };
        let guests = [(Goal::Guest(Who::Marla), false), (Goal::Guest(Who::Nimm), true)];
        assert_eq!(listed(&s), guests);
        s.fire_lacks = 2;
        assert_eq!(listed(&s)[2], (Goal::Fireside, false));
        assert!(s.quests(&g).last().unwrap().text.ends_with("Es fehlt: Sitzbänke für vier rund ums Feuer."));
    }

    #[test]
    fn goals_are_saved_by_name() {
        for goal in [
            Goal::Bottle,
            Goal::Ferryman,
            Goal::Debt,
            Goal::Glass,
            Goal::House,
            Goal::Task(3),
            Goal::Side(12),
            Goal::Guest(Who::Nimm),
            Goal::Fireside,
        ] {
            assert_eq!(Goal::from_id(&goal.id()), Some(goal));
        }
        assert_eq!(Goal::from_id("-"), None);
    }

    #[test]
    fn bottles_float_near_the_start_and_the_house_stands_dry() {
        for seed in [1, 2, 3, 7, 42, 99, 1234] {
            let g = Generator::new(seed, 0);
            let [sx, sz] = g.start();
            for n in (0..LETTERS.len()).filter(|&i| LETTERS[i].source == Source::Bottle) {
                let [x, z] = bottle_place(&g, n);
                assert_eq!(
                    g.block(x.floor() as i32, -1, z.floor() as i32),
                    Block::Water,
                    "seed {seed} bottle {n}"
                );
                assert!(
                    (x - sx as f32).hypot(z - sz as f32) < 60.0 + 25.0 * n as f32,
                    "seed {seed} bottle {n}: {x} {z} from {sx} {sz}"
                );
            }
            let [x, z] = ferryman_place(&g);
            assert_eq!(g.block(x.floor() as i32, -2, z.floor() as i32), Block::Water, "seed {seed} ferryman");
            assert!((x - sx as f32).hypot(z - sz as f32) < 190.0, "seed {seed} ferryman: {x} {z}");
            let house = house(&g);
            assert!(house.iter().all(|([_, y, _], _)| *y >= 0), "seed {seed}: {:?}", house_place(&g));
            // Building the first one is a task.
            assert!(house.iter().all(|(_, b)| *b != Block::Workbench));
            assert!(house.len() < 1200, "seed {seed}: {} blocks", house.len());
        }
    }

    #[test]
    fn three_seals_lead_to_the_gate() {
        let g = Generator::new(731, 0);
        let mut s = Story { sides: 1 << BLUE | 1 << SKY, ..Story::default() };
        let quests = |s: &Story| {
            let all = s.quests(&g).into_iter().filter(|q| q.chapter() == CHAPTERS[2]);
            all.map(|q| (q.goal, q.done, q.place.is_some())).collect::<Vec<_>>()
        };
        assert_eq!(quests(&s), [(Goal::Siblings, false, false)], "known from the beginning");
        assert!(!s.wants_seals());
        s.below = true;
        assert!(s.wants_seals());
        assert_eq!(s.side_deed(Deed::Seals).len(), 1);
        assert!(!s.wants_seals());
        assert_eq!(quests(&s)[1..], [0, 1, 2].map(|i| (Goal::Seal(i), false, true)));
        s.seals = 0b100;
        assert_eq!(quests(&s)[3..], [(Goal::Seal(2), true, true), (Goal::Gate, false, false)]);
        s.seals = 7;
        let gate = s.quests(&g).into_iter().find(|q| q.goal == Goal::Gate).unwrap();
        assert!(gate.place.is_some() && gate.world == Site::Gate.world() && gate.leads());
        assert!(
            ["Lumm", "Fenn", "Ilk", "hundert Schritte"].iter().all(|w| gate.text.contains(w)),
            "{}",
            gate.text
        );
        println!("{}", gate.text);
        s.side_deed(Deed::Flame);
        // Then on to Lumm, and to a home for Lumm.
        assert_eq!(quests(&s)[4..], [(Goal::Gate, true, true), (Goal::Mine, false, true)]);
        s.side_deed(Deed::Freed(Who::Lumm));
        s.met |= Who::Lumm.bit();
        let all = s.quests(&g);
        let find = |goal| all.iter().find(|q| q.goal == goal).unwrap();
        assert!(
            find(Goal::Mine).done && find(Goal::Mine).world == -2 && find(Goal::Guest(Who::Lumm)).leads()
        );
        assert!(find(Goal::Siblings).text.contains("1 von 3"));
        for goal in [Goal::Siblings, Goal::Seal(2), Goal::Gate, Goal::Mine, Goal::Guest(Who::Lumm)] {
            assert_eq!(Goal::from_id(&goal.id()), Some(goal));
        }
        assert_eq!(Goal::from_id("seal3"), None);
        // Lumm, once at home, makes the light for Fenn's world.
        assert!(!s.wants_hearts() && s.crosses(-2, -3).is_err());
        s.moved |= Who::Lumm.bit();
        assert!(s.wants_hearts() && quests(&s).contains(&(Goal::Lamp, false, false)));
        s.side_deed(Deed::Lamp);
        assert!(!s.wants_hearts() && s.reach()[0] == -3 && s.crosses(-3, -4).is_err());
        s.trail = Some([40, 50]);
        let cave = s.quests(&g).into_iter().find(|q| q.goal == Goal::Cave).unwrap();
        assert_eq!((cave.world, cave.place, cave.done), (-3, Some([40.5, 50.5]), false));
        s.side_deed(Deed::Freed(Who::Fenn));
        assert!(s.is_free(Who::Fenn) && quests(&s).contains(&(Goal::Cave, true, true)));
        // Fenn at home tells about the hammer, and that opens three chambers.
        assert!(!s.wants_star());
        s.moved |= Who::Fenn.bit();
        assert!(s.wants_star() && s.side_deed(Deed::Star).len() == 1 && !s.wants_star());
        assert_eq!(quests(&s).last(), Some(&(Goal::Hammer, false, true)));
        s.side_deed(Deed::Hammer);
        for i in 0..3 {
            assert!(quests(&s).contains(&(Goal::Vaults, false, true)));
            s.side_deed(Deed::Vault(i));
        }
        // With the ore from the last one Fenn opens the way to Ilk.
        assert!(s.wants_ore() && s.crosses(-3, -4).is_err());
        assert_eq!(
            quests(&s)[quests(&s).len() - 2..],
            [(Goal::Vaults, true, false), (Goal::Sign, false, false)]
        );
        assert_eq!(s.side_deed(Deed::Sign).len(), 1);
        assert!(
            !s.wants_ore() && s.reach()[0] == -4 && s.crosses(-3, -4).is_ok() && s.crosses(-4, -5).is_err()
        );
        assert_eq!(quests(&s).last(), Some(&(Goal::Song, false, false)));
        s.side_deed(Deed::Song);
        assert!(s.is_sung() && !s.is_free(Who::Ilk));
        s.side_deed(Deed::Freed(Who::Ilk));
        assert!(s.is_free(Who::Ilk) && quests(&s).contains(&(Goal::Siblings, true, false)));
        assert!(
            [Goal::Lamp, Goal::Cave, Goal::Hammer, Goal::Vaults, Goal::Sign, Goal::Song]
                .iter()
                .all(|g| Goal::from_id(&g.id()) == Some(*g))
        );
    }

    #[test]
    fn nimm_wants_a_sky_below() {
        let g = Generator::new(1234, 0);
        let mut s = Story::default();
        let quest = |s: &Story| s.quests(&g).into_iter().find(|q| q.goal == Goal::Sky);
        assert!(!s.wants_sky());
        s.side_deed(Deed::Met(Who::Nimm));
        assert!(s.wants_sky() && quest(&s).is_none());
        assert_eq!(s.side_deed(Deed::Sky).len(), 1);
        assert!(!s.wants_sky() && quest(&s).unwrap().text.contains("3 Himmelssplitter"));
        s.grove = true;
        assert!(quest(&s).unwrap().text.contains("vier Lichter"));
        s.below = true;
        assert!(quest(&s).unwrap().done && quest(&s).unwrap().chapter() == CHAPTERS[1]);
    }
}
