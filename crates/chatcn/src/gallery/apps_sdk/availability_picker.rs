//! Demonstration and state examples for availability picker.

use crate::apps_sdk::{
    AvailabilityPickerProps, AvailabilityPickerStatus, WidgetLoadingProps, WidgetSkeletonsProps as PlaceholderProps,
    availability_picker, widget_loading, widget_skeletons as placeholder,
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
            "Availability picker",
            "",
            [
                example(
                    "Choose an open time",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            availability_picker(
                                AvailabilityPickerProps::default()
                                    .title("Office hours".into())
                                    .slots(vec![36_000, 39_600])
                                    .on_book(|_| {}),
                            )
                        },
                    ),
                ),
                example(
                    "Booking",
                    availability_picker(
                        AvailabilityPickerProps::default()
                            .title("Office hours".into())
                            .slots(vec![36_000, 39_600])
                            .on_book(|_| {})
                            .status(AvailabilityPickerStatus::Booking),
                    ),
                ),
                example(
                    "Booked",
                    availability_picker(
                        AvailabilityPickerProps::default()
                            .title("Office hours".into())
                            .slots(vec![36_000, 39_600])
                            .on_book(|_| {})
                            .status(AvailabilityPickerStatus::Booked)
                            .booked_note(Some("Calendar invitation sent".into())),
                    ),
                ),
                example(
                    "Booking failed",
                    availability_picker(
                        AvailabilityPickerProps::default()
                            .title("Office hours".into())
                            .slots(vec![36_000, 39_600])
                            .on_book(|_| {})
                            .default_value(Some(36_000))
                            .book_error(Some("That time has just been taken".into())),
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
    crate::gallery::click_named(s, "availability-picker-time")?;
    s.frame("interacted")?;
    Ok(())
}
