//! Glyph morph examples.

use crate::effects::{GlyphMorphProps, MorphGlyph, glyph_morph};
use gui::component::once;
use gui::{Signal, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

fn playback() -> Element {
    once::component(|| {
        let playing = Signal::new(false);
        div().child(
            button(ButtonVariant::Outline, ButtonSize::Sm)
                .named("glyph-morph-toggle")
                .child(glyph_morph(move || {
                    GlyphMorphProps::default()
                        .icon(if playing.get() {
                            MorphGlyph::pause()
                        } else {
                            MorphGlyph::play()
                        })
                        .size(32.0)
                }))
                .child(text_bound(move || if playing.get() { "Pause" } else { "Play" }.into()))
                .on_click(move |_| playing.set(!playing.get_untracked())),
        )
    })
    .into_element()
}
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Glyph morph",
        "Interpolate corresponding strokes between icon poses.",
        [
            example("Playback toggle", playback()),
            example(
                "Alternate state",
                glyph_morph(
                    GlyphMorphProps::default()
                        .icon(MorphGlyph::pause())
                        .size(32.0)
                        .rotate(45.0)
                        .label("Pause symbol".into()),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "glyph-morph-toggle")?;
    s.frame("interpolating")?;

    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
