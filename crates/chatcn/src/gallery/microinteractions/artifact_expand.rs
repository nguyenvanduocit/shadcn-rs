//! Gallery for artifact expand.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{ArtifactExpandProps, artifact_expand};

use crate::microinteractions::MicrointeractionContent;
use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("artifact-expand")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Artifact expand",
            "",
            [example(
                "Artifact expand",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        artifact_expand(
                            ArtifactExpandProps::default()
                                .title("Pricing section".into())
                                .kind("Component · 3 plans".into())
                                .preview(Some(MicrointeractionContent::new(gui::text("$0  /  $20  /  $60"))))
                                .children(Some(MicrointeractionContent::new(
                                    column()
                                        .child(gui::text("Free · $0"))
                                        .child(gui::text("Pro · $20"))
                                        .child(gui::text("Team · $60")),
                                ))),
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
    crate::gallery::click_named(s, "artifact-expand-card")?;
    s.wait(Duration::from_millis(190));
    s.frame("active")?;
    s.wait(Duration::from_millis(1370));
    s.frame("settled")?;
    s.press(gui::NamedKey::Escape, gui::Modifiers::default());
    s.frame("closed")?;
    Ok(())
}
fn column() -> gui::Div {
    use gui::prelude::*;
    gui::div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
}
