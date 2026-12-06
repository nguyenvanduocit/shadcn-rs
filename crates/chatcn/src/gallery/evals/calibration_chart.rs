//! Calibration chart gallery: an overconfident model and the same model after temperature scaling, as bars and as a
//! curve, an underconfident one with sparse bins, and the loading, empty and error states.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::evals::{CalibrationBin, CalibrationChartProps, CalibrationSeries, CalibrationVariant, calibration_chart};
use crate::gallery::{click_named, example, page_frame};

/// Ten bins: `(confidence, accuracy, cases)` from the 10–20% bin up.
fn bins(rows: &[(f64, f64, usize)]) -> Vec<CalibrationBin> {
    rows.iter()
        .zip(1_u32..)
        .map(|(&(c, a, n), i)| CalibrationBin::new(f64::from(i) / 10.0, f64::from(i.saturating_add(1)) / 10.0, c, a, n))
        .collect()
}

fn raw() -> Vec<CalibrationBin> {
    bins(&[
        (0.15, 0.17, 12),
        (0.25, 0.26, 40),
        (0.35, 0.34, 90),
        (0.45, 0.44, 150),
        (0.55, 0.53, 210),
        (0.65, 0.58, 290),
        (0.75, 0.63, 360),
        (0.85, 0.71, 520),
        (0.95, 0.82, 728),
    ])
}

fn scaled() -> Vec<CalibrationBin> {
    bins(&[
        (0.15, 0.2, 12),
        (0.25, 0.27, 40),
        (0.35, 0.36, 90),
        (0.45, 0.46, 150),
        (0.55, 0.55, 210),
        (0.65, 0.63, 290),
        (0.75, 0.72, 360),
        (0.85, 0.82, 520),
        (0.95, 0.9, 728),
    ])
}

fn pair() -> Vec<CalibrationSeries> {
    vec![
        CalibrationSeries::new("raw", "Sonnet", raw()),
        CalibrationSeries::new("scaled", "After scaling", scaled()),
    ]
}

/// The charts.
pub fn render() -> Element {
    page_frame(
        "Calibration chart",
        "How far a model's confidence is from how often it is right.",
        [
            example(
                "Overconfident at the top; scaling pulls it to the diagonal",
                calibration_chart(
                    CalibrationChartProps::default()
                        .title("Closed book QA".into())
                        .series(pair())
                        .footer("Scaled with T = 1.4, fitted on a held out split of 600 questions.".into()),
                ),
            ),
            example(
                "As a curve",
                calibration_chart(
                    CalibrationChartProps::default()
                        .series(pair())
                        .variant(CalibrationVariant::Curve)
                        .height(220.0),
                ),
            ),
            example(
                "Underconfident, sparse bins faded",
                calibration_chart(
                    CalibrationChartProps::default()
                        .height(220.0)
                        .series(vec![CalibrationSeries::new(
                            "rerank",
                            "Reranker",
                            bins(&[
                                (0.05, 0.12, 9),
                                (0.15, 0.27, 14),
                                (0.25, 0.38, 80),
                                (0.35, 0.48, 160),
                                (0.45, 0.58, 220),
                                (0.55, 0.66, 240),
                                (0.65, 0.72, 200),
                                (0.75, 0.79, 120),
                                (0.85, 0.85, 12),
                            ]),
                        )]),
                ),
            ),
            example(
                "Loading, empty and error",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(calibration_chart(
                        CalibrationChartProps::default().loading(true).height(180.0),
                    ))
                    .child(calibration_chart(
                        CalibrationChartProps::default().title("No calibration yet".into()),
                    ))
                    .child(calibration_chart(
                        CalibrationChartProps::default()
                            .title("No calibration yet".into())
                            .error(Some(
                                "The predictions carry no confidence. Turn on log probabilities and score again."
                                    .into(),
                            ))
                            .on_retry(|| {}),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Point at a bin and show the table.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.wait(std::time::Duration::from_millis(800));
    s.frame("ready")?;
    let (x, y) = crate::gallery::center_of(s, "calibration-chart-bin")?;
    s.hover(x, y);
    s.settle()?;
    s.frame("pointed")?;
    click_named(s, "calibration-chart-table-toggle")?;
    s.frame("table")?;
    Ok(())
}
