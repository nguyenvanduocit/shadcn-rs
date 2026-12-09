//! Text roll examples.

use crate::effects::{TextRollDirection, TextRollProps, text_roll};
use gui::component::once;
use gui::{Signal, div};
use shadcn::{ButtonSize, ButtonVariant, button};

fn queue() -> Element {
    once::component(|| {
        let value = Signal::new("Queued".to_owned());
        div()
            .child(text_roll(move || {
                TextRollProps::default().value(value.get()).announce(true)
            }))
            .child(
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("text-roll-advance")
                    .child("Advance queue")
                    .on_click(move |_| {
                        let text = if value.with_untracked(|v| v == "Queued") {
                            "Rendering"
                        } else {
                            "Queued"
                        };
                        value.set(text.into());
                    }),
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
        "Text roll",
        "Roll a changed label without remounting its reading layer.",
        [
            example("Job status", queue()),
            example(
                "Alternate state",
                text_roll(
                    TextRollProps::default()
                        .value("3 seconds left".into())
                        .direction(TextRollDirection::Down)
                        .duration_ms(260),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "text-roll-advance")?;
    s.frame("entering")?;

    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
