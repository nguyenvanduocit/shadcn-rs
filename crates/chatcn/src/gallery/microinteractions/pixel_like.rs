//! Gallery for pixel like.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{PixelLikeProps, pixel_like};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("pixel-like")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Pixel like",
            "",
            [example(
                "Pixel like",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let liked = gui::Signal::new(false);
                        pixel_like(move || {
                            PixelLikeProps::default()
                                .liked(Some(liked.get()))
                                .count(if liked.get() { 1286 } else { 1285 })
                                .on_liked_change(move |value| liked.set(value))
                        })
                    },
                ),
            )],
        )
    })
    .into_element()
}
/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "pixel-like")?;
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
