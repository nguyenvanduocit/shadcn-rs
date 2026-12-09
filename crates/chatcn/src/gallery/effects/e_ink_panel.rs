//! E-ink panel examples.

use crate::effects::{EInkPanelProps, EInkRefresh, EInkRow, e_ink_panel, e_ink_text};
use gui::component::once;
use gui::{Signal, div};
use shadcn::{ButtonSize, ButtonVariant, button};

fn morning_brief() -> Element {
    once::component(|| {
        let edition = Signal::new(0_u64);
        let words = crate::stream::ChatcnStream::play(
            crate::stream::script()
                .assistant()
                .text("Brick platforms are wet. Use the covered entrance.")
                .build(),
        );
        div()
            .child(e_ink_panel(move || {
                EInkPanelProps::default().refresh_key(edition.get()).rows(vec![
                    EInkRow {
                        id: "weather".into(),
                        heading: "Morning brief".into(),
                        body: "The rain moves east before noon.".into(),
                    },
                    EInkRow {
                        id: "schedule".into(),
                        heading: "Schedule".into(),
                        body: if edition.get() % 2 == 0 {
                            "First train at 09:20."
                        } else {
                            "First train at 09:35."
                        }
                        .into(),
                    },
                ])
            }))
            .child(e_ink_text(
                move || {
                    words.with_messages(|messages| messages.last().map(|message| message.text()).unwrap_or_default())
                },
                350,
            ))
            .child(
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("e-ink-panel-update")
                    .child("Next edition")
                    .on_click(move |_| edition.update(|version| *version = version.saturating_add(1))),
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
        "E-ink panel",
        "Refresh changed rows of a paper-like reading panel.",
        [
            example("Morning brief", morning_brief()),
            example(
                "Alternate state",
                e_ink_panel(
                    EInkPanelProps::default()
                        .mode(EInkRefresh::Full)
                        .rows(vec![EInkRow {
                            id: "edition".into(),
                            heading: "Evening edition".into(),
                            body: "All services running.".into(),
                        }])
                        .reduced_motion(Some(true)),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "e-ink-panel-update")?;
    s.frame("refreshing")?;

    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
