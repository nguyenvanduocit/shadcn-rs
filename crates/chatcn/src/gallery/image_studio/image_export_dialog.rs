//! Image export dialog gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{CollectionImage, ImageExportDialogProps, image_export_dialog};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the image export dialog example.
pub fn render() -> Element {
    page_frame(
        "Image export dialog",
        "Choose dimensions and packaging before exporting.",
        [example(
            "Image export dialog",
            image_export_dialog(
                ImageExportDialogProps::default()
                    .images(vec![CollectionImage {
                        id: "study".into(),
                        width: 640,
                        height: 480,
                        ..Default::default()
                    }])
                    .on_export(|_| {}),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "image-export-trigger")?;
    s.frame("interaction")?;
    Ok(())
}
