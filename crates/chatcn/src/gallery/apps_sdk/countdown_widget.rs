//! Countdown widget gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget and an alternate state.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "Countdown widget",
            "Run and pause a short instance-owned timer.",
            [
                example(
                    "Interactive widget",
                    countdown_widget(
                        CountdownWidgetProps::default()
                            .title("Read one chapter".to_owned())
                            .duration(gui::Bind::default_value(60)),
                    ),
                ),
                example(
                    "Alternate state",
                    countdown_widget(
                        CountdownWidgetProps::default()
                            .mode(CountdownMode::Until)
                            .target(gui::clock::script_epoch().checked_add(std::time::Duration::from_secs(3600))),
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
    crate::gallery::click_named(s, "countdown-start")?;
    s.frame("changed")?;

    Ok(())
}
