//! Gallery for tick countdown.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{TickCountdownProps, tick_countdown};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("tick-countdown")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Tick countdown",
            "",
            [example(
                "Tick countdown",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let deadline = gui::clock::wall_time()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_millis()
                            .saturating_add(61_500);
                        tick_countdown(TickCountdownProps::default().ends_at(u64::try_from(deadline).ok()))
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
    s.wait(Duration::from_millis(1600));
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
