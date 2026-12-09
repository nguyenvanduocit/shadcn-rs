//! Effect engine examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Effect engine",
        "Render retained effect cells from a shared, pausable frame clock.",
        [
            example(
                "Preview",
                effect_engine(
                    EffectEngineProps::default()
                        .progress(Some(0.54))
                        .dpr(2.0)
                        .max_pixels(90_000),
                ),
            ),
            example(
                "Alternate state",
                effect_engine(
                    EffectEngineProps::default()
                        .done(true)
                        .speed(0.0)
                        .paused(gui::Bind::default_value(true)),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "effect-engine-pause")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
