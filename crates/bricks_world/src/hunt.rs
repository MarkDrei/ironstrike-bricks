//! Korbin's mirror image: in world -1 he sits in the same place as the one above, which is never explained, eats maggots and longs
//! for "Ein ordentliches Stück Fleisch" (user decision 2027-01-01). Only below home there is game, and little of it.

use crate::korbin;
use crate::residents::Who;
use crate::ruins::Site;
use crate::story::{Deed, SIDES};
use crate::{Inventory, Item, Story};

/// On his door while he is not there yet.
pub const NOTE: &str = "Bin Würmer suchen. Nichts anfassen. Es ist sowieso nichts da.";
pub const HELLO: &str = "Halt! ... Kein Hase. Schade. Ich bin Korbin. Setz dich, aber nicht auf das Abendessen. Das ist eine Made. Nimm dir \
                         eine, die weißen sind mild.";
pub const HARE_ASKED: &str = "In dieser Welt lebt noch ein Hase. Vielleicht zwei, dann mögen sie sich nicht. Geh langsam, sonst siehst du \
                              nur seine Ohren. Roh esse ich ihn nicht, ich habe Grundsätze. Seit gestern. Für den Grill brauchst du \
                              Bolko. Der ist zur Hälfte aus Blech und ganz aus Ideen.";
pub const STAG_ASKED: &str = "Ein Hase ist eine Vorspeise. Durch Welt -2 zieht noch ein Hirsch. Selten. Er hört alles, sogar Hunger. Geh \
                              ganz langsam heran und triff beim ersten Mal. Brate ihn und bring mir ein Stück.";
pub const BOAR_ASKED: &str = "Fleisch verdirbt, und der Winter dauert hier unten das ganze Jahr. Das Moorschwein aus Welt -3 wird beim \
                              Trocknen nur besser. Aber es wehrt sich. Wenn es scharrt, geh zur Seite. Ich bin einmal stehen \
                              geblieben. Seitdem sitze ich viel. Bring mir sein Fleisch, roh, dann zeige ich dir das Dörren.";
pub const SUPPER_ASKED: &str = "Heute wird gefeiert. Ich habe den Tisch gedeckt. Der Tisch ist ein Stein. Bring einen Hirschbraten mit, \
                                dann essen wir zusammen, wie Leute. Ich muss dir dabei etwas sagen.";
/// What he hands over with his first words.
pub const MAGGOTS: u32 = 3;

/// His next words, and the deed that goes with them. He takes what he asked for.
pub fn talk(story: &Story, bag: &mut Inventory, turn: usize) -> (&'static str, Option<Deed>) {
    let wants = [
        (Deed::Hare, Item::RoastHare, HARE_ASKED),
        (Deed::Venison, Item::RoastVenison, STAG_ASKED),
        (Deed::Boar, Item::RawBoar, BOAR_ASKED),
        (Deed::Supper, Item::RoastVenison, SUPPER_ASKED),
    ];
    let deed = match wants.into_iter().find(|w| !story.has(w.0)) {
        _ if story.met & Who::Hunter.bit() == 0 => return (HELLO, None),
        _ if !story.has(Deed::Knife) => Deed::Knife,
        Some((deed, item, asked)) => {
            if bag.count(item) == 0 {
                return (asked, None);
            }
            bag.remove(item, 1);
            deed
        }
        None => {
            let lines = Who::Hunter.person().talk[1];
            return (lines[turn % lines.len()], None);
        }
    };
    (SIDES.iter().find(|s| (s.goal)(deed)).map_or("", |s| s.said), Some(deed))
}

/// Where his feet are, in front of the barred door.
pub fn stands(seed: u64) -> [f32; 3] {
    korbin::front(Site::Burrow.place(seed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::Generator;
    use crate::story::Goal;

    #[test]
    fn he_lives_in_the_same_place_as_the_one_above() {
        for seed in [731, 1234, 7, 99] {
            let ([x, _, z], [dx, y, dz]) = (Site::Den.place(seed), Site::Burrow.place(seed));
            assert_eq!([x, z], [dx, dz]);
            let g = Generator::new(seed, -1);
            assert!(y > 0 && y == g.height(x, z), "seed {seed}: {y}");
        }
    }

    #[test]
    fn he_wants_one_piece_of_meat_after_the_other() {
        let g = Generator::new(731, 0);
        let (mut s, mut bag) = (Story::after(6), Inventory::default());
        s.sides = 0;
        let open = |s: &Story| {
            let all = s.quests(&g).into_iter().filter(|q| !q.done && matches!(q.goal, Goal::Hunt(_)));
            all.map(|q| q.goal).collect::<Vec<_>>()
        };
        assert_eq!((talk(&s, &mut bag, 0), open(&s)), ((HELLO, None), vec![]));
        s.met |= Who::Hunter.bit();
        let next = |s: &mut Story, bag: &mut Inventory, deed: Deed| {
            let (words, done) = talk(s, bag, 0);
            assert!(done == Some(deed) && words.len() > 40, "{deed:?}: {words}");
            assert_eq!(s.side_deed(deed).len(), 1);
        };
        next(&mut s, &mut bag, Deed::Knife);
        assert_eq!((talk(&s, &mut bag, 0), open(&s)), ((HARE_ASKED, None), vec![Goal::Hunt(0)]));
        assert!(s.wants_grill() && s.side_deed(Deed::Grill).len() == 1 && !s.wants_grill());
        for (i, deed, item) in [
            (1, Deed::Hare, Item::RoastHare),
            (2, Deed::Venison, Item::RoastVenison),
            (3, Deed::Boar, Item::RawBoar),
            (4, Deed::Supper, Item::RoastVenison),
        ] {
            assert_eq!((talk(&s, &mut bag, 0).1, open(&s)), (None, vec![Goal::Hunt(i)]));
            bag.add(item, 1);
            next(&mut s, &mut bag, deed);
            assert_eq!(bag.count(item), 0);
        }
        assert!(open(&s).is_empty() && talk(&s, &mut bag, 0).0 != talk(&s, &mut bag, 1).0);
    }
}
