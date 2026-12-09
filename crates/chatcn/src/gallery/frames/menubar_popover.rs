//! Menubar popover gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            [
                example(
                    "Agent menu",
                    menubar_popover(
                        MenubarPopoverProps::default().label("Audit".into()),
                        col(8.0).child(text("Recent runs")).child(text("All checks finished.")),
                    ),
                ),
                example(
                    "Closed",
                    menubar_popover(
                        MenubarPopoverProps::default()
                            .default_open(false)
                            .height(Length::Px(120.0)),
                        text("No runs yet"),
                    ),
                ),
            ]
        };
        crate::gallery::page_frame("Menubar popover", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.press(NamedKey::Escape, gui::Modifiers::default());
    s.frame("closed")?;
    Ok(())
}
