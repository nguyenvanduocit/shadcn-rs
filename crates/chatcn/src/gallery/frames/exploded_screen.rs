//! Exploded screen gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;

use gui::text;

/// Render examples.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let examples = {
            [example(
                "Layers apart",
                exploded_screen(ExplodedScreenProps::default().progress(0.9).layers(vec![
                    ExplodedLayer {
                        id: "base".into(),
                        depth: 0,
                        label: "Workspace".into(),
                        anchor: None,
                        shadow: false,
                        plane: true,
                        content: FrameSlot::new(super::sample_screen()),
                    },
                    ExplodedLayer {
                        id: "panel".into(),
                        depth: 1,
                        label: "Inspector".into(),
                        anchor: Some((0.5, 0.28)),
                        shadow: true,
                        plane: true,
                        content: FrameSlot::new(text("Inspector")),
                    },
                ])),
            )]
        };
        page_frame("Exploded screen", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("layers")?;
    Ok(())
}
