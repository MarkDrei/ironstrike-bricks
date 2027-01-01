//! The command console without its display: line editing, history, completion and parsing.
//! A new command needs an entry in `choices` (that is also its help) and in `parse`.

use crate::Item;
use crate::animals::Species;
use crate::creatures::Kind;
use crate::items::ITEMS;
use crate::residents::{PEOPLE, Who};
use crate::spoken::{LINES, is_missing};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Help,
    SpawnBoat,
    SpawnFire,
    SpawnCreature(Kind),
    SpawnAnimal(Species),
    /// Blocks break this many times faster.
    Mining(f32),
    /// Hour of the day.
    Time(f32),
    /// Days pass this many times faster.
    TimeSpeed(f32),
    Give(Item, u32),
    Food(f32),
    Unease(f32),
    /// This many letters are found and their tasks done.
    Story(usize),
    /// This many pieces of Marla's ship hang on the board.
    Marla(usize),
    Deep(usize),
    Iron(usize),
    Korbin(usize),
    Hunt(usize),
    /// How many linings he has made, above or below.
    Knut(Who, usize),
    Respawn,
    /// Begin to fly, or stop it.
    Fly,
    /// Start a new game, with this seed or a random one.
    New(Option<u64>),
    /// x, height (or on the ground), z.
    Teleport(f32, Option<f32>, f32),
    /// Go to a parallel world, same place.
    World(i32),
    /// Go to the world with finished buildings.
    Showcase,
    /// Somebody comes to the fire as if for the first time, or all for the party.
    Guest(Option<Who>),
    /// Show where the time of a frame goes, or hide it.
    Perf,
    /// Speak a text.
    Voice(&'static str),
}

/// One word that can follow, with its explanation.
pub type Choice = (&'static str, &'static str);

/// Recordings in `assets/voice`, texts in `docs/story.md`; those of the residents are in `spoken.rs`.
const VOICES: &[Choice] = &[
    ("brief_1", "Werkbank"),
    ("brief_2", "Beeren"),
    ("brief_3", "Fackeln"),
    ("brief_4", "Haus und Bett"),
    ("brief_5", "Boot"),
    ("brief_6", "andere Welten"),
    ("brief_7", "bezahlt"),
    ("brief_8", "Fietes Lager"),
    ("faehrmann_1", "erste Begegnung"),
    ("faehrmann_2", "der mit den Briefen"),
    ("faehrmann_3", "Weltwechsel"),
    ("faehrmann_licht", "Bootslaterne"),
    ("faehrmann_4", "Warnung"),
    ("faehrmann_5", "Fietes Schulden"),
    ("faehrmann_6", "drei Glutblumen"),
    ("faehrmann_7", "Pfand"),
    ("faehrmann_unten_1", "unten: eigenes Boot"),
    ("faehrmann_unten_2", "unten: offene Fahrten"),
    ("faehrmann_unten_3", "unten: kein Ende"),
    ("faehrmann_unten_4", "unten: Himmelsbaum"),
    ("faehrmann_unten_5", "unten: ein Licht"),
    ("erzaehler_ankunft", "ganz am Anfang"),
    ("erzaehler_fiete", "bei Fietes Haus"),
    ("erzaehler_zuhause", "das erste Zuhause"),
    ("erzaehler_nachbar", "der erste Nachbar"),
    ("erzaehler_leer", "die Tasche ist leer"),
    ("erzaehler_wieder", "alles ist wieder da"),
    ("erzaehler_welten", "zum ersten Mal oben"),
    ("erzaehler_unten", "zum ersten Mal unten"),
    ("erzaehler_alle", "alle haben ein Zuhause"),
    ("erzaehler_lager", "in Fietes Lager"),
    ("erzaehler_hunger", "zum ersten Mal hungrig"),
    ("traum", "nach dem Tod"),
];

fn voices() -> impl Iterator<Item = Choice> {
    let name = |id: &str| PEOPLE.iter().find(|p| id.starts_with(p.id)).map_or("", |p| p.name);
    VOICES
        .iter()
        .copied()
        .chain(LINES.iter().map(move |(id, _)| (*id, name(id))))
        .filter(|(id, _)| !is_missing(id))
}

/// What can follow these complete words.
fn choices(words: &[&str]) -> Vec<Choice> {
    let fixed: &[Choice] = match words {
        ["give"] => return ITEMS.iter().map(|&(_, id, name)| (id, name)).collect(),
        ["voice"] => return voices().collect(),
        [] => &[
            ("help", "alle Befehle"),
            ("spawn", "etwas in die Welt setzen"),
            ("set", "Einstellungen zum Testen"),
            ("give", "Gegenstand in die Tasche legen"),
            ("respawn", "zum Startpunkt in der Heimat"),
            ("fly", "fliegen, und wieder landen"),
            ("new", "neue Welt, auch mit Seed: /new 42 (die alte bleibt, siehe Pause)"),
            ("teleport", "zu einem Ort: X Z oder X Y Z"),
            ("world", "in eine andere Welt, 0 = Heimat"),
            ("bauten", "Ausstellung fertiger Häuser und Türme, zurück mit /respawn"),
            ("guest", "Besuch am Lagerfeuer, sofort und wie beim ersten Mal"),
            ("voice", "Sprachaufnahme abspielen"),
            ("perf", "Zeitmessung: was ein Bild kostet, und wieder aus"),
        ],
        ["spawn"] => &[
            ("boat", "Boot auf das Wasser vor dir"),
            ("fire", "Lagerfeuer vor dir"),
            ("toad", "Moorkröte"),
            ("crawler", "Wurzelkriecher"),
            ("crab", "Schädelkrabbe"),
            ("shade", "Schatten"),
            ("golem", "Steinling"),
            ("hooded", "Kapuzenwache"),
            ("spirit", "Flussgeist"),
            ("stag", "Hirsch"),
            ("doe", "Reh"),
            ("fawn", "Kitz"),
            ("reindeer", "Rentier"),
            ("hare", "Hase"),
            ("snow_hare", "Schneehase"),
            ("fox", "Fuchs"),
            ("fennec", "Wüstenfuchs"),
            ("hedgehog", "Igel"),
            ("squirrel", "Eichhörnchen"),
            ("duck", "Ente"),
            ("penguin", "Pinguin"),
            ("red_panda", "Roter Panda"),
            ("peacock", "Pfau"),
            ("sheep", "Schaf"),
            ("bear", "Bär"),
            ("owl", "Eule"),
            ("ibex", "Steinbock"),
            ("turtle", "Schildkröte"),
            ("flamingo", "Flamingo"),
            ("gaunt_hare", "Dürrer Hase"),
            ("gaunt_stag", "Dürrer Hirsch"),
            ("mire_boar", "Moorschwein"),
        ],
        ["set"] => &[
            ("mining", "Abbau-Tempo, 1 = normal"),
            ("food", "Wie satt du bist, 0 bis 100"),
            ("unease", "Unbehagen, 0 bis 100"),
            ("marla", "Fundstücke von Marlas Schiff, 0 bis 8"),
            ("deep", "Marlas gesunkene Fundstücke, 0 bis 4"),
            (
                "hunt",
                "Der untere Korbin: 1 = angesprochen, 2 = Messer, 3 = Grill, 4 = Hase, 5 = Hirsch, 6 = Schwein, 7 = Essen",
            ),
            (
                "korbin",
                "Korbin: 1 = angesprochen, 2 = Baum, 3 = Harke, 4 = Getreide, 5 = Karotten, 6 = Ofen, 7 = Brot",
            ),
            ("knut", "Knut oben: 1 = Kirschholz, 2 = Quarzglas, 3 = Eisen und Kristalle"),
            ("pirat", "Knut unten: 1 = Wurzelgeflecht, 2 = Steinherzen"),
            ("bolko", "Der andere Bolko: 1 = Schlüssel gefunden, 2 = aufgezogen, 3 = Eisenwerk"),
            ("story", "Gefundene Briefe, 6 = alle Rezepte"),
            ("time", "Uhrzeit, 0 bis 24"),
            ("timespeed", "Tempo der Tageszeit, 1 = normal, 0 = steht"),
        ],
        // Examples; any number works.
        ["set", "mining"] => &[("1", "normal"), ("3", ""), ("10", ""), ("1000", "sofort")],
        ["set", "food"] => &[("0", "hungrig"), ("50", ""), ("100", "satt")],
        ["set", "unease"] => {
            &[("0", "ruhig"), ("45", "Herzklopfen"), ("75", "beunruhigt"), ("95", "Schatten")]
        }
        ["set", "marla"] => {
            &[("0", "Tafel hängt"), ("4", ""), ("5", "Kompass"), ("6", "Linse"), ("8", "alles")]
        }
        ["set", "deep"] => {
            &[("0", "Tafel hängt"), ("1", "Uhr"), ("2", "Anker"), ("3", "Bertas Schatten"), ("4", "alles")]
        }
        ["set", "knut"] => &[("0", "von vorn"), ("1", "Kirschholz"), ("3", "alles")],
        ["set", "pirat"] => &[("0", "von vorn"), ("1", "Wurzelgeflecht"), ("2", "alles")],
        ["set", "hunt"] => &[("0", "von vorn"), ("2", "Messer"), ("3", "Grill"), ("6", "Schwein")],
        ["set", "korbin"] => &[("0", "von vorn"), ("2", "Baum"), ("5", "Karotten"), ("7", "Brot")],
        ["set", "bolko"] => &[("0", "von vorn"), ("1", "Schlüssel"), ("2", "aufgezogen"), ("3", "Eisenwerk")],
        ["set", "story"] => &[("0", "von vorn"), ("6", "alle Rezepte"), ("7", "bezahlt")],
        ["teleport"] => &[("0 0", "Mitte der Welt"), ("1000 0", "nach Osten"), ("0 1000", "nach Süden")],
        ["world"] => &[("0", "Heimat"), ("1", ""), ("2", ""), ("-1", ""), ("-2", "")],
        ["guest"] => &[
            ("marla", "treibt auf einer Planke an"),
            ("bolko", "kommt mit zu viel Gepäck"),
            ("nimm", "schaut erst aus dem Dunkeln"),
            ("party", "Strandparty mit allen dreien"),
        ],
        ["set", "time"] => &[("6.5", "Morgen"), ("12", "Mittag"), ("18", "Abend"), ("22", "Nacht")],
        ["set", "timespeed"] => &[("0", "steht"), ("1", "normal"), ("20", ""), ("60", "")],
        ["give", _] => &[("1", ""), ("10", ""), ("99", "")],
        _ => &[],
    };
    fixed.to_vec()
}

/// Whether this text was recorded already.
pub fn has_voice(id: &str) -> bool {
    voices().any(|(v, _)| v == id)
}

/// Splits into the complete words and the one being typed.
fn split(line: &str) -> (Vec<&str>, &str) {
    let line = line.trim_start().trim_start_matches('/');
    let (done, last) = line.rsplit_once(' ').unwrap_or(("", line));
    (done.split_whitespace().collect(), last)
}

/// Words that fit what is being typed.
pub fn options(line: &str) -> Vec<Choice> {
    let (words, last) = split(line);
    choices(&words).into_iter().filter(|(w, _)| w.starts_with(last)).collect()
}

/// The line with the word being typed replaced by a chosen one.
pub fn choose(line: &str, word: &str) -> String {
    let (_, last) = split(line);
    format!("{}{word} ", &line[..line.len() - last.len()])
}

/// Tab: completes as far as the word is unambiguous.
pub fn complete(line: &str) -> String {
    let fitting = options(line);
    let Some(&(first, _)) = fitting.first() else { return line.into() };
    if fitting.len() == 1 {
        return choose(line, first);
    }
    let common = (0..=first.len())
        .rev()
        .find(|&n| fitting.iter().all(|(w, _)| w.starts_with(&first[..n])))
        .unwrap_or(0);
    let (_, last) = split(line);
    format!("{}{}", line, &first[last.len().min(common)..common])
}

/// One line per command.
pub fn help() -> String {
    let mut out = String::new();
    for (command, about) in choices(&[]) {
        let next = choices(&[command]);
        let mut more: Vec<_> = next.iter().map(|(w, _)| *w).take(3).collect();
        more.extend((next.len() > 3).then_some("..."));
        out += &format!("/{command} {}  - {about}\n", more.join(" | "));
    }
    out + "Tab: ergänzen, Pfeil hoch / runter: letzte Befehle, Esc: zu"
}

pub fn parse(line: &str) -> Result<Command, String> {
    let words: Vec<&str> = line.trim().trim_start_matches('/').split_whitespace().collect();
    let number = |text: &str, max: f32| match text.replace(',', ".").parse::<f32>() {
        Ok(v) if (0.0..=max).contains(&v) => Ok(v),
        _ => Err(format!("{text}: Zahl von 0 bis {max} erwartet")),
    };
    let place = |text: &str| match text.replace(',', ".").parse::<f32>() {
        // Further out the numbers get too coarse for smooth walking.
        Ok(v) if v.abs() <= 100_000.0 => Ok(v),
        _ => Err(format!("{text}: Zahl von -100000 bis 100000 erwartet")),
    };
    match words[..] {
        ["help"] => Ok(Command::Help),
        ["spawn", "boat"] => Ok(Command::SpawnBoat),
        ["spawn", "fire"] => Ok(Command::SpawnFire),
        ["spawn", "toad"] => Ok(Command::SpawnCreature(Kind::Toad)),
        ["spawn", "crawler"] => Ok(Command::SpawnCreature(Kind::Crawler)),
        ["spawn", "crab"] => Ok(Command::SpawnCreature(Kind::Crab)),
        ["spawn", "shade"] => Ok(Command::SpawnCreature(Kind::Shade)),
        ["spawn", "golem"] => Ok(Command::SpawnCreature(Kind::Golem)),
        ["spawn", "hooded"] => Ok(Command::SpawnCreature(Kind::Hooded)),
        ["spawn", "spirit"] => Ok(Command::SpawnCreature(Kind::Spirit)),
        ["spawn", id] if let Some(s) = Species::ALL.into_iter().find(|s| s.traits().id == id) => {
            Ok(Command::SpawnAnimal(s))
        }
        ["set", "mining", v] => number(v, 1e6).map(Command::Mining),
        ["set", "time", v] => number(v, 24.0).map(Command::Time),
        ["set", "timespeed", v] => number(v, 1000.0).map(Command::TimeSpeed),
        ["new"] => Ok(Command::New(None)),
        ["new", seed] => match seed.parse() {
            Ok(seed) => Ok(Command::New(Some(seed))),
            Err(_) => Err(format!("{seed}: ganze Zahl ab 0 erwartet")),
        },
        ["respawn"] => Ok(Command::Respawn),
        ["fly"] => Ok(Command::Fly),
        ["bauten"] => Ok(Command::Showcase),
        ["perf"] => Ok(Command::Perf),
        ["teleport", x, z] => Ok(Command::Teleport(place(x)?, None, place(z)?)),
        ["teleport", x, y, z] => {
            Ok(Command::Teleport(place(x)?, Some(place(y)?.clamp(-60.0, 200.0)), place(z)?))
        }
        ["world", n] => match n.parse() {
            Ok(n) if (-1000..=1000).contains(&n) => Ok(Command::World(n)),
            _ => Err(format!("{n}: ganze Zahl erwartet, z. B. -1")),
        },
        ["guest", "party"] => Ok(Command::Guest(None)),
        ["guest", id] if let Some(w) = Who::ALL.into_iter().find(|w| w.person().id == id) => {
            Ok(Command::Guest(Some(w)))
        }
        ["voice", id] => match voices().find(|(v, _)| *v == id) {
            Some((id, _)) => Ok(Command::Voice(id)),
            None => Err(format!("{id}: keine Aufnahme")),
        },
        ["set", "unease", n] => number(n, 100.0).map(Command::Unease),
        ["set", "food", n] => number(n, 100.0).map(Command::Food),
        ["set", "marla", n] => number(n, 8.0).map(|n| Command::Marla(n as usize)),
        ["set", "deep", n] => number(n, 4.0).map(|n| Command::Deep(n as usize)),
        ["set", "hunt", n] => number(n, 7.0).map(|n| Command::Hunt(n as usize)),
        ["set", "korbin", n] => number(n, 7.0).map(|n| Command::Korbin(n as usize)),
        ["set", "knut", n] => number(n, 3.0).map(|n| Command::Knut(Who::Smuggler, n as usize)),
        ["set", "pirat", n] => number(n, 2.0).map(|n| Command::Knut(Who::Pirate, n as usize)),
        ["set", "bolko", n] => number(n, 3.0).map(|n| Command::Iron(n as usize)),
        ["set", "story", n] => number(n, 8.0).map(|n| Command::Story(n as usize)),
        ["give", id, n] => {
            let item = Item::from_id(id).ok_or(format!("{id}: kein Gegenstand"))?;
            number(n, 999.0).map(|n| Command::Give(item, n as u32))
        }
        [] => Err("Befehl fehlt, /help zeigt alle".into()),
        _ if !choices(&words).is_empty() => {
            let next: Vec<_> = choices(&words).iter().map(|(w, _)| *w).take(6).collect();
            Err(format!("Es fehlt noch etwas, z. B. {}", next.join(", ")))
        }
        _ => Err(format!("{}: unbekannt, /help zeigt alle Befehle", words.join(" "))),
    }
}

/// The line being edited and the commands of this session.
#[derive(Default, Debug)]
pub struct Input {
    pub line: String,
    history: Vec<String>,
    /// Entry of the history on display; its length means the new line.
    at: usize,
}

impl Input {
    /// Take the line for execution and remember it.
    pub fn submit(&mut self) -> String {
        let line = std::mem::take(&mut self.line).trim().to_string();
        if line.len() > 1 && self.history.last() != Some(&line) {
            self.history.push(line.clone());
        }
        self.at = self.history.len();
        line
    }

    /// Arrow keys: -1 = older, 1 = newer.
    pub fn browse(&mut self, step: isize) {
        self.at = self.at.saturating_add_signed(step).min(self.history.len());
        self.line = self.history.get(self.at).cloned().unwrap_or("/".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story::{LETTERS, NARRATIONS, TALKS};

    fn words(line: &str) -> Vec<&'static str> {
        options(line).into_iter().map(|(w, _)| w).collect()
    }

    #[test]
    fn options_follow_the_typing() {
        assert_eq!(
            words("/"),
            [
                "help", "spawn", "set", "give", "respawn", "fly", "new", "teleport", "world", "bauten",
                "guest", "voice", "perf"
            ]
        );
        assert_eq!(words("/s"), ["spawn", "set"]);
        let monsters = ["boat", "fire", "toad", "crawler", "crab", "shade", "golem", "hooded", "spirit"];
        assert_eq!(words("/spawn ")[..9], monsters);
        assert_eq!(words("/spawn ")[9..], Species::ALL.map(|s| s.traits().id));
        assert_eq!(words("/spawn fi"), ["fire"]);
        assert!(words("/spawn x").is_empty() && words("/spawn boat ").is_empty());
    }

    #[test]
    fn tab_completes_as_far_as_it_is_clear() {
        assert_eq!(complete("/sp"), "/spawn ");
        assert_eq!(complete("/s"), "/s");
        assert_eq!(complete("/set t"), "/set time");
        assert_eq!(complete("/set times"), "/set timespeed ");
        assert_eq!(complete("/spawn bo"), "/spawn boat ");
        assert_eq!(complete("/nothing"), "/nothing");
        assert_eq!(choose("/set mi", "mining"), "/set mining ");
    }

    #[test]
    fn parses_commands_and_explains_mistakes() {
        assert_eq!(parse("/spawn boat "), Ok(Command::SpawnBoat));
        assert_eq!(parse("/give wood 10"), Ok(Command::Give(Item::Block(crate::Block::Wood), 10)));
        assert!(parse("/give sword 1").unwrap_err().contains("sword"));
        assert_eq!(parse("/respawn"), Ok(Command::Respawn));
        assert_eq!(parse("/new 42"), Ok(Command::New(Some(42))));
        assert_eq!(parse("/new"), Ok(Command::New(None)));
        assert!(parse("/new -1").is_err() && parse("/new haus").is_err());
        assert_eq!(parse("/set story 6"), Ok(Command::Story(6)));
        assert_eq!(parse("/teleport -20 30.5"), Ok(Command::Teleport(-20.0, None, 30.5)));
        assert_eq!(parse("/teleport 1 50 2"), Ok(Command::Teleport(1.0, Some(50.0), 2.0)));
        assert!(parse("/teleport 1 inf").is_err() && parse("/teleport 1").is_err());
        assert_eq!(parse("/world -1"), Ok(Command::World(-1)));
        assert_eq!(parse("/set mining 2,5"), Ok(Command::Mining(2.5)));
        assert_eq!(parse("/set time 25"), Err("25: Zahl von 0 bis 24 erwartet".into()));
        assert!(parse("/set mining NaN").is_err());
        assert!(parse("/spawn").unwrap_err().contains("boat"));
        assert_eq!(parse("/voice traum"), Ok(Command::Voice("traum")));
        assert_eq!(parse("/guest nimm"), Ok(Command::Guest(Some(Who::Nimm))));
        assert_eq!(parse("/guest party"), Ok(Command::Guest(None)));
        assert!(parse("/voice brief_9").is_err());
        assert!(parse("/swim").unwrap_err().contains("unbekannt"));
        assert!(parse("/").is_err());
    }

    #[test]
    fn every_offered_command_exists() {
        let mut open = vec![String::from("/")];
        while let Some(line) = open.pop() {
            for (word, _) in options(&line) {
                let next = choose(&line, word);
                if options(&next).is_empty() {
                    assert!(parse(&next).is_ok(), "{next}");
                } else {
                    open.push(next);
                }
            }
        }
    }

    #[test]
    fn every_voice_has_a_recording() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/voice");
        for (id, _) in voices() {
            assert!(folder.join(format!("{id}.ogg")).is_file(), "{id}");
        }
        assert_eq!(voices().count(), std::fs::read_dir(folder).unwrap().count(), "all can be heard");
        for id in NARRATIONS.iter().map(|n| n.id).chain(TALKS).chain(LETTERS.iter().map(|l| l.id)) {
            assert!(has_voice(id) || is_missing(id), "{id}");
        }
    }

    #[test]
    fn history_goes_back_and_forth() {
        let mut i = Input::default();
        for line in ["/help", "/spawn boat", "/spawn boat"] {
            i.line = line.into();
            i.submit();
        }
        i.browse(-1);
        assert_eq!(i.line, "/spawn boat");
        i.browse(-1);
        i.browse(-1);
        assert_eq!(i.line, "/help");
        i.browse(1);
        i.browse(1);
        assert_eq!(i.line, "/");
    }
}
