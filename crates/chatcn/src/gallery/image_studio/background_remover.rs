//! Background remover gallery.

use super::{mask, sample};
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{BackgroundRemoverProps, background_remover};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the background remover example.
pub fn render() -> Element {
    page_frame(
        "Background remover",
        "Refine a transparent cutout and export its pixels.",
        [example(
            "Background remover",
            background_remover(
                BackgroundRemoverProps::default()
                    .src(sample())
                    .alt("Desert study".to_owned())
                    .mask(mask())
                    .on_export(|_| {}),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "background-remover-keep")?;
    s.frame("interaction")?;
    Ok(())
}
