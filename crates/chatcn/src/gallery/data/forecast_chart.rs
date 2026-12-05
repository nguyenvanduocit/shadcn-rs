//! Forecast chart gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::data::{ForecastChartProps, ForecastPoint, HistoryPoint, forecast_chart};
use crate::gallery::{example, page_frame};

/// Mount the gallery example.
pub fn render() -> Element {
    const DAY: i64 = 86_400_000;
    let history = (0..42)
        .map(|i| HistoryPoint::new(DAY.saturating_mul(i64::from(i)), 80.0 + f64::from(i % 7) * 5.0))
        .collect();
    let forecast = (42..72)
        .map(|i| {
            let value = 84.0 + f64::from(i % 7) * 5.0;
            ForecastPoint::new(
                DAY.saturating_mul(i64::from(i)),
                value,
                value - 12.0,
                value + 12.0,
                value - 22.0,
                value + 22.0,
            )
        })
        .collect();
    page_frame(
        "Forecast chart",
        "Explore expected demand and the range around it.",
        [example(
            "Daily orders",
            forecast_chart(
                ForecastChartProps::default()
                    .title("Orders")
                    .history(history)
                    .forecast(forecast),
            )
            .default_horizon(14),
        )],
    )
    .into_element()
}

/// Capture the example after the layout settles.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    Ok(())
}
