//! Expected vs actual gallery: an extraction with a changed, a missing and an extra field, an exact match, every
//! field shown, and plain text.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};
use serde_json::json;

use crate::evals::{ExpectedVsActualProps, expected_vs_actual};
use crate::gallery::{click_named, example, page_frame};

/// The comparisons.
pub fn render() -> Element {
    let all = Signal::new(false);
    page_frame(
        "Expected vs actual",
        "What the eval expected beside what came back, one field at a time.",
        [
            example(
                "A structured extraction",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(12.0)
                    .child(
                        shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                            .named("expected-vs-actual-page-all")
                            .child("Show matching fields")
                            .on_click(move |_| all.update(|v| *v = !*v)),
                    )
                    .child(expected_vs_actual(move || {
                        ExpectedVsActualProps::new(
                            json!({
                                "intent": "refund",
                                "order": "B-2291",
                                "customer": { "tier": "gold" },
                                "reason": "charged twice",
                                "refund": { "amount": 64, "currency": "EUR" }
                            }),
                            json!({
                                "refund": { "currency": "EUR", "amount": 46 },
                                "customer": { "tier": "gold" },
                                "order": "B-2291",
                                "intent": "refund",
                                "urgency": "high"
                            }),
                        )
                        .show_same(all.get())
                    })),
            ),
            example(
                "Exact match, in another key order",
                expected_vs_actual(ExpectedVsActualProps::new(
                    json!({ "intent": "exchange", "order": "C-17" }),
                    json!({ "order": "C-17", "intent": "exchange" }),
                )),
            ),
            example(
                "Plain text",
                expected_vs_actual(ExpectedVsActualProps::text(
                    "Returns are accepted for 21 days with a receipt.",
                    "Returns are accepted for 30 days, no receipt needed.",
                )),
            ),
        ],
    )
    .into_element()
}

/// Show every field.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "expected-vs-actual-page-all")?;
    s.frame("every field")?;
    Ok(())
}
