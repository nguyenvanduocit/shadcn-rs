//! Film grain examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Film grain",
        "Overlay a steady or pausable photographic grain pattern.",
        [
            example(
                "Preview",
                film_grain(
                    FilmGrainProps::default()
                        .caption("Photographic grain".into())
                        .intensity(0.14)
                        .animated(true),
                ),
            ),
            example(
                "Alternate state",
                film_grain(
                    FilmGrainProps::default()
                        .blend(FilmGrainBlend::SoftLight)
                        .grain_size(2)
                        .caption("Still grain".into()),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "film-grain-pause")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
