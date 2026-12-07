//! Side by side translate gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::writing::{
    SideBySideTranslateProps, TranslateLanguage, TranslatePair, TranslateStatus, side_by_side_translate,
};

fn notice(translated: usize) -> Vec<Vec<TranslatePair>> {
    let pairs = [
        (
            "Sehr geehrte Damen und Herren, leider verzögert sich die Lieferung der Bestellung 4471-B um \
             voraussichtlich neun Werktage.",
            "Dear team, unfortunately delivery of order 4471-B will be delayed by an expected nine working days.",
        ),
        (
            "Grund ist ein Engpass bei den Edelstahlgehäusen, die wir von einem Zulieferer in Linz beziehen.",
            "The cause is a shortage of the stainless steel housings we source from a supplier in Linz.",
        ),
        (
            "Die Sensoren selbst sind fertig geprüft und lagern bereits bei uns.",
            "The sensors themselves have passed testing and are already in our warehouse.",
        ),
        (
            "Auf Wunsch liefern wir die ersten 120 Einheiten sofort in Kunststoffgehäusen und tauschen diese später \
             kostenlos aus.",
            "If you wish, we can ship the first 120 units now in plastic housings and replace them later at no cost.",
        ),
        (
            "Bitte beachten Sie, dass die Kunststoffvariante nur bis 60 °C zugelassen ist.",
            "Please note that the plastic version is only rated up to 60 °C.",
        ),
        (
            "Geben Sie uns bis Freitag, den 6. November, Bescheid, welche Variante Sie bevorzugen.",
            "Let us know by Friday 6 November which option you prefer.",
        ),
        (
            "Für die Unannehmlichkeiten bitten wir um Entschuldigung.",
            "We apologise for the inconvenience.",
        ),
    ];
    let mut out: Vec<Vec<TranslatePair>> = vec![Vec::new(), Vec::new(), Vec::new()];
    for (n, (src, tgt)) in pairs.iter().enumerate() {
        let mut p = TranslatePair::new(format!("s{}", n.saturating_add(1)), *src);
        if n < translated {
            p = p.target(*tgt);
        }
        let at = if n < 2 {
            0
        } else if n < 5 {
            1
        } else {
            2
        };
        if let Some(para) = out.get_mut(at) {
            para.push(p);
        }
    }
    out
}

fn langs() -> (TranslateLanguage, TranslateLanguage) {
    (
        TranslateLanguage::new("German", "de"),
        TranslateLanguage::new("English", "en"),
    )
}

/// A supplier's notice, a pair pinned from outside, an error partway and empty.
pub fn render() -> Element {
    let (de, en) = langs();
    page_frame(
        "Side by side translate",
        "Source and translation side by side, sentence against sentence.",
        [
            example(
                "A delay notice",
                side_by_side_translate(
                    SideBySideTranslateProps::new(de.clone(), en.clone(), notice(7)).on_retry(|| {}),
                ),
            ),
            example(
                "A pair pinned from outside",
                side_by_side_translate(SideBySideTranslateProps::new(de.clone(), en.clone(), notice(7)))
                    .active_id(Some("s4".to_owned())),
            ),
            example(
                "Error partway",
                side_by_side_translate(
                    SideBySideTranslateProps::new(de.clone(), en.clone(), notice(4))
                        .status(TranslateStatus::Error)
                        .error(Some(
                            "The translation quota for this workspace ran out after 4 of 7 sentences. Raise the \
                             limit in Billing, then retry."
                                .into(),
                        ))
                        .on_retry(|| {}),
                ),
            ),
            example(
                "Empty",
                side_by_side_translate(SideBySideTranslateProps::new(de, en, Vec::new())),
            ),
        ],
    )
    .into_element()
}

/// Light a pair by focusing its source sentence.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "side-by-side-translate-sentence")?;
    s.frame("lit")?;
    Ok(())
}
