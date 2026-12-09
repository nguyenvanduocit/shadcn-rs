//! Gallery for upload resolve.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{UploadResolveProps, UploadResolveStatus, upload_resolve, upload_resolve_previews};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Samples from a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("upload-resolve")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Upload resolve",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let (sharp, passes) =
                                upload_resolve_previews(24, 16, &super::dither_upload::sample_image())
                                    .map_or((None, Vec::new()), |(sharp, passes)| (Some(sharp), passes));
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Start)
                                .gap(12.0)
                                .child(upload_resolve(
                                    UploadResolveProps::default()
                                        .src(sharp)
                                        .preview_steps(passes)
                                        .name("wall-garden.png".into())
                                        .progress(0.38),
                                ))
                        },
                    ),
                ),
                example(
                    "Ready",
                    upload_resolve(
                        UploadResolveProps::default()
                            .name("station.png".into())
                            .bytes(38020)
                            .status(UploadResolveStatus::Done)
                            .on_remove(|| {}),
                    ),
                ),
                example(
                    "Failed",
                    upload_resolve(
                        UploadResolveProps::default()
                            .name("desk.png".into())
                            .progress(0.45)
                            .status(UploadResolveStatus::Error)
                            .on_retry(|| {}),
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
