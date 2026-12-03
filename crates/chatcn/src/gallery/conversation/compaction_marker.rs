//! Compaction marker (Pro): where a thread was summarized, with the tokens it saved and the summary on demand.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::stack;
use crate::conversation::{CompactionMarkerProps, CompactionStatus, compaction_marker};
use crate::gallery::{example, page_frame};

fn summary() -> Vec<String> {
    vec![
        "Planning a three day trip along the Algarve coast without a car. The ferry from Lagos stops for the winter, \
         so the 08:15 coast bus is the way to reach the 11:00 boat tour."
            .to_owned(),
        "Settled: two nights in Sagres, one in Lagos. Open: whether the Sunday timetable has a later return."
            .to_owned(),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let tokens = Some((182_400_u64, 23_900_u64, 200_000_u64));
        let states = stack(24.0)
            .width(640.0)
            .child(compaction_marker(
                CompactionMarkerProps::default()
                    .status(CompactionStatus::Compacting)
                    .messages(31_usize)
                    .tokens(tokens),
            ))
            .child(compaction_marker(
                CompactionMarkerProps::default()
                    .messages(31_usize)
                    .tokens(tokens)
                    .summary(summary()),
            ))
            .child(
                compaction_marker(
                    CompactionMarkerProps::default()
                        .messages(31_usize)
                        .tokens(tokens)
                        .summary(summary())
                        .on_show_originals(|| {}),
                )
                .default_open(true),
            )
            .child(compaction_marker(
                CompactionMarkerProps::default()
                    .status(CompactionStatus::Error)
                    .on_retry(|| {}),
            ));
        page_frame(
            "Compaction marker",
            "Where a long thread was summarized to make room: the tokens before and after, and the summary on demand.",
            [example("States", states)],
        )
    })
    .into_element()
}

/// The states, the meters settled.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(std::time::Duration::from_millis(400));
    s.frame("states")?;
    crate::gallery::click_named(s, "compaction-marker-trigger")?;
    s.frame("opened")?;
    Ok(())
}
