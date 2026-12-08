//! Seat map gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget and an alternate state.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "Seat map",
            "Explore a cabin and place a seat hold.",
            [
                example(
                    "Interactive widget",
                    seat_map(
                        SeatMapProps::default()
                            .rows(vec![SeatMapRow {
                                id: "12".to_owned(),
                                label: "12".to_owned(),
                                exit: true,
                                seats: vec![
                                    Some(SeatMapSeat {
                                        id: "12A".to_owned(),
                                        label: "12A".to_owned(),
                                        tier: "standard".to_owned(),
                                        ..Default::default()
                                    }),
                                    None,
                                    Some(SeatMapSeat {
                                        id: "12C".to_owned(),
                                        label: "12C".to_owned(),
                                        tier: "standard".to_owned(),
                                        taken: true,
                                        ..Default::default()
                                    }),
                                ],
                            }])
                            .tiers(vec![SeatMapTier {
                                id: "standard".to_owned(),
                                label: "Standard".to_owned(),
                                price: 1500,
                            }])
                            .on_confirm(|_| {}),
                    ),
                ),
                example(
                    "Alternate state",
                    seat_map(
                        SeatMapProps::default()
                            .layout(SeatMapLayout::Venue)
                            .status(SeatMapStatus::Held),
                    ),
                ),
            ],
        )
    })
    .into_element()
}
/// Exercise the recorded page and capture its frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "seat-map-seat")?;
    s.frame("changed")?;

    Ok(())
}
