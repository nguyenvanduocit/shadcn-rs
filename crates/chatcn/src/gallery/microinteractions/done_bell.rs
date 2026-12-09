//! Gallery for done bell.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{DoneBellProps, done_bell};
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
                .tool_call("done-bell")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Done bell",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let count = gui::Signal::new(0_u64);
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(12.0)
                            .child(done_bell(move || DoneBellProps::default().count(count.get())))
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("done-bell-demo-action")
                                    .child("Finish a run")
                                    .on_click(move |_| (move || count.update(|n| *n = n.saturating_add(1)))()),
                            )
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
    crate::gallery::click_named(s, "done-bell-demo-action")?;
    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
