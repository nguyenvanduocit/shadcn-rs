//! Demonstration and state examples for doc card.

use crate::apps_sdk::{
    DocCardAccess, DocCardProps, DocCardQuote, DocCardStatus, WidgetLoadingProps,
    WidgetSkeletonsProps as PlaceholderProps, doc_card, widget_loading, widget_skeletons as placeholder,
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
            "Doc card",
            "",
            [
                example(
                    "Read an answering passage",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            doc_card(
                                DocCardProps::default().title("Research notes".into()).quote(Some(
                                    DocCardQuote::default()
                                        .text("Most observations clustered near the coast.".into())
                                        .page(Some(3)),
                                )),
                            )
                        },
                    ),
                ),
                example(
                    "Access required",
                    doc_card(
                        DocCardProps::default()
                            .title("Research notes".into())
                            .quote(Some(
                                DocCardQuote::default()
                                    .text("Most observations clustered near the coast.".into())
                                    .page(Some(3)),
                            ))
                            .access(DocCardAccess::None)
                            .on_request_access(|| Ok(())),
                    ),
                ),
                example(
                    "Loading",
                    doc_card(
                        DocCardProps::default()
                            .title("Research notes".into())
                            .quote(Some(
                                DocCardQuote::default()
                                    .text("Most observations clustered near the coast.".into())
                                    .page(Some(3)),
                            ))
                            .status(DocCardStatus::Loading),
                    ),
                ),
                example(
                    "Load failure",
                    doc_card(
                        DocCardProps::default()
                            .title("Research notes".into())
                            .quote(Some(
                                DocCardQuote::default()
                                    .text("Most observations clustered near the coast.".into())
                                    .page(Some(3)),
                            ))
                            .status(DocCardStatus::Error)
                            .on_retry(|| {}),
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
