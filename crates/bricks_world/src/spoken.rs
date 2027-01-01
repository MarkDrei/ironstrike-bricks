//! Which recording belongs to the words of a resident: `assets/voice/<id>.ogg`. Words that are not listed here stay silent.

use std::sync::LazyLock;

use crate::arrival::{GRUMBLES, LOST};
use crate::residents::{GIFT, PEOPLE, STAYS, Who};
use crate::story::{GLASS_ASKED, HEARTS_ASKED, HIDING, ORE_ASKED, RESCUE, SIDES, SINGING};
use crate::wreck::{DEEP, SHIP};
use crate::{hunt, knut, korbin};

/// Recording and words of everything the residents say.
pub static LINES: LazyLock<Vec<(&str, &str)>> = LazyLock::new(|| {
    let side = |title| SIDES.iter().find(|s| s.title == title).map_or("", |s| s.said);
    let mut all: Vec<(String, &str)> = Vec::new();
    for p in &PEOPLE {
        let mut add = |name: &str, words| all.push((format!("{}_{name}", p.id), words));
        if p.who == Who::Korbin {
            add("fest", p.party);
            continue;
        }
        if matches!(p.who, Who::Hunter | Who::Smuggler | Who::Pirate) {
            continue;
        }
        add("einzug", p.hello);
        add("wunsch", p.asks);
        add("danke", p.thanks);
        // The mirror images never sit at the fire, and what they tell first they tell later too.
        if p.who == Who::Mirror {
            continue;
        }
        add("sucht_1", p.seeks[0]);
        add("sucht_2", p.seeks[1]);
        if p.who == Who::Iron {
            continue;
        }
        add("wartet", p.again);
        // The siblings never come to the party.
        if !Who::SIBLINGS.contains(&p.who) {
            add("fest", p.party);
        }
        for (lines, letter) in p.talk.iter().zip(["a", "b"]) {
            lines
                .iter()
                .enumerate()
                .for_each(|(i, words)| add(&format!("plaudern_{letter}{}", i + 1), words));
        }
    }
    let mut row = |name: &str, lines: &[&'static str]| {
        all.extend(lines.iter().enumerate().map(|(i, words)| (format!("{name}_{}", i + 1), *words)));
    };
    row("marla_ankunft", &GRUMBLES.map(|g| g.1));
    row("bolko_ankunft", &LOST);
    row("marla_fund", &SHIP.finds().iter().map(|f| f.said).collect::<Vec<_>>());
    row("mirror_fund", &DEEP.finds().iter().map(|f| f.said).collect::<Vec<_>>());
    row("mirror_plaudern", Who::Mirror.person().talk[1]);
    row("iron_plaudern", Who::Iron.person().talk[1]);
    row("korbin_plaudern", Who::Korbin.person().talk[1]);
    row("jaeger_plaudern", Who::Hunter.person().talk[1]);
    row("knut_plaudern", Who::Smuggler.person().talk[1]);
    row("pirat_plaudern", Who::Pirate.person().talk[1]);
    row("knut_hallo", &knut::HELLO[..1]);
    row("pirat_hallo", &knut::HELLO[1..]);
    for (name, who) in [("knut", Who::Smuggler), ("pirat", Who::Pirate)] {
        let his = || knut::LININGS.iter().filter(move |l| l.who == who);
        row(&format!("{name}_wunsch"), &his().map(|l| l.asked).collect::<Vec<_>>());
        row(&format!("{name}_truhe"), &his().map(|l| l.done).collect::<Vec<_>>());
    }
    row("lumm_bergwerk", &RESCUE);
    row("fenn_hoehle", &HIDING);
    row("ilk_eis", &SINGING);
    let single = [
        ("marla_tafel_wunsch", SHIP.asked),
        ("marla_tafel", SHIP.hangs),
        ("marla_trude", SHIP.last.unwrap_or_default()),
        ("mirror_tafel_wunsch", DEEP.asked),
        ("mirror_tafel", DEEP.hangs),
        ("bolko_hammer", side("Bolkos Hammer")),
        ("bolko_glas_wunsch", GLASS_ASKED),
        ("bolko_glas", side("Klares Glas")),
        ("nimm_geschenk", GIFT),
        ("nimm_umzug", STAYS),
        ("nimm_blaues_licht", side("Blaues Licht")),
        ("nimm_himmel", side("Ein Himmel für unten")),
        ("nimm_siegel", side("Drei Siegel")),
        ("lumm_lampe_wunsch", HEARTS_ASKED),
        ("lumm_lampe", side("Lumms Stirnlampe")),
        ("fenn_stern", side("Der Hammer im Stern")),
        ("fenn_erz_wunsch", ORE_ASKED),
        ("fenn_zeichen", side("Fenns Zeichen")),
        ("iron_bauteile", side("Eisenwerk")),
        ("korbin_tuer", korbin::DOOR),
        ("korbin_harke", side("Korbins Harke")),
        ("korbin_getreide_wunsch", korbin::GRAIN_ASKED),
        ("korbin_getreide", side("Die letzten wilden Ähren")),
        ("korbin_karotten_wunsch", korbin::CARROTS_ASKED),
        ("korbin_karotten", side("Die letzten Karotten")),
        ("korbin_brot_wunsch", korbin::BREAD_ASKED),
        ("korbin_brot", side("Ein Brot für Korbin")),
        ("bolko_ofen", side("Bolkos Ofen")),
        ("jaeger_hallo", hunt::HELLO),
        ("jaeger_messer", side("Ein Messer für die Jagd")),
        ("jaeger_hase_wunsch", hunt::HARE_ASKED),
        ("jaeger_hase", side("Ein Hasenbraten")),
        ("jaeger_hirsch_wunsch", hunt::STAG_ASKED),
        ("jaeger_hirsch", side("Ein Hirschbraten")),
        ("jaeger_schwein_wunsch", hunt::BOAR_ASKED),
        ("jaeger_schwein", side("Fleisch vom Moorschwein")),
        ("jaeger_essen_wunsch", hunt::SUPPER_ASKED),
        ("jaeger_essen", side("Der letzte Samen")),
        ("iron_grill", side("Der Spieß, der sich dreht")),
    ];
    all.extend(single.map(|(id, words)| (id.to_string(), words)));
    all.into_iter().map(|(id, words)| (&*id.leak(), words)).collect()
});

/// These have words but are not recorded yet, and stay silent: all of the mirror images of Bolko
/// and the ferryman, Korbin and Knut with their mirror images and the oven, the narrator about hunger and the bag, and what changed for Marla's.
pub fn is_missing(id: &str) -> bool {
    id.starts_with("iron_")
        || id.starts_with("korbin_")
        || id.starts_with("jaeger_")
        || id.starts_with("knut_")
        || id.starts_with("pirat_")
        || id == "bolko_ofen"
        || id == "bolko_glas_wunsch"
        // Violet instead of red since berries are blue.
        || matches!(id, "fenn_wunsch" | "fenn_danke")
        || id.starts_with("faehrmann_unten_")
        || matches!(id, "erzaehler_hunger" | "erzaehler_leer" | "erzaehler_wieder")
        || ["mirror_tafel_wunsch", "mirror_plaudern_1", "mirror_plaudern_2", "mirror_plaudern_3"]
            .contains(&id)
}

/// The recording of these words, also when a remark in brackets follows.
pub fn recording(words: &str) -> Option<&'static str> {
    let is =
        |line: &str| words.strip_prefix(line).is_some_and(|rest| rest.is_empty() || rest.starts_with(" ("));
    LINES.iter().find(|(_, line)| is(line)).map(|(id, _)| *id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_has_words_and_its_own_recording() {
        assert_eq!(LINES.len(), 184);
        for (i, (id, words)) in LINES.iter().enumerate() {
            assert!(!words.is_empty(), "{id}");
            assert!(LINES[..i].iter().all(|other| other.0 != *id && other.1 != *words), "{id}");
            assert_eq!(recording(words), Some(*id));
        }
        for who in [Who::Mirror, Who::Iron] {
            assert!(who.person().talk.iter().flat_map(|t| t.iter()).all(|words| recording(words).is_some()));
        }
        let asks = Who::Marla.person().asks;
        assert_eq!(recording(&format!("{asks} (Deine Tasche ist voll.)")), Some("marla_wunsch"));
        assert_eq!(recording("Dafür brauche ich 6x Beeren."), None);
    }
}
