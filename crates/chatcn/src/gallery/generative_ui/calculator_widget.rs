//! Calculator widget: savings over ten years, sliders and exact fields driving a balance and its breakdown.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::generative_ui::{CalculatorInput, CalculatorOutput, CalculatorWidgetProps, NumberFormat, calculator_widget};

/// The savings calculator.
#[must_use]
pub fn savings() -> CalculatorWidgetProps {
    CalculatorWidgetProps::new(
        vec![
            CalculatorInput::new("monthly", "Monthly deposit", 50.0, 2000.0)
                .step(Some(50.0))
                .default_value(Some(400.0))
                .format(NumberFormat::Currency),
            CalculatorInput::new("rate", "Yearly return", 0.0, 10.0)
                .step(Some(0.5))
                .default_value(Some(5.0))
                .format(NumberFormat::Percent),
            CalculatorInput::new("years", "Years", 1.0, 40.0)
                .default_value(Some(10.0))
                .unit(Some("years".to_owned())),
        ],
        vec![
            CalculatorOutput::new(
                "total",
                "Balance",
                "monthly * ((1 + rate / 1200) ^ (years * 12) - 1) / max(rate / 1200, 0.000001)",
            )
            .format(NumberFormat::Currency)
            .primary(true)
            .hint(Some("Interest compounds monthly".to_owned())),
            CalculatorOutput::new("paid", "You put in", "monthly * years * 12").format(NumberFormat::Currency),
            CalculatorOutput::new("growth", "Growth", "total - paid").format(NumberFormat::Currency),
        ],
    )
    .title(Some("Savings in 10 years".to_owned()))
    .breakdown(vec![
        ("Deposits".to_owned(), "paid".to_owned()),
        ("Growth".to_owned(), "growth".to_owned()),
    ])
    .on_submit(|_, _| {})
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Calculator widget",
        "Sliders and exact fields drive live results, from formulas the model writes or code.",
        [example("Cost calculator", calculator_widget(savings()))],
    )
    .into_element()
}

/// Steps the first slider.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "calculator-widget-field")?;
    s.frame("field")?;
    Ok(())
}
