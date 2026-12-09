//! Monitor frame gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;

/// Render examples.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let examples = {
            [
                example(
                    "Desk monitor",
                    monitor_frame(MonitorFrameProps::default(), super::sample_screen()),
                ),
                example(
                    "All-in-one",
                    monitor_frame(
                        MonitorFrameProps::default()
                            .variant(MonitorVariant::AllInOne)
                            .stand(false),
                        super::sample_screen(),
                    ),
                ),
            ]
        };
        page_frame("Monitor frame", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("desk")?;
    Ok(())
}
