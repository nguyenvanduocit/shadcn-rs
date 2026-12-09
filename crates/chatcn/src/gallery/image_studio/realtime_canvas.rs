//! Realtime canvas gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{RealtimeCanvasProps, realtime_canvas};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the realtime canvas example.
pub fn render() -> Element {
    page_frame(
        "Realtime canvas",
        "Pause a real-time sketch session without clearing the output.",
        [example(
            "Realtime canvas",
            realtime_canvas(RealtimeCanvasProps::default().on_frame(|_| {})),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "realtime-canvas-pause")?;
    s.frame("interaction")?;
    Ok(())
}
