//! Demonstration and state examples for location picker.

use crate::apps_sdk::{
    LocationPickerProps, LocationPickerSpot, WidgetLoadingProps, WidgetSkeletonsProps as PlaceholderProps,
    location_picker, widget_loading, widget_skeletons as placeholder,
};
use crate::gallery::{example, page_frame};
use crate::{ChatcnStream, script as run};
use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Show sample data and alternate states.
pub fn render() -> Element {
    once::component(|| {
        let stream = ChatcnStream::play(
            run()
                .assistant()
                .wait(Duration::from_millis(320))
                .text("Widget ready")
                .build(),
        );
        page_frame(
            "Location picker",
            "",
            [
                example(
                    "Set a point on the map",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            location_picker(LocationPickerProps::default().spots(vec![
                                    LocationPickerSpot::default()
                                        .id("north".into())
                                        .name("North entrance".into())
                                        .x(240.0)
                                        .y(140.0),
                                ]))
                        },
                    ),
                ),
                example(
                    "Free pin without suggested stops",
                    location_picker(
                        LocationPickerProps::default()
                            .spots(vec![
                                LocationPickerSpot::default()
                                    .id("north".into())
                                    .name("North entrance".into())
                                    .x(240.0)
                                    .y(140.0),
                            ])
                            .spots(vec![]),
                    ),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Capture the placeholder, the widget, and its primary action.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("waiting")?;
    s.wait(Duration::from_millis(720));
    s.frame("ready")?;
    crate::gallery::click_named(s, "location-picker-confirm")?;
    s.frame("interacted")?;
    Ok(())
}
