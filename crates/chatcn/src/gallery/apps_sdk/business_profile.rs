//! Demonstration and state examples for business profile.

use crate::apps_sdk::{
    BusinessProfileHours, BusinessProfileKind, BusinessProfileProps, WidgetLoadingProps,
    WidgetSkeletonsProps as PlaceholderProps, business_profile, widget_loading, widget_skeletons as placeholder,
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
            "Business profile",
            "",
            [
                example(
                    "Check hours",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            business_profile(
                                BusinessProfileProps::default()
                                    .name("Harbor Books".into())
                                    .verified(true)
                                    .hours(vec![BusinessProfileHours::default().day(1).open(540).close(1020)]),
                            )
                        },
                    ),
                ),
                example(
                    "Verified person in another time zone",
                    business_profile(
                        BusinessProfileProps::default()
                            .name("Harbor Books".into())
                            .verified(true)
                            .hours(vec![BusinessProfileHours::default().day(1).open(540).close(1020)])
                            .kind(BusinessProfileKind::Person)
                            .time_zone("Asia/Tokyo".into())
                            .subtitle("Customer support".into()),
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
    crate::gallery::click_named(s, "business-profile-hours")?;
    s.frame("interacted")?;
    Ok(())
}
