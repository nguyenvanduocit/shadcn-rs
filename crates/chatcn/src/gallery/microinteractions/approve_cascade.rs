//! Gallery for approve cascade.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{ApproveCascadeItem, ApproveCascadeProps, approve_cascade};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("approve-cascade")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Approve cascade",
            "",
            [example(
                "Approve cascade",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        approve_cascade(
                            ApproveCascadeProps::default()
                                .items(vec![
                                    ApproveCascadeItem::new("rename", "Rename helper"),
                                    ApproveCascadeItem::new("imports", "Update imports"),
                                    ApproveCascadeItem::new("delete", "Delete deprecated helper"),
                                    ApproveCascadeItem::new("test", "Run the tests"),
                                ])
                                .default_selected(Some(vec!["rename".into(), "imports".into(), "test".into()])),
                        )
                    },
                ),
            )],
        )
    })
    .into_element()
}
/// Capture the interaction at rest and after it has settled.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "approve-cascade-approve")?;
    s.wait(Duration::from_millis(190));
    s.frame("active")?;
    s.wait(Duration::from_millis(1370));
    s.frame("settled")?;

    Ok(())
}
