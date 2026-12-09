//! Dither video examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Dither video",
        "Dither host-supplied video frames and present camera states.",
        [
            example(
                "Preview",
                dither_video(
                    DitherVideoProps::default()
                        .label("Dithered signal".into())
                        .video(VideoEffectInput {
                            frame: EffectRaster::grayscale(80, 48, |x, y| 0.5 + 0.45 * (x * 16.0 + y * 9.0).sin()),
                            status: VideoEffectStatus::Ready,
                            ..Default::default()
                        })
                        .pixel_size(4.0),
                ),
            ),
            example(
                "Alternate state",
                dither_video(
                    DitherVideoProps::default()
                        .label("Camera preview".into())
                        .video(VideoEffectInput {
                            camera: true,
                            status: VideoEffectStatus::Denied,
                            ..Default::default()
                        }),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "dither-video-pause")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
