//! Image edit region examples.
use super::column;
use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::media::{ImageEditMode, ImageEditRegionProps, MediaRatio, image_edit_region};

/// Build the example and states.
pub fn render() -> Element {
    component(|| {
        let sent = Signal::new(String::new());
        page_frame(
            "Image edit region",
            "Draw a mask, undo marks, and send a prompt with the selected region.",
            [
                example(
                    "Rectangle and brush",
                    column(8.0)
                        .width(420.0)
                        .child(image_edit_region(
                            ImageEditRegionProps::default()
                                .src(super::scene(0))
                                .alt("Mountains at dusk".to_owned())
                                .aspect_ratio(MediaRatio::Size(16, 9))
                                .on_submit(move |edit| sent.set(edit.prompt)),
                        ))
                        .child(gui::text_bound(move || sent.get())),
                ),
                example(
                    "Editing",
                    image_edit_region(
                        ImageEditRegionProps::default()
                            .src(super::scene(1))
                            .aspect_ratio(MediaRatio::Size(16, 9))
                            .default_mode(ImageEditMode::Brush)
                            .submitting(true),
                    ),
                ),
            ],
        )
    })
    .into_element()
}

/// Exercise the preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    let (x, y) = crate::gallery::center_of(s, "image-edit-region-image")?;
    s.drag((x - 35.0, y - 35.0), (x + 45.0, y + 35.0));
    s.frame("rectangle")?;
    click_named(s, "image-edit-region-undo")?;
    s.frame("undone")?;
    Ok(())
}
