//! Zoom inset gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::NamedKey;
use gui::prelude::*;

/// Render examples.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let examples = {
            [example(
                "Inspect a message",
                zoom_inset(
                    ZoomInsetProps::default()
                        .viewport(FrameSize::new(640.0, 360.0))
                        .children(Some(FrameSlot::new(super::sample_screen())))
                        .placement(ZoomInsetPlacement::BottomEnd),
                ),
            )]
        };
        page_frame("Zoom inset", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.press(NamedKey::Tab, gui::Modifiers::default());
    s.press(NamedKey::ArrowRight, gui::Modifiers::default());
    s.frame("region-moved")?;
    Ok(())
}
