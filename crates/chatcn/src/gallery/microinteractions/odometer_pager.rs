//! Gallery for odometer pager.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{OdometerPagerProps, odometer_pager};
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
                .tool_call("odometer-pager")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Odometer pager",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Start)
                                .gap(12.0)
                                .child(odometer_pager(
                                    OdometerPagerProps::default().default_page(5).page_count(24),
                                ))
                        },
                    ),
                ),
                example(
                    "Few pages",
                    odometer_pager(OdometerPagerProps::default().page_count(4).default_page(2).go_to(false)),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Record the start and final state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "odometer-pager-next")?;
    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
