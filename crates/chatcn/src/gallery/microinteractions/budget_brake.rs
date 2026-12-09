//! Gallery for budget brake.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{BudgetBrakeProps, budget_brake};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Show the response in its native states.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("budget-brake")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Budget brake",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let spent = gui::Signal::new(4.0_f64);
                            let budget = gui::Signal::new(10.0_f64);
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Start)
                                .gap(10.0)
                                .child(budget_brake(move || {
                                    BudgetBrakeProps::default()
                                        .spent(spent.get())
                                        .budget(budget.get())
                                        .on_raise(move || budget.update(|n| *n *= 2.0))
                                        .on_stop(|| {})
                                }))
                                .child(
                                    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                        .named("budget-brake-demo-0")
                                        .child("Record spend")
                                        .on_click(move |_| (move || spent.update(|n| *n += 6.0))()),
                                )
                        },
                    ),
                ),
                example(
                    "Approaching the cap",
                    budget_brake(BudgetBrakeProps::default().spent(8.5).budget(10.0)),
                ),
                example("No cap supplied", budget_brake(BudgetBrakeProps::default().spent(5.0))),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "budget-brake-demo-0")?;

    s.wait(Duration::from_millis(180));
    s.frame("active")?;

    s.wait(Duration::from_millis(1120));
    s.frame("settled")?;
    Ok(())
}
