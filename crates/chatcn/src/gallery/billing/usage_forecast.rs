//! Usage forecast gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{UsageForecastProps, usage_forecast};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Usage forecast",
        "",
        [
            example(
                "Usage forecast",
                usage_forecast(
                    UsageForecastProps::default()
                        .daily(vec![95.0, 160.0, 190.0, 212.0])
                        .limit(1200.0)
                        .period_end(30),
                ),
            ),
            example(
                "On track",
                usage_forecast(
                    UsageForecastProps::default()
                        .daily(vec![57.0, 61.0, 59.0, 62.0])
                        .limit(3000.0)
                        .period_start(20_800)
                        .period_end(20_830),
                ),
            ),
            example(
                "Too early",
                usage_forecast(
                    UsageForecastProps::default()
                        .daily(vec![42.0])
                        .limit(1000.0)
                        .period_end(30),
                ),
            ),
            example(
                "Limit reached",
                usage_forecast(
                    UsageForecastProps::default()
                        .daily(vec![160.0, 200.0, 280.0])
                        .limit(600.0)
                        .period_end(30),
                ),
            ),
        ],
    )
    .into_element()
}

/// Captures the mounted state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
