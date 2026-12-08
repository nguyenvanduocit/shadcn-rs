//! Demonstration and state examples for poll widget.

use crate::apps_sdk::{
    PollWidgetOption, PollWidgetProps, PollWidgetStatus, WidgetLoadingProps, WidgetSkeletonsProps as PlaceholderProps,
    poll_widget, widget_loading, widget_skeletons as placeholder,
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
            "Poll widget",
            "",
            [
                example(
                    "Vote or see results",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            poll_widget(
                                PollWidgetProps::default()
                                    .question("Where should we meet?".into())
                                    .options(vec![
                                        PollWidgetOption::default()
                                            .id("park".into())
                                            .label("The park".into())
                                            .votes(3),
                                    ])
                                    .on_vote(|_| Ok(())),
                            )
                        },
                    ),
                ),
                example(
                    "Poll closed",
                    poll_widget(
                        PollWidgetProps::default()
                            .question("Where should we meet?".into())
                            .options(vec![
                                PollWidgetOption::default()
                                    .id("park".into())
                                    .label("The park".into())
                                    .votes(3),
                            ])
                            .on_vote(|_| Ok(()))
                            .status(PollWidgetStatus::Closed),
                    ),
                ),
                example(
                    "Multichoice",
                    poll_widget(
                        PollWidgetProps::default()
                            .question("Where should we meet?".into())
                            .options(vec![
                                PollWidgetOption::default()
                                    .id("park".into())
                                    .label("The park".into())
                                    .votes(3),
                            ])
                            .on_vote(|_| Ok(()))
                            .max_choices(2)
                            .options(vec![
                                PollWidgetOption::default().id("park".into()).label("The park".into()),
                                PollWidgetOption::default().id("hall".into()).label("The hall".into()),
                            ]),
                    ),
                ),
                example(
                    "Vote failed",
                    poll_widget(
                        PollWidgetProps::default()
                            .question("Where should we meet?".into())
                            .options(vec![
                                PollWidgetOption::default()
                                    .id("park".into())
                                    .label("The park".into())
                                    .votes(3),
                            ])
                            .on_vote(|_| Ok(()))
                            .vote_error(Some("Connection lost".into())),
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
    crate::gallery::click_named(s, "poll-widget-peek")?;
    s.frame("interacted")?;
    Ok(())
}
