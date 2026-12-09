//! Gallery for define unfold.
use crate::gallery::{example, page_frame};
use crate::microinteractions::MicrointeractionContent;
use crate::microinteractions::{DefineUnfoldProps, define_unfold};
use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("define-unfold")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Define unfold",
            "",
            [example(
                "Define unfold",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        define_unfold(
                            DefineUnfoldProps::default()
                                .term("KV cache".into())
                                .source_label("Glossary".into())
                                .children(Some(MicrointeractionContent::new(gui::text(
                                    "Keys and values retained from earlier tokens.",
                                )))),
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
    s.frame("definition")?;
    s.press(gui::NamedKey::Escape, gui::Modifiers::default());
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
