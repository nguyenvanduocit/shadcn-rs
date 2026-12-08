//! Demonstration and state examples for media widget.

use crate::apps_sdk::{
    MediaWidgetChapter, MediaWidgetKind, MediaWidgetProps, WidgetLoadingProps,
    WidgetSkeletonsProps as PlaceholderProps, media_widget, widget_loading, widget_skeletons as placeholder,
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
            "Media widget",
            "",
            [
                example(
                    "Play, seek and choose a chapter",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            media_widget(
                                MediaWidgetProps::default()
                                    .title("Maintainer interview".into())
                                    .duration(90.0)
                                    .kind(MediaWidgetKind::Audio)
                                    .chapters(vec![MediaWidgetChapter::default().title("Introduction".into())]),
                            )
                        },
                    ),
                ),
                example(
                    "Short video",
                    media_widget(
                        MediaWidgetProps::default()
                            .title("Maintainer interview".into())
                            .duration(90.0)
                            .kind(MediaWidgetKind::Audio)
                            .chapters(vec![MediaWidgetChapter::default().title("Introduction".into())])
                            .kind(MediaWidgetKind::Video)
                            .duration(14.0)
                            .chapters(vec![]),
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
    crate::gallery::click_named(s, "media-widget-play")?;
    s.frame("interacted")?;
    Ok(())
}
