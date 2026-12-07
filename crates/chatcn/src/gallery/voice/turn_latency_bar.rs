//! Turn latency bar gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{
    LatencyStage, LatencyStages, LatencyStatus, TurnLatency, TurnLatencyBarProps, TurnLatencyBreakdownProps,
    turn_latency_bar, turn_latency_breakdown,
};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Turn latency bar",
        "",
        [
            example(
                "Turn latency bar",
                turn_latency_bar(
                    TurnLatencyBarProps::default()
                        .turn(TurnLatency {
                            id: "turn".to_owned(),
                            label: Some("Turn 4".to_owned()),
                            stages: LatencyStages {
                                transcriber: Some(90),
                                endpointing: Some(120),
                                llm: Some(420),
                                voice: Some(90),
                                transport: Some(50),
                            },
                            ..TurnLatency::default()
                        })
                        .p50(Some(620))
                        .p90(Some(890)),
                ),
            ),
            example(
                "Failed stage",
                turn_latency_bar(TurnLatencyBarProps::default().turn(TurnLatency {
                    id: "failed".to_owned(),
                    stages: LatencyStages {
                        transcriber: Some(95),
                        ..LatencyStages::default()
                    },
                    status: LatencyStatus::Failed,
                    failed_at: Some(LatencyStage::Llm),
                    ..TurnLatency::default()
                })),
            ),
            example(
                "Breakdown",
                turn_latency_breakdown(TurnLatencyBreakdownProps::default().turns(vec![TurnLatency {
                    id: "turn".to_owned(),
                    stages: LatencyStages {
                        llm: Some(440),
                        voice: Some(110),
                        ..LatencyStages::default()
                    },
                    ..TurnLatency::default()
                }])),
            ),
        ],
    )
    .into_element()
}

/// Captures this page's interaction states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
