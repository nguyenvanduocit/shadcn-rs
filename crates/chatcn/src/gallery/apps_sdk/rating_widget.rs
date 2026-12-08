//! Demonstration and state examples for rating widget.

use crate::apps_sdk::{
    RatingWidgetKind, RatingWidgetProps, WidgetLoadingProps, WidgetSkeletonsProps as PlaceholderProps, rating_widget,
    widget_loading, widget_skeletons as placeholder,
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
            "Rating widget",
            "",
            [
                example(
                    "Choose and send feedback",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            rating_widget(
                                RatingWidgetProps::default()
                                    .title("Workshop".into())
                                    .default_value(Some(4))
                                    .tags(vec!["Clear examples".into()]),
                            )
                        },
                    ),
                ),
                example(
                    "Recommendation scale",
                    rating_widget(
                        RatingWidgetProps::default()
                            .title("Workshop".into())
                            .default_value(Some(4))
                            .tags(vec!["Clear examples".into()])
                            .kind(RatingWidgetKind::Scale)
                            .default_value(None),
                    ),
                ),
                example(
                    "Already submitted",
                    rating_widget(
                        RatingWidgetProps::default()
                            .title("Workshop".into())
                            .default_value(Some(4))
                            .tags(vec!["Clear examples".into()])
                            .default_submitted(true),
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
    crate::gallery::click_named(s, "rating-widget-submit")?;
    s.frame("interacted")?;
    Ok(())
}
