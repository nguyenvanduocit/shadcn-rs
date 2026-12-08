//! What's new gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{WhatsNewItem, WhatsNewProps, whats_new};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "What's new",
        "",
        [
            example(
                "What's new",
                whats_new(WhatsNewProps::default().items(vec![
                    WhatsNewItem {
                        title: "Ask your first question".to_owned(),
                        body: "Start with a short prompt.".to_owned(),
                        ..WhatsNewItem::default()
                    },
                    WhatsNewItem {
                        title: "Choose a model".to_owned(),
                        ..WhatsNewItem::default()
                    },
                ])),
            ),
            example(
                "Previously seen",
                whats_new(
                    WhatsNewProps::default()
                        .version("April".to_owned())
                        .seen_version(Some("April".to_owned()))
                        .items(vec![WhatsNewItem {
                            title: "Project archives".to_owned(),
                            ..WhatsNewItem::default()
                        }]),
                ),
            ),
        ],
    )
    .into_element()
}

/// Captures the mounted state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "whats-new-next")?;
    s.frame("next-item")?;
    Ok(())
}
