//! Number flow examples.

use crate::effects::*;
use gui::component::once;
use gui::{Signal, div};
use shadcn::{ButtonSize, ButtonVariant, button};

fn rolling_total() -> Element {
    once::component(|| {
        let cents = Signal::new(124_950_u32);
        div()
            .child(number_flow(move || {
                NumberFlowProps::default()
                    .value(f64::from(cents.get()) / 100.0)
                    .format(NumberFlowFormat {
                        decimals: 2,
                        grouping: true,
                        notation: NumberFlowNotation::Currency("$".into()),
                    })
            }))
            .child(
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("number-flow-advance")
                    .child("Add sale")
                    .on_click(move |_| cents.update(|value| *value = value.saturating_add(2_595))),
            )
    })
    .into_element()
}
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Number flow",
        "Roll changed digits while retaining the formatted value for reading.",
        [
            example("Rolling order total", rolling_total()),
            example(
                "Alternate state",
                number_flow(
                    NumberFlowProps::default()
                        .value(0.428)
                        .format(NumberFlowFormat {
                            decimals: 1,
                            grouping: false,
                            notation: NumberFlowNotation::Percent,
                        })
                        .animated(false),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "number-flow-advance")?;
    s.frame("rolling")?;

    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
