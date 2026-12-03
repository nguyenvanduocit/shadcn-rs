//! Translate toggle: a team thread in three languages, each message switching in place, and every state.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, Signal, clock, div};

use super::stack;
use crate::conversation::{TranslateLanguage, TranslateStatus, translate_toggle};
use crate::gallery::{example, page_frame};

const FR: &str = "Le colis est arrivé ouvert. Il manque deux pièces de la commande.";
const EN: &str = "The parcel arrived open. Two parts of the order are missing.";
const LONG: &str = "Thanks for the quick reply. We checked the delivery note: the courier signed for it at 14:20, \
                    but the box was already damaged on one side. Could you send the two missing parts with the same \
                    courier, and tell us whether we should keep the box for the claim?";
const LONG_FR: &str = "Merci pour la réponse rapide. Nous avons vérifié le bon de livraison : le livreur l'a signé à \
                       14 h 20, mais la boîte était déjà abîmée sur un côté. Pouvez-vous envoyer les deux pièces \
                       manquantes avec le même livreur ?";

fn french() -> TranslateLanguage {
    TranslateLanguage::new("fr", "French")
}

fn english() -> TranslateLanguage {
    TranslateLanguage::new("en", "English")
}

/// A label over its example.
fn labelled(label: &'static str, body: impl IntoElement) -> Div {
    stack(8.0)
        .width(400.0)
        .child(div().text_size(12.0).font_weight(500).opacity(0.6).child(label))
        .child(body)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        // Not translated yet: the first press asks, and the translation arrives 900 ms later.
        let arrived = Signal::new(None::<String>);
        let ask = move || {
            let _t = clock::after(Duration::from_millis(900), move || arrived.set(Some(EN.to_owned())));
        };
        let thread = stack(16.0)
            .width(420.0)
            .child(translate_toggle(LONG_FR.to_owned(), french(), english()).translation(Some(LONG.to_owned())))
            .child(
                translate_toggle(
                    "Die Ersatzteile gehen morgen früh raus.".to_owned(),
                    TranslateLanguage::new("de", "German"),
                    english(),
                )
                .translation(Some("The spare parts go out tomorrow morning.".to_owned())),
            )
            .child(
                translate_toggle(
                    "Perfeito, obrigado! Guardamos a caixa.".to_owned(),
                    TranslateLanguage::new("pt", "Portuguese"),
                    english(),
                )
                .translation(move || arrived.get())
                .on_translate(ask),
            );
        let states = div()
            .display(Display::Flex)
            .flex_wrap(true)
            .gap(32.0)
            .child(labelled(
                "Translated",
                translate_toggle(FR.to_owned(), french(), english()).translation(Some(EN.to_owned())),
            ))
            .child(labelled(
                "Showing the original",
                translate_toggle(FR.to_owned(), french(), english())
                    .translation(Some(EN.to_owned()))
                    .default_view(crate::conversation::TranslateView::Original),
            ))
            .child(labelled(
                "Not translated yet",
                translate_toggle(FR.to_owned(), french(), english()).on_translate(|| {}),
            ))
            .child(labelled(
                "Translating",
                translate_toggle(FR.to_owned(), french(), english()).status(TranslateStatus::Translating),
            ))
            .child(labelled(
                "Could not translate",
                translate_toggle(FR.to_owned(), french(), english())
                    .status(TranslateStatus::Error)
                    .on_translate(|| {}),
            ))
            .child(labelled(
                "Disabled",
                translate_toggle(FR.to_owned(), french(), english())
                    .translation(Some(EN.to_owned()))
                    .disabled(true),
            ))
            .child(labelled(
                "Long, both lengths reserved",
                translate_toggle(LONG_FR.to_owned(), french(), english()).translation(Some(LONG.to_owned())),
            ));
        page_frame(
            "Translate toggle",
            "A message in two languages that never jumps: switching crossfades in place, and the block is as tall \
             as the longer version.",
            [example("Team thread", thread), example("States", states)],
        )
    })
    .into_element()
}

/// The thread, the first message switched to its original, then the last one translated.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("translated")?;
    crate::gallery::click_named(s, "translate-toggle-button")?;
    s.wait(Duration::from_millis(250));
    s.frame("original")?;
    Ok(())
}
