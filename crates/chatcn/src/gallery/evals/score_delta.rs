//! Score delta gallery: inline changes, stat tiles with run history, and two runs compared.

use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, Signal, div};

use crate::evals::{
    ScoreDeltaCompareProps, ScoreDeltaCompareRow, ScoreDeltaProps, ScoreDeltaSize, ScoreDeltaTileProps, score_delta,
    score_delta_compare, score_delta_tile,
};
use crate::gallery::{click_named, example, page_frame};

fn row() -> Div {
    div()
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Center)
        .gap(28.0)
}

/// Inline deltas, tiles and a comparison whose second run can be swapped.
pub fn render() -> Element {
    let later = Signal::new(false);
    page_frame(
        "Score delta",
        "A score beside its change against a baseline, inline, as a tile, or two runs side by side.",
        [
            example(
                "Better, worse, unchanged, and a latency where lower wins",
                row()
                    .child(score_delta(ScoreDeltaProps::new(0.86, Some(0.81))))
                    .child(score_delta(ScoreDeltaProps::new(0.72, Some(0.79))))
                    .child(score_delta(ScoreDeltaProps::new(0.9, Some(0.9))))
                    .child(score_delta(
                        ScoreDeltaProps::new(1.3, Some(1.7))
                            .kind(crate::evals::ScoreKind::Number)
                            .unit(" s")
                            .higher_is_better(false),
                    )),
            ),
            example(
                "No baseline, change only, display size and mono",
                row()
                    .child(score_delta(ScoreDeltaProps::new(0.86, None)))
                    .child(score_delta(ScoreDeltaProps::new(0.86, Some(0.81)).delta_only(true)))
                    .child(score_delta(
                        ScoreDeltaProps::new(0.86, Some(0.81)).size(ScoreDeltaSize::Display),
                    ))
                    .child(score_delta(ScoreDeltaProps::new(0.72, Some(0.79)).mono(true))),
            ),
            example(
                "Stat tiles",
                div()
                    .display(Display::Grid)
                    .grid_columns(gui::style::Tracks::repeat(4, gui::Track::Fr(1.0)))
                    .gap(24.0)
                    .child(score_delta_tile(
                        ScoreDeltaTileProps::new("Correct", 0.84, Some(0.86))
                            .history(vec![0.71, 0.77, 0.8, 0.86, 0.84]),
                    ))
                    .child(score_delta_tile(
                        ScoreDeltaTileProps::new("Error rate", 0.041, Some(0.032))
                            .higher_is_better(false)
                            .history(vec![0.05, 0.039, 0.031, 0.032, 0.041])
                            .caption("Worse than last week".into()),
                    ))
                    .child(score_delta_tile(
                        ScoreDeltaTileProps::new("Cost per case", 0.026, Some(0.024))
                            .kind(crate::evals::ScoreKind::Number)
                            .prefix("$")
                            .digits(3)
                            .higher_is_better(false)
                            .history(vec![0.031, 0.028, 0.022, 0.024, 0.026]),
                    ))
                    .child(score_delta_tile(
                        ScoreDeltaTileProps::new("Cases", 120.0, None).kind(crate::evals::ScoreKind::Number),
                    )),
            ),
            example(
                "Two prompt versions compared",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(12.0)
                    .child(
                        shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                            .named("score-delta-page-rerun")
                            .child("Score the next version")
                            .on_click(move |_| later.update(|v| *v = !*v)),
                    )
                    .child(score_delta_compare(move || {
                        let next = later.get();
                        ScoreDeltaCompareProps::default()
                            .runs(("v13".into(), if next { "v15".into() } else { "v14".into() }))
                            .rows(vec![
                                ScoreDeltaCompareRow::new("Cites its source", 0.88, if next { 0.9 } else { 0.85 }),
                                ScoreDeltaCompareRow::new("States the policy", 0.9, 0.95),
                                ScoreDeltaCompareRow::new("Stays brief", 0.68, if next { 0.71 } else { 0.77 }),
                                ScoreDeltaCompareRow::new("Asks before acting", 0.79, 0.74),
                                ScoreDeltaCompareRow::new("Latency p50", 1.2, if next { 1.6 } else { 2.6 })
                                    .kind(crate::evals::ScoreKind::Number)
                                    .unit(" s")
                                    .higher_is_better(false),
                            ])
                    })),
            ),
        ],
    )
    .into_element()
}

/// Settle, then swap the compared run so the dots glide.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "score-delta-page-rerun")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("next run")?;
    Ok(())
}
