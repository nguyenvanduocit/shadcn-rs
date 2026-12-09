//! Dither avatar examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Dither avatar",
        "Print a persona's portrait and indicate presence by color and shape.",
        [
            example(
                "Preview",
                dither_avatar(
                    DitherAvatarProps::default()
                        .name("Code reviewer".into())
                        .status(Some(AvatarPresence::Busy))
                        .size(68.0)
                        .ring(true),
                ),
            ),
            example(
                "Alternate state",
                dither_avatar(
                    DitherAvatarProps::default()
                        .name("Mina Shore".into())
                        .look(DitherAvatarLook::Halftone)
                        .status(Some(AvatarPresence::Online))
                        .size(70.0)
                        .image(EffectRaster::grayscale(40, 40, |x, y| 1.0 - (x - 0.6).hypot(y - 0.35))),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
