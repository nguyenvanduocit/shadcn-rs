//! Run status: every state as a badge and plain, and a live run that waits for input, then finishes.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::agents::{RunState, RunStatusProps, RunStatusVariant, run_status};
use crate::gallery::agents::samples::stack;
use crate::gallery::{example, page_frame};

fn column(variant: RunStatusVariant) -> gui::Div {
    let times = [None, Some(78), Some(78), Some(192), Some(48), Some(21)];
    stack(240.0, 10.0)
        .align_items(Align::Start)
        .children(RunState::ALL.iter().zip(times).map(|(s, secs)| {
            run_status(
                RunStatusProps::new(*s)
                    .variant(variant)
                    .duration(secs.map(Duration::from_secs))
                    .started_at(None),
            )
        }))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let status = Signal::new(RunState::Running);
        let _wait = gui::clock::after(Duration::from_secs(2), move || status.set(RunState::Waiting));
        let _done = gui::clock::after(Duration::from_secs(4), move || status.set(RunState::Done));
        let live = div().child(run_status(move || RunStatusProps::new(status.get())));
        let all = div()
            .display(Display::Flex)
            .gap(48.0)
            .child(column(RunStatusVariant::Badge))
            .child(column(RunStatusVariant::Plain));
        page_frame(
            "Run status",
            "Where a whole agent run is: idle, running, waiting for input, done, failed or stopped.",
            [example("Live run", live), example("Badge and plain", all)],
        )
    })
    .into_element()
}

/// The live run runs, waits for input, and finishes.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("running")?;
    s.wait(Duration::from_millis(2_100));
    s.frame("waiting for input")?;
    s.wait(Duration::from_secs(2));
    s.frame("done")?;
    Ok(())
}
