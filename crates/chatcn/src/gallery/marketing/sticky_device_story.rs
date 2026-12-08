//! Sticky device story gallery page.
use crate::gallery::{example, page_frame};
use crate::marketing::{StickyDeviceStep, StickyDeviceStoryProps, sticky_device_story};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Sticky device story",
        "Scroll through two screens.",
        [
            example(
                "Demo",
                sticky_device_story(
                    StickyDeviceStoryProps::default().steps(
                        [("draft", "Draft the outline"), ("review", "Review the result")]
                            .into_iter()
                            .map(|(id, title)| StickyDeviceStep {
                                id: id.to_owned(),
                                title: title.to_owned(),
                                description: "Follow the work on the device.".to_owned(),
                                screen: std::rc::Rc::new(move || gui::text(title).into_element()),
                            })
                            .collect(),
                    ),
                ),
            ),
            example(
                "Compact story",
                gui::div().width(430.0).child(sticky_device_story(
                    StickyDeviceStoryProps::default()
                        .height(380.0)
                        .side(crate::marketing::StickyDeviceSide::Start)
                        .steps(vec![StickyDeviceStep {
                            id: "work".to_owned(),
                            title: "Watch the work".to_owned(),
                            description: "The screen is inline on narrow sections.".to_owned(),
                            screen: std::rc::Rc::new(|| gui::text("Draft → review").into_element()),
                        }]),
                )),
            ),
        ],
    )
    .into_element()
}

/// Capture the demonstration.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "sticky-device-story-step")?;

    s.frame("selected")?;
    Ok(())
}
