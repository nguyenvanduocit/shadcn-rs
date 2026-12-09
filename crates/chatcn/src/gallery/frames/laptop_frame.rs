//! Laptop frame gallery.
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
                    "At work",
                    laptop_frame(
                        LaptopFrameProps::default()
                            .view(LaptopView::ThreeQuarter)
                            .camera(true)
                            .pressed_keys(vec!["KeyK".into()]),
                        super::sample_screen(),
                    ),
                ),
                example(
                    "Asleep",
                    laptop_frame(
                        LaptopFrameProps::default().view(LaptopView::Side).screen(false),
                        text("Sleeping display"),
                    ),
                ),
            ]
        };
        page_frame("Laptop frame", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("laptop-views")?;
    Ok(())
}
