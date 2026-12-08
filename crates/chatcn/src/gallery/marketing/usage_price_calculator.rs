//! Usage price calculator gallery page.
use crate::gallery::{example, page_frame};
use crate::marketing::{PricePlan, Usage, UsageMeter, UsagePriceCalculatorProps, UsageRate, usage_price_calculator};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Usage price calculator",
        "Compare plans as usage changes.",
        [
            example(
                "Demo",
                usage_price_calculator(
                    UsagePriceCalculatorProps::default()
                        .title("Estimate your costs.".to_owned())
                        .yearly_discount(0.2)
                        .meters(vec![UsageMeter {
                            id: "images".to_owned(),
                            label: "Images".to_owned(),
                            unit: "images".to_owned(),
                            min: 0.0,
                            max: 1000.0,
                            step: 20.0,
                            default_value: 100.0,
                            log: false,
                            hint: "Images each month".to_owned(),
                        }])
                        .plans(vec![PricePlan {
                            id: "starter".to_owned(),
                            label: "Starter".to_owned(),
                            base: 10.0,
                            included: Usage::new(),
                            rates: [(
                                "images".to_owned(),
                                UsageRate {
                                    amount: 1.0,
                                    per: 100.0,
                                },
                            )]
                            .into(),
                            limits: Usage::new(),
                        }]),
                ),
            ),
            example(
                "Disabled EUR estimate",
                usage_price_calculator(
                    UsagePriceCalculatorProps::default()
                        .title("Pricing is updating.".to_owned())
                        .disabled(true)
                        .currency("EUR".to_owned())
                        .locale("de-DE".to_owned())
                        .meters(vec![UsageMeter {
                            id: "minutes".to_owned(),
                            label: "Voice minutes".to_owned(),
                            unit: "minutes".to_owned(),
                            min: 0.0,
                            max: 500.0,
                            step: 10.0,
                            default_value: 70.0,
                            log: false,
                            hint: String::new(),
                        }])
                        .plans(vec![PricePlan {
                            id: "solo".to_owned(),
                            label: "Solo".to_owned(),
                            base: 12.0,
                            limits: [("minutes".to_owned(), 60.0)].into(),
                            included: Usage::new(),
                            rates: Default::default(),
                        }]),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the demonstration.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "usage-price-period")?;

    s.frame("period")?;
    Ok(())
}
