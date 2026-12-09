//! Gallery for ink checklist.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{InkChecklistItem, InkChecklistProps, ink_checklist};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("ink-checklist")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Ink checklist",
            "",
            [example(
                "Ink checklist",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        ink_checklist(
                            InkChecklistProps::default()
                                .description("Fix the refresh race".into())
                                .items(vec![
                                    InkChecklistItem::new("a", "Read the logs"),
                                    InkChecklistItem::new("b", "Move the cookie read"),
                                    InkChecklistItem::new("c", "Run the cold-start test"),
                                ]),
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
    crate::gallery::click_named(s, "ink-checklist-step")?;
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
