//! Repeated shipment errors grouped by their message signature.

use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::observability::{ErrorEvent, ErrorGroupsProps, ErrorSample, error_groups, group_errors};

/// Mount grouped events and a quiet state.
pub fn render() -> Element {
    let now = 86_400_000_u64;
    let events = (0..22_u32)
        .map(|index| ErrorEvent {
            kind: "Timeout".to_owned(),
            sample: ErrorSample {
                trace_id: format!("ship-{index}"),
                message: format!("Lookup for shipment {} timed out", index.saturating_add(100)),
                at_ms: now.saturating_sub(u64::from(index).saturating_mul(360_000)),
            },
            stack: Some("ShipmentLookup → execute → transport".to_owned()),
        })
        .collect::<Vec<_>>();
    page_frame(
        "Error groups",
        "Inspect the traces and timing behind repeated failures.",
        [
            example(
                "Shipment lookups",
                error_groups(
                    ErrorGroupsProps::default()
                        .groups(group_errors(&events, now))
                        .now(Some(now))
                        .on_open_trace(|_| {})
                        .on_status_change(|_, _| {}),
                ),
            ),
            example("Quiet period", error_groups(ErrorGroupsProps::default())),
        ],
    )
    .into_element()
}

/// Open the samples under the group.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("groups")?;
    click_named(s, "error-groups-disclose")?;
    s.frame("samples")?;
    Ok(())
}
