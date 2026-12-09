//! Split flap examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use gui::{Signal, div};
use shadcn::{ButtonSize, ButtonVariant, button};

fn departures() -> Element {
    once::component(|| {
        let open = Signal::new(false);
        div()
            .child(split_flap(move || {
                SplitFlapProps::default()
                    .value(MatrixValue::Text(
                        if open.get() { "BOARDING" } else { "WAITING" }.into(),
                    ))
                    .length(Some(10))
                    .live(true)
            }))
            .child(
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("split-flap-change")
                    .child("Advance board")
                    .on_click(move |_| open.set(!open.get_untracked())),
            )
    })
    .into_element()
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Split flap",
        "Flip only changed cards on a fixed-width departure board.",
        [
            example("Departure board", departures()),
            example(
                "Alternate state",
                split_flap(
                    SplitFlapProps::default()
                        .value(MatrixValue::Number(108.0))
                        .length(Some(6))
                        .size(LoaderSize::Lg)
                        .animate(false),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "split-flap-change")?;
    s.frame("flipping")?;

    s.wait(std::time::Duration::from_millis(420));
    s.frame("settled").map(|_| ())
}
