//! Demonstration and state examples for slides widget.

use crate::apps_sdk::{
    SlidesWidgetProps, SlidesWidgetSlide, SlidesWidgetTheme, WidgetLoadingProps,
    WidgetSkeletonsProps as PlaceholderProps, slides_widget, widget_loading, widget_skeletons as placeholder,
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
            "Slides widget",
            "",
            [
                example(
                    "Review the generated deck",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            slides_widget(
                                SlidesWidgetProps::default()
                                    .title("Quarterly update".into())
                                    .slides(vec![SlidesWidgetSlide::Title {
                                        title: "Roadmap".into(),
                                        subtitle: "Next quarter".into(),
                                    }]),
                            )
                        },
                    ),
                ),
                example(
                    "Writing the next slide",
                    slides_widget(
                        SlidesWidgetProps::default()
                            .title("Quarterly update".into())
                            .slides(vec![SlidesWidgetSlide::Title {
                                title: "Roadmap".into(),
                                subtitle: "Next quarter".into(),
                            }])
                            .generating(true)
                            .total(4),
                    ),
                ),
                example(
                    "Dark canvas and export failure",
                    slides_widget(
                        SlidesWidgetProps::default()
                            .title("Quarterly update".into())
                            .slides(vec![SlidesWidgetSlide::Title {
                                title: "Roadmap".into(),
                                subtitle: "Next quarter".into(),
                            }])
                            .deck_theme(SlidesWidgetTheme::Dark)
                            .on_export(|_| Err("Export provider is offline".into())),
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
