//! Plain screen gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            let mut compact = FrameOptions::default();
            compact.width = FrameWidth::Pixels(250.0);
            [
                example(
                    "Phone viewport",
                    plain_screen(PlainScreenProps::default().frame(compact), sample_screen()),
                ),
                example(
                    "Content only",
                    plain_screen(
                        PlainScreenProps::default()
                            .frame(compact)
                            .status_bar(FrameStatusBar::Hidden),
                        sample_screen(),
                    ),
                ),
            ]
        };
        crate::gallery::page_frame("Plain screen", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("scaled")?;
    Ok(())
}
