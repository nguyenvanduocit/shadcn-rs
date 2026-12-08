//! Demonstration and state examples for rsvp card.

use crate::apps_sdk::{
    RsvpCardEvent, RsvpCardProps, RsvpCardReply, RsvpCardSlot, RsvpCardStatus, WidgetLoadingProps,
    WidgetSkeletonsProps as PlaceholderProps, rsvp_card, widget_loading, widget_skeletons as placeholder,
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
            "Rsvp card",
            "",
            [
                example(
                    "Check for conflicts",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            rsvp_card(
                                RsvpCardProps::default()
                                    .title("Design review".into())
                                    .start(36_000)
                                    .end(39_600)
                                    .calendar(vec![
                                        RsvpCardEvent::default()
                                            .id("call".into())
                                            .title("Team call".into())
                                            .start(35_000)
                                            .end(38_000),
                                    ]),
                            )
                        },
                    ),
                ),
                example(
                    "Reply recorded",
                    rsvp_card(
                        RsvpCardProps::default()
                            .title("Design review".into())
                            .start(36_000)
                            .end(39_600)
                            .calendar(vec![
                                RsvpCardEvent::default()
                                    .id("call".into())
                                    .title("Team call".into())
                                    .start(35_000)
                                    .end(38_000),
                            ])
                            .default_reply(Some(RsvpCardReply::Going)),
                    ),
                ),
                example(
                    "Alternative proposed",
                    rsvp_card(
                        RsvpCardProps::default()
                            .title("Design review".into())
                            .start(36_000)
                            .end(39_600)
                            .calendar(vec![
                                RsvpCardEvent::default()
                                    .id("call".into())
                                    .title("Team call".into())
                                    .start(35_000)
                                    .end(38_000),
                            ])
                            .proposal(Some(RsvpCardSlot::default().start(40_000).end(43_600)))
                            .on_withdraw(|| {}),
                    ),
                ),
                example(
                    "Cancelled",
                    rsvp_card(
                        RsvpCardProps::default()
                            .title("Design review".into())
                            .start(36_000)
                            .end(39_600)
                            .calendar(vec![
                                RsvpCardEvent::default()
                                    .id("call".into())
                                    .title("Team call".into())
                                    .start(35_000)
                                    .end(38_000),
                            ])
                            .status(RsvpCardStatus::Cancelled),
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
