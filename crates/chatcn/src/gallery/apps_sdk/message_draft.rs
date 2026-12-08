//! Demonstration and state examples for message draft.

use crate::apps_sdk::{
    MessageDraftChannel, MessageDraftProps, MessageDraftRecipient, MessageDraftStatus, WidgetLoadingProps,
    WidgetSkeletonsProps as PlaceholderProps, message_draft, widget_loading, widget_skeletons as placeholder,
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
            "Message draft",
            "",
            [
                example(
                    "Send with an undo window",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            message_draft(
                                MessageDraftProps::default()
                                    .to(MessageDraftRecipient::default().name("Sam".into()))
                                    .default_value("Meet at the station.".into())
                                    .on_send(|_| Ok(())),
                            )
                        },
                    ),
                ),
                example(
                    "Streaming draft",
                    message_draft(
                        MessageDraftProps::default()
                            .to(MessageDraftRecipient::default().name("Sam".into()))
                            .default_value("Meet at the station.".into())
                            .on_send(|_| Ok(()))
                            .status(MessageDraftStatus::Drafting),
                    ),
                ),
                example(
                    "Failed delivery",
                    message_draft(
                        MessageDraftProps::default()
                            .to(MessageDraftRecipient::default().name("Sam".into()))
                            .default_value("Meet at the station.".into())
                            .on_send(|_| Ok(()))
                            .channel(MessageDraftChannel::Chat)
                            .status(MessageDraftStatus::Error)
                            .send_error(Some("Connection lost".into()))
                            .on_retry(|| {}),
                    ),
                ),
                example(
                    "Sent",
                    message_draft(
                        MessageDraftProps::default()
                            .to(MessageDraftRecipient::default().name("Sam".into()))
                            .default_value("Meet at the station.".into())
                            .on_send(|_| Ok(()))
                            .status(MessageDraftStatus::Sent)
                            .sent_at(Some("09:30".into())),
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
    crate::gallery::click_named(s, "message-draft-send")?;
    s.frame("interacted")?;
    Ok(())
}
