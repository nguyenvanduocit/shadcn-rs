//! Demonstration and state examples for widget skeletons.

use crate::apps_sdk::{
    WidgetLoadingProps, WidgetSkeletonKind, WidgetSkeletonsProps, WidgetSkeletonsProps as PlaceholderProps,
    widget_loading, widget_skeletons, widget_skeletons as placeholder,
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
            "Widget skeletons",
            "",
            [
                example(
                    "Document placeholder",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            widget_skeletons(
                                WidgetSkeletonsProps::default()
                                    .kind(WidgetSkeletonKind::Document)
                                    .quote(2)
                                    .footer(true)
                                    .pulse(false),
                            )
                        },
                    ),
                ),
                example(
                    "Headline stack",
                    widget_skeletons(
                        WidgetSkeletonsProps::default()
                            .kind(WidgetSkeletonKind::Document)
                            .quote(2)
                            .footer(true)
                            .pulse(false)
                            .kind(WidgetSkeletonKind::List)
                            .rows(vec![2, 1, 2])
                            .open(Some(1))
                            .image(true)
                            .more(true),
                    ),
                ),
                example(
                    "Draft message",
                    widget_skeletons(
                        WidgetSkeletonsProps::default()
                            .kind(WidgetSkeletonKind::Document)
                            .quote(2)
                            .footer(true)
                            .pulse(false)
                            .kind(WidgetSkeletonKind::Message),
                    ),
                ),
                example(
                    "Video player",
                    widget_skeletons(
                        WidgetSkeletonsProps::default()
                            .kind(WidgetSkeletonKind::Document)
                            .quote(2)
                            .footer(true)
                            .pulse(false)
                            .kind(WidgetSkeletonKind::Media)
                            .ratio(16.0 / 9.0),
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
