//! Thread comments gallery.

use super::{agent, conversation, person};
use crate::collaboration::{ThreadComment, ThreadCommentsProps, ThreadReply, thread_comments};
use crate::gallery::{example, page_frame};
use gui::{Element, Scenario, ScenarioError};

/// Render the examples.
pub fn render() -> Element {
    gui::prelude::IntoElement::into_element(gui::component::once::component(|| {
        let examples = {
            let stream = conversation();
            let thread = thread_comments(
                ThreadCommentsProps::default()
                    .quote("I will refund the second charge".to_owned())
                    .current_user(Some(person()))
                    .comments(gui::Bind::value(move || {
                        stream
                            .messages()
                            .into_iter()
                            .filter(|m| m.role == crate::Role::Assistant)
                            .map(|m| ThreadComment {
                                body: m.text(),
                                id: m.id,
                                author: agent(),
                                ..ThreadComment::default()
                            })
                            .collect::<Vec<_>>()
                    }))
                    .on_reply(Some(gui::Callback::new(|(_, done): ThreadReply| {
                        done.call(Err("Connection interrupted".into()));
                    }))),
            );
            [
                example("Conversation", thread),
                example(
                    "Folded",
                    thread_comments(
                        ThreadCommentsProps::default()
                            .default_resolved(true)
                            .resolved_by(Some(person())),
                    ),
                ),
                example(
                    "Loading comments",
                    thread_comments(ThreadCommentsProps::default().loading(true)),
                ),
                example(
                    "Read-only channel",
                    thread_comments(
                        ThreadCommentsProps::default()
                            .current_user(Some(person()))
                            .disabled(true)
                            .default_comments(vec![ThreadComment {
                                id: "note".into(),
                                author: agent(),
                                body: "Refund approved by billing.".into(),
                                edited: true,
                                ..ThreadComment::default()
                            }]),
                    ),
                ),
            ]
        };
        page_frame("Thread comments", "", examples)
    }))
}

/// Drive the gallery preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(std::time::Duration::from_secs(2));
    crate::gallery::click_named(s, "thread-comments-input")?;
    s.type_text("Please confirm the reference.");
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.frame("reply-failed")?;
    crate::gallery::click_named(s, "thread-comments-resolve")?;
    s.frame("folded")?;
    Ok(())
}
