//! Step timer: a live step ticking on whole seconds, and finished durations in every format.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, Signal, div, text};

use crate::agents::{StepTimerProps, step_timer};
use crate::gallery::agents::samples::stack;
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

fn row(label: &'static str, timer: impl IntoElement) -> Div {
    let c = use_chatcn();
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .height(30.0)
        .text_size(13.0)
        .child(text(label).text_color(move || c.get().fg_muted))
        .child(div().flex_grow(1.0))
        .child(timer)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let running = Signal::new(true);
        // The live step finishes after seven seconds.
        let _done = gui::clock::after(Duration::from_secs(7), move || running.set(false));
        let finished = [
            ("Read src/app/page.tsx", 84_u64, None),
            ("Searched the web", 1_320, None),
            ("Ran pnpm test --filter web", 12_400, None),
            ("Built the preview deployment", 124_000, None),
            ("Thinking, whole seconds", 12_400, Some("Thought for")),
        ];
        let list = stack(448.0, 0.0)
            .child(row(
                "Installing dependencies",
                step_timer(move || {
                    StepTimerProps::default()
                        .running(running.get())
                        .placeholder(Some("Running".to_owned()))
                }),
            ))
            .children(finished.map(|(label, ms, prefix)| {
                row(
                    label,
                    step_timer(
                        StepTimerProps::default()
                            .duration(Some(Duration::from_millis(ms)))
                            .precise(prefix.is_none())
                            .prefix(prefix.map(str::to_owned)),
                    ),
                )
            }));
        page_frame(
            "Step timer",
            "Elapsed time for a running step and the duration once it is done, in tabular figures.",
            [example("Step timer", list)],
        )
    })
    .into_element()
}

/// The live step ticks, then finishes.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("running")?;
    s.wait(Duration::from_millis(2_100));
    s.frame("two seconds")?;
    s.wait(Duration::from_secs(6));
    s.frame("done")?;
    Ok(())
}
