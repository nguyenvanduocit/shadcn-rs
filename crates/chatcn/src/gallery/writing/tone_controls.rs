//! Tone controls gallery.

use gui::prelude::*;
use gui::{Element, NamedKey, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::writing::{ToneControlsProps, ToneRewrite, ToneValue, tone_controls};

const REPLY: &str = "We are writing to let you know that order 4471-B will arrive about nine working days later than \
                     planned. Our supplier of the stainless steel housings has run short, and the sensors cannot ship \
                     without them. We can send the first 120 units now in plastic housings, which are rated to 60 °C, \
                     and replace them later at no cost. Please tell us by Friday 6 November which option you prefer.";

fn rewrites() -> Vec<(ToneValue, ToneRewrite)> {
    let t = |s: &str| ToneRewrite::Text(s.to_owned());
    vec![
        (
            ToneValue::new(1, 0),
            t(
                "Order 4471-B is about nine working days late because of a housing shortage. We can send 120 units now \
               in plastic housings (rated to 60 °C) and swap them later for free. Which would you prefer? Please tell \
               us by Friday 6 November.",
            ),
        ),
        (ToneValue::new(1, 1), t(REPLY)),
        (
            ToneValue::new(0, 0),
            t(
                "Order 4471-B is delayed by approximately nine working days owing to a housing shortage. We can ship \
               120 units now in plastic housings (rated to 60 °C) and replace them at no charge. Please confirm your \
               preference by Friday 6 November.",
            ),
        ),
        (
            ToneValue::new(2, 0),
            t(
                "Heads up: order 4471-B is running about nine working days late. We can send 120 units now in plastic \
               housings (good to 60 °C) and swap them later, free. Let us know by Friday 6 November!",
            ),
        ),
    ]
}

/// The pad over a delay reply: points that take a moment once, an error, disabled and five tone stops.
pub fn render() -> Element {
    let asked: Signal<Vec<(ToneValue, ToneRewrite)>> = Signal::new(rewrites());
    let applied = Signal::new(None::<String>);
    page_frame(
        "Tone controls",
        "Tone and length for a rewrite on one pad, with a live preview.",
        [
            example(
                "A delay reply",
                tone_controls(move || {
                    ToneControlsProps::new(REPLY)
                        .rewrites(asked.get())
                        .on_apply(move |t, _| applied.set(Some(t)))
                        .on_cancel(move || applied.set(None))
                })
                .default_value(ToneValue::new(1, 0))
                .on_value_change(move |v| {
                    // An unwritten point takes a moment once: it loads and stays loading in the gallery.
                    if asked.with_untracked(|a| !a.iter().any(|(k, _)| *k == v)) {
                        asked.update(|a| a.push((v, ToneRewrite::Loading)));
                    }
                }),
            ),
            example(
                "Rewriting",
                tone_controls(
                    ToneControlsProps::new(REPLY).rewrites(vec![(ToneValue::new(2, 2), ToneRewrite::Loading)]),
                )
                .default_value(ToneValue::new(2, 2)),
            ),
            example(
                "Error",
                tone_controls(
                    ToneControlsProps::new(REPLY)
                        .rewrites(vec![(
                            ToneValue::new(0, 2),
                            ToneRewrite::Error(
                                "The rewrite was cut off at the 400 token limit. Pick a shorter length, or retry with \
                                 a higher limit."
                                    .into(),
                            ),
                        )])
                        .on_retry(|_| {}),
                )
                .default_value(ToneValue::new(0, 2)),
            ),
            example(
                "Disabled while the draft is locked",
                tone_controls(ToneControlsProps::new(REPLY).rewrites(rewrites()).disabled(true))
                    .default_value(ToneValue::new(0, 0)),
            ),
            example(
                "Five tone stops",
                tone_controls(
                    ToneControlsProps::new(REPLY)
                        .tones(
                            ["Formal", "Polite", "Neutral", "Friendly", "Casual"]
                                .map(str::to_owned)
                                .to_vec(),
                        )
                        .rewrites(rewrites()),
                ),
            ),
        ],
    )
    .into_element()
}

/// Step the first pad by key, show the original, and replace.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "tone-controls-original")?;
    s.frame("original")?;
    click_named(s, "tone-controls-original")?;
    click_named(s, "tone-controls-pad")?;
    s.press(NamedKey::ArrowLeft, gui::Modifiers::default());
    s.settle()?;
    s.frame("formal")?;
    click_named(s, "tone-controls-apply")?;
    s.frame("replaced")?;
    Ok(())
}
