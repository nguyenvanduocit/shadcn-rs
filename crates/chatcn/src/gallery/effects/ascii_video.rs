//! ASCII video examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "ASCII video",
        "Turn each decoded frame into a selectable character grid.",
        [
            example(
                "Preview",
                ascii_video(
                    AsciiVideoProps::default()
                        .label("A wave in ASCII".into())
                        .video(VideoEffectInput {
                            frame: EffectRaster::grayscale(80, 48, |x, y| 0.5 + 0.48 * (x * 14.0 - y * 8.0).cos()),
                            status: VideoEffectStatus::Ready,
                            ..Default::default()
                        })
                        .columns(64),
                ),
            ),
            example(
                "Alternate state",
                ascii_video(
                    AsciiVideoProps::default()
                        .label("Camera character preview".into())
                        .video(VideoEffectInput {
                            camera: true,
                            status: VideoEffectStatus::Unavailable,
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
    crate::gallery::click_named(s, "ascii-video-pause")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
