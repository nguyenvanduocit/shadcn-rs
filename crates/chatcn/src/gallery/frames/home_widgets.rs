//! Home widgets gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            let widgets = vec![HomeWidgetPlacement {
                id: "trip".into(),
                size: HomeWidgetSize::Medium,
                tone: HomeWidgetTone::Tinted,
                label: "Trip".into(),
                col: None,
                row: None,
                content: FrameSlot::new(widget_progress(
                    "Trip planner",
                    || (3, 5),
                    || "Reading hotel reviews".into(),
                    None,
                    text("Lisbon"),
                )),
            }];
            [
                example(
                    "Home",
                    plain_screen(
                        PlainScreenProps::default(),
                        home_screen(HomeScreenProps::default().widgets(widgets)),
                    ),
                ),
                example(
                    "Lock",
                    plain_screen(
                        PlainScreenProps::default(),
                        lock_screen(LockScreenProps::default().widgets(vec![FrameSlot::new(widget_gauge(
                            || 100.0,
                            "Progress",
                            72.0,
                            6.0,
                            "Ready",
                        ))])),
                    ),
                ),
            ]
        };
        crate::gallery::page_frame("Home widgets", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("lock-and-home")?;
    Ok(())
}
