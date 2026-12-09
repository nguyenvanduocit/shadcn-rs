//! Inbox frame gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            let narrow = FrameOptions::desktop(390.0, 680.0);
            [example(
                "Reading a thread",
                inbox_frame(
                    InboxFrameProps::default()
                        .frame(narrow)
                        .selected_id(gui::Bind::default_value(Some("quote".into())))
                        .threads(vec![InboxThread {
                            id: "quote".into(),
                            from: "Ilse".into(),
                            subject: "Revised quote".into(),
                            snippet: "The updated cost is ready".into(),
                            unread: true,
                            ..InboxThread::default()
                        }])
                        .summary(vec!["The quote changed.".into(), "Reply by Thursday.".into()])
                        .draft(Some(InboxDraft {
                            text: "Thanks, we can proceed.".into(),
                            state: InboxDraftState::Ready,
                        })),
                ),
            )]
        };
        crate::gallery::page_frame("Inbox frame", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "inbox-frame-back")?;
    s.frame("list")?;
    Ok(())
}
