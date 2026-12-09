//! Gallery for dither upload.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{DitherUploadFile, DitherUploadProps, dither_upload};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Provide sample image handling for this component.
pub(super) fn sample_image() -> Vec<u8> {
    (0..16_u8)
        .flat_map(|y| {
            (0..24_u8).flat_map(move |x| {
                if y < 6 {
                    [74 + x * 3, 128 + y * 5, 182, 255]
                } else if x.abs_diff(11) < y / 3 {
                    [218, 187, 122, 255]
                } else {
                    [62 + y * 3, 103 + x * 4, 70, 255]
                }
            })
        })
        .collect()
}

/// Samples from a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("dither-upload")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Dither upload",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Start)
                                .gap(12.0)
                                .child(dither_upload(DitherUploadProps::default()))
                        },
                    ),
                ),
                example(
                    "Transfer interrupted",
                    dither_upload(
                        DitherUploadProps::default()
                            .file(DitherUploadFile::from_rgba(
                                "courtyard.png",
                                40_480,
                                24,
                                16,
                                &sample_image(),
                            ))
                            .progress(0.48)
                            .error(Some("Connection interrupted".into()))
                            .on_retry(|| {}),
                    ),
                ),
                example(
                    "Receiving image",
                    dither_upload(
                        DitherUploadProps::default()
                            .file(DitherUploadFile::from_rgba(
                                "field-notes.png",
                                820_000,
                                24,
                                16,
                                &sample_image(),
                            ))
                            .progress(0.61)
                            .rate(41000.0)
                            .on_remove(|| {}),
                    ),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Record the start and final state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;

    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
