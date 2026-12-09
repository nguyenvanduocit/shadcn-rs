//! Annotated screenshot gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            [example(
                "Screenshot tour",
                annotated_screenshot(
                    AnnotatedScreenshotProps::default()
                        .viewport(FrameSize::new(640.0, 340.0))
                        .children(Some(FrameSlot::new(sample_screen())))
                        .callouts(vec![
                            ScreenshotCallout {
                                id: "summary".into(),
                                x: 0.35,
                                y: 0.3,
                                title: "Summary".into(),
                                description: "This section follows the current thread.".into(),
                                region: Some(ScreenshotRegion {
                                    x: 0.14,
                                    y: 0.18,
                                    width: 0.42,
                                    height: 0.34,
                                }),
                            },
                            ScreenshotCallout {
                                id: "messages".into(),
                                x: 0.64,
                                y: 0.68,
                                title: "Messages".into(),
                                description: "Replies appear below the summary.".into(),
                                ..ScreenshotCallout::default()
                            },
                        ]),
                ),
            )]
        };
        crate::gallery::page_frame("Annotated screenshot", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "annotated-screenshot-note")?;
    s.frame("spotlight")?;
    Ok(())
}
