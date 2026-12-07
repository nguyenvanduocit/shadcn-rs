//! Transcript preview.
use crate::gallery::{example, page_frame};
use crate::voice::{TranscriptProps, TranscriptRole, TranscriptSegment, transcript};
use crate::{ChatcnStream, script as chat_script};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        let stream = ChatcnStream::play(chat_script().assistant().text("I can help with that booking.").build());
        page_frame(
            "Transcript",
            "",
            [example(
                "Preview",
                transcript(
                    TranscriptProps::default()
                        .segments(move || {
                            stream
                                .messages()
                                .into_iter()
                                .map(|m| TranscriptSegment {
                                    id: m.id.clone(),
                                    role: TranscriptRole::Assistant,
                                    text: m.text(),
                                    at: 2300,
                                    ..Default::default()
                                })
                                .collect::<Vec<_>>()
                        })
                        .on_seek(|_| {}),
                ),
            )],
        )
    })
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    Ok(())
}
