//! Demonstration and state examples for news stack.

use crate::apps_sdk::{
    NewsStackItem, NewsStackProps, NewsStackStatus, WidgetLoadingProps, WidgetSkeletonsProps as PlaceholderProps,
    news_stack, widget_loading, widget_skeletons as placeholder,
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
            "News stack",
            "",
            [
                example(
                    "Open a headline",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            news_stack(NewsStackProps::default().items(vec![
                                    NewsStackItem::default()
                                        .id("river".into())
                                        .title("River trail reopens".into())
                                        .source("Local desk".into())
                                        .summary(Some("Repairs finished on Friday.".into())),
                                ]))
                        },
                    ),
                ),
                example(
                    "Already open",
                    news_stack(
                        NewsStackProps::default()
                            .items(vec![
                                NewsStackItem::default()
                                    .id("river".into())
                                    .title("River trail reopens".into())
                                    .source("Local desk".into())
                                    .summary(Some("Repairs finished on Friday.".into())),
                            ])
                            .default_open(Some("river".into())),
                    ),
                ),
                example(
                    "Feed loading",
                    news_stack(
                        NewsStackProps::default()
                            .items(vec![
                                NewsStackItem::default()
                                    .id("river".into())
                                    .title("River trail reopens".into())
                                    .source("Local desk".into())
                                    .summary(Some("Repairs finished on Friday.".into())),
                            ])
                            .status(NewsStackStatus::Loading),
                    ),
                ),
                example(
                    "Feed unavailable",
                    news_stack(
                        NewsStackProps::default()
                            .items(vec![
                                NewsStackItem::default()
                                    .id("river".into())
                                    .title("River trail reopens".into())
                                    .source("Local desk".into())
                                    .summary(Some("Repairs finished on Friday.".into())),
                            ])
                            .status(NewsStackStatus::Error)
                            .on_retry(|| {}),
                    ),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Capture the placeholder, the widget, and its primary action.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("waiting")?;
    s.wait(Duration::from_millis(720));
    s.frame("ready")?;
    crate::gallery::click_named(s, "news-stack-headline")?;
    s.frame("interacted")?;
    Ok(())
}
