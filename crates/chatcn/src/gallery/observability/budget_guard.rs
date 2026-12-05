//! Budget guard: a budget running hot, then on pace, paused at the cap, and over while still running.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::gallery::observability::labelled;
use crate::gallery::{click_named, example, page_frame};
use crate::observability::{BudgetGuardProps, budget_guard};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let pause = Signal::new(true);
        let hot = budget_guard(
            BudgetGuardProps::new(1_940.0, 2_800.0, 19, 31)
                .period_start(Some("2026-10-01".to_owned()))
                .on_edit_cap(|| {}),
        )
        .pause_at_cap_model(pause);
        let states = div()
            .display(Display::Flex)
            .gap(24.0)
            .child(labelled(
                "On pace",
                div().width(300.0).child(budget_guard(BudgetGuardProps::new(820.0, 2_800.0, 12, 31))),
            ))
            .child(labelled(
                "Paused at the cap",
                div().width(300.0).child(budget_guard(BudgetGuardProps::new(2_800.0, 2_800.0, 26, 31))),
            ))
            .child(labelled(
                "Over, still running",
                div().width(300.0).child(
                    budget_guard(BudgetGuardProps::new(3_060.0, 2_800.0, 27, 31)).default_pause_at_cap(false),
                ),
            ));
        page_frame(
            "Budget guard",
            "A spend cap with its pace: past the even-pace marker the bar turns amber and the run out date is spelled out.",
            [
                example("Running hot", div().width(360.0).child(hot)),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Turn the pause off and on.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "budget-guard-pause")?;
    s.frame("keeps running")?;
    Ok(())
}
