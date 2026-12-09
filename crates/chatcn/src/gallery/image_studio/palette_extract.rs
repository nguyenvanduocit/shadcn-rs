//! Palette extract gallery.

use super::sample;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{PaletteExtractProps, palette_extract};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the palette extract example.
pub fn render() -> Element {
    page_frame(
        "Palette extract",
        "Inspect dominant colors and preserve locked swatches during a shift.",
        [example(
            "Palette extract",
            palette_extract(PaletteExtractProps::default().src(sample()).on_apply_shift(|_| {})),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "palette-extract-swatch")?;
    s.frame("interaction")?;
    Ok(())
}
