//! App window gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;

use gui::text;

/// Render examples.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let examples = {
            [
                example(
                    "Project window",
                    app_window(
                        AppWindowProps::default()
                            .title("Project notes".into())
                            .sidebar(Some(FrameSlot::new(text("Workspace"))))
                            .window_controls(
                                WindowControlsProps::default()
                                    .controls(WindowControlStyle::Glyphs)
                                    .on_close(Some(gui::Callback::new(|()| {}))),
                            ),
                        super::sample_screen(),
                    ),
                ),
                example(
                    "Inactive",
                    app_window(
                        AppWindowProps::default().title("Background".into()).inactive(true),
                        text("Recent files"),
                    ),
                ),
            ]
        };
        page_frame("App window", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("windows")?;
    Ok(())
}
