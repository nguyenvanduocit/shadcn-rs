//! Conversation divider: day boundaries, unread, events and where the reader left off.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Icon, Scenario, ScenarioError, Signal};

use super::stack;
use crate::conversation::{ConversationDividerProps, DividerAlign, DividerDate, DividerVariant, conversation_divider};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let now = Some(DividerDate::new(2026, 10, 14));
        let pinned = Signal::new(false);
        let kinds = |align: DividerAlign| {
            stack(0.0)
                .width(560.0)
                .child(conversation_divider(
                    ConversationDividerProps::date_of(DividerDate::new(2026, 10, 14), now).align(align),
                ))
                .child(conversation_divider(
                    ConversationDividerProps::date_of(DividerDate::new(2026, 10, 13), now).align(align),
                ))
                .child(conversation_divider(
                    ConversationDividerProps::date_of(DividerDate::new(2026, 10, 12), now).align(align),
                ))
                .child(conversation_divider(
                    ConversationDividerProps::unread(3_u64).align(align),
                ))
                .child(conversation_divider(
                    ConversationDividerProps::event("Model changed to a reasoning model".to_owned())
                        .icon(Some(Icon::Sparkles))
                        .meta("14:02".to_owned())
                        .align(align),
                ))
                .child(conversation_divider(
                    ConversationDividerProps::event("Branched from message 14".to_owned())
                        .icon(Some(Icon::GitBranch))
                        .action("Open original".to_owned(), || {})
                        .align(align),
                ))
                .child(conversation_divider(
                    ConversationDividerProps::resume()
                        .action("Jump to latest".to_owned(), || {})
                        .align(align),
                ))
        };
        let sticky = stack(0.0)
            .width(560.0)
            .child(conversation_divider(
                ConversationDividerProps::date_of(DividerDate::new(2025, 12, 31), now)
                    .sticky(true)
                    .pinned(move || pinned.get()),
            ))
            .child(
                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                    .named("conversation-divider-pin")
                    .child("Pin or unpin")
                    .on_click(move |_| pinned.update(|p| *p = !*p)),
            );
        let long = stack(0.0)
            .width(360.0)
            .child(conversation_divider(ConversationDividerProps::unread(12_480_u64)))
            .child(conversation_divider(ConversationDividerProps::event(
                "Context compacted after a very long session, 48k tokens saved".to_owned(),
            )))
            .child(conversation_divider(
                ConversationDividerProps::default()
                    .variant(DividerVariant::Event)
                    .label("Summary updated".to_owned()),
            ));
        page_frame(
            "Conversation divider",
            "Day boundaries, unread replies, events and where you left off: a hairline with a short label.",
            [
                example("Divider kinds", kinds(DividerAlign::Center)),
                example("Start aligned", kinds(DividerAlign::Start)),
                example("Sticky date, pinned look", sticky),
                example("Long labels", long),
            ],
        )
    })
    .into_element()
}

/// The kinds, then a sticky date pinned.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("kinds")?;
    crate::gallery::click_named(s, "conversation-divider-pin")?;
    s.wait(std::time::Duration::from_millis(200));
    s.frame("pinned")?;
    Ok(())
}
