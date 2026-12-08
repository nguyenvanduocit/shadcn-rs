//! List map widget gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget and an alternate state.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "List map widget",
            "Select a place in the list and read its details.",
            [
                example(
                    "Interactive widget",
                    list_map_widget(ListMapWidgetProps::default().places(vec![
                        MapPlace {
                            id: "garden".to_owned(),
                            name: "North Garden".to_owned(),
                            x: 0.25,
                            y: 0.35,
                            category: "Park".to_owned(),
                            detail: "A quiet path around the pond.".to_owned(),
                            rating: Some(4.6),
                            ..Default::default()
                        },
                        MapPlace {
                            id: "cafe".to_owned(),
                            name: "Corner café".to_owned(),
                            x: 0.71,
                            y: 0.62,
                            category: "Café".to_owned(),
                            price: Some(2),
                            ..Default::default()
                        },
                    ])),
                ),
                example(
                    "Alternate state",
                    list_map_widget(
                        ListMapWidgetProps::default()
                            .status(AppWidgetStatus::Error)
                            .on_retry(|()| {}),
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
    crate::gallery::click_named(s, "list-map-place")?;
    s.frame("changed")?;

    Ok(())
}
