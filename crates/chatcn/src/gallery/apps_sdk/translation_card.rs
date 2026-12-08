//! Demonstration and state examples for translation card.

use crate::apps_sdk::{
    TranslationCardPair, TranslationCardProps, TranslationCardSide, WidgetLoadingProps,
    WidgetSkeletonsProps as PlaceholderProps, translation_card, widget_loading, widget_skeletons as placeholder,
};
use crate::gallery::{example, page_frame};
use crate::{ChatcnStream, script as run};
use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Show sample data and alternate states.
pub fn render() -> Element {
    once::component(|| {
        let stream = ChatcnStream::play(
            run()
                .assistant()
                .wait(Duration::from_millis(320))
                .text("Widget ready")
                .build(),
        );
        page_frame(
            "Translation card",
            "",
            [
                example(
                    "Compare aligned phrases",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            translation_card(
                                TranslationCardProps::default()
                                    .from(TranslationCardSide::default().lang("en".into()))
                                    .to(TranslationCardSide::default().lang("es".into()))
                                    .pairs(vec![
                                        TranslationCardPair::default()
                                            .source("See you tomorrow.".into())
                                            .target("Hasta mañana.".into()),
                                    ]),
                            )
                        },
                    ),
                ),
                example(
                    "Translation still arriving",
                    translation_card(
                        TranslationCardProps::default()
                            .from(TranslationCardSide::default().lang("en".into()))
                            .to(TranslationCardSide::default().lang("es".into()))
                            .pairs(vec![
                                TranslationCardPair::default()
                                    .source("See you tomorrow.".into())
                                    .target("Hasta mañana.".into()),
                            ])
                            .loading(true),
                    ),
                ),
                example(
                    "An alternative phrasing",
                    translation_card(
                        TranslationCardProps::default()
                            .from(TranslationCardSide::default().lang("en".into()))
                            .to(TranslationCardSide::default().lang("es".into()))
                            .pairs(vec![
                                TranslationCardPair::default()
                                    .source("See you tomorrow.".into())
                                    .target("Hasta mañana.".into()),
                            ])
                            .variants(
                                [
                                    (
                                        "Formal".into(),
                                        vec![
                                            TranslationCardPair::default()
                                                .source("See you tomorrow.".into())
                                                .target("Hasta mañana.".into()),
                                        ],
                                    ),
                                    (
                                        "Casual".into(),
                                        vec![
                                            TranslationCardPair::default()
                                                .source("See you tomorrow.".into())
                                                .target("Nos vemos mañana.".into()),
                                        ],
                                    ),
                                ]
                                .into_iter()
                                .collect(),
                            )
                            .default_tone("Formal".into()),
                    ),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Capture the first response and its handoff.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("waiting")?;
    s.wait(Duration::from_millis(720));
    s.frame("ready")?;
    Ok(())
}
