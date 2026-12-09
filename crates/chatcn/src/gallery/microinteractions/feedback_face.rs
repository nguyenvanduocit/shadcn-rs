//! Gallery for feedback face.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{FeedbackFaceProps, feedback_face};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("feedback-face")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Feedback face",
            "",
            [example(
                "Feedback face",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        feedback_face(
                            FeedbackFaceProps::default()
                                .context("Run #4821 · Support agent".into())
                                .on_submit(|_| {}),
                        )
                    },
                ),
            )],
        )
    })
    .into_element()
}
/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default());
    crate::gallery::click_named(s, "feedback-face-send")?;
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
