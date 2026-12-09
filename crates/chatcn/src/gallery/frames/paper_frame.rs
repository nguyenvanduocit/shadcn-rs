//! Paper frame gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            [
                example(
                    "Printed report",
                    paper_frame(
                        PaperFrameProps::default()
                            .stack(3)
                            .page_number(Some(2))
                            .page_count(Some(6))
                            .header(Some(FrameSlot::new(text("Quarterly review"))))
                            .guides(true),
                        sample_screen(),
                    ),
                ),
                example(
                    "Landscape",
                    paper_frame(
                        PaperFrameProps::default()
                            .size(PaperSize::Letter)
                            .orientation(PaperOrientation::Landscape)
                            .loading(true),
                        text(""),
                    ),
                ),
            ]
        };
        crate::gallery::page_frame("Paper frame", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("paper")?;
    Ok(())
}
