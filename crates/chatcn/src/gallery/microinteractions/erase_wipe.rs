//! Gallery for erase wipe.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{EraseWipeProps, erase_wipe};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Samples from a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("erase-wipe")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Erase wipe",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let field = gui::TextField::new("The draft can be replaced after it is cleared.");
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(12.0)
                            .child(shadcn::input().field(field).named("erase-wipe-demo-field"))
                            .child(erase_wipe(EraseWipeProps::default().field(Some(field))))
                    },
                ),
            )],
        )
        .into_element()
    })
    .into_element()
}

/// Record the start and final state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "erase-wipe-clear")?;
    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
