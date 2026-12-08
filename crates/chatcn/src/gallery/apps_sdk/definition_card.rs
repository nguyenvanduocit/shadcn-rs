//! Demonstration and state examples for definition card.

use crate::apps_sdk::{
    DefinitionCardEntry, DefinitionCardProps, DefinitionCardSense, WidgetLoadingProps,
    WidgetSkeletonsProps as PlaceholderProps, definition_card, widget_loading, widget_skeletons as placeholder,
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
            "Definition card",
            "",
            [
                example(
                    "Read the entry",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            definition_card(DefinitionCardProps::default().word("Estuary".into()).entries(vec![
                                DefinitionCardEntry::default().pos("noun".into()).senses(vec![
                                    DefinitionCardSense::default().meaning("Where a river meets the sea.".into()),
                                ]),
                            ]))
                        },
                    ),
                ),
                example(
                    "No entry found",
                    definition_card(
                        DefinitionCardProps::default()
                            .word("Estuary".into())
                            .entries(vec![DefinitionCardEntry::default().pos("noun".into()).senses(vec![
                                DefinitionCardSense::default().meaning("Where a river meets the sea.".into()),
                            ])])
                            .word("Esturay".into())
                            .entries(vec![])
                            .suggestions(vec!["estuary".into()])
                            .on_lookup(|_| {}),
                    ),
                ),
                example(
                    "Pending lookup",
                    definition_card(
                        DefinitionCardProps::default()
                            .word("Estuary".into())
                            .entries(vec![DefinitionCardEntry::default().pos("noun".into()).senses(vec![
                                DefinitionCardSense::default().meaning("Where a river meets the sea.".into()),
                            ])])
                            .loading(true),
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
