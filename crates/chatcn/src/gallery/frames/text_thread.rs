//! Text thread gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            let stream = sample_stream();
            [
                example(
                    "Grouped messages",
                    plain_screen(
                        PlainScreenProps::default(),
                        text_thread(move || {
                            TextThreadProps::default()
                                .stamp("Today".into())
                                .messages(
                                    stream
                                        .messages()
                                        .into_iter()
                                        .map(|m| TextThreadMessage {
                                            outgoing: m.role == crate::Role::User,
                                            text: m.text(),
                                            id: m.id,
                                            ..TextThreadMessage::default()
                                        })
                                        .collect(),
                                )
                                .typing(stream.status() == crate::StreamStatus::Submitted)
                        }),
                    ),
                ),
                example(
                    "Ready to reply",
                    text_thread(
                        TextThreadProps::default()
                            .tint(ThreadTint::Blue)
                            .composer(FrameComposer::Live)
                            .verified(true),
                    ),
                ),
            ]
        };
        crate::gallery::page_frame("Text thread", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_secs(2));
    s.frame("replied")?;
    Ok(())
}
