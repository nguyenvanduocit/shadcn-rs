//! Image loader examples.
use super::column;
use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::media::{ImageLoaderProps, ImageLoaderStatus, ImageLoaderVariant, MediaRatio, image_loader};

/// Build the example and states.
pub fn render() -> Element {
    component(|| {
        let progress = Signal::new(0.28_f32);
        let state = Signal::new(ImageLoaderStatus::Generating);
        page_frame(
            "Image loader",
            "Queued, partial and finished images keep the same frame size.",
            [
                example(
                    "Incremental scan",
                    column(8.0)
                        .width(420.0)
                        .child(crate::gallery::media::demo_button(
                            "image-loader-demo-finish",
                            "Finish",
                            move || {
                                progress.set(1.0);
                                state.set(ImageLoaderStatus::Done);
                            },
                        ))
                        .child(image_loader(
                            ImageLoaderProps::default()
                                .status(move || state.get())
                                .variant(ImageLoaderVariant::Scan)
                                .src(super::scene(0))
                                .alt("Clouds above a ridge".to_owned())
                                .progress(move || Some(progress.get()))
                                .eta(Some(8))
                                .aspect_ratio(MediaRatio::Size(16, 9)),
                        )),
                ),
                example(
                    "Queued mosaic",
                    image_loader(
                        ImageLoaderProps::default()
                            .variant(ImageLoaderVariant::Mosaic)
                            .queue_position(Some(2))
                            .aspect_ratio(MediaRatio::Size(4, 1))
                            .on_cancel(|| {}),
                    ),
                ),
                example(
                    "Failed",
                    image_loader(
                        ImageLoaderProps::default()
                            .status(ImageLoaderStatus::Error)
                            .aspect_ratio(MediaRatio::Size(4, 1))
                            .on_retry(|| {}),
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
    click_named(s, "image-loader-demo-finish")?;
    s.frame("finished")?;
    Ok(())
}
