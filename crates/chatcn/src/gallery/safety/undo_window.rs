//! Archived newsletters with 10 s to undo; point at it to pause. And the states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, div};

use super::{grid, labelled};
use crate::gallery::{click_named, example, page_frame};
use crate::safety::{UndoSize, UndoState, UndoVariant, UndoWindowProps, undo_window};

/// The demo and the states.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Undo window",
            "Undo an agent action within a short window, with a countdown that pauses on hover.",
            [
                example(
                    "Archived newsletters",
                    div().max_width(Length::Px(560.0)).child(undo_window(
                        UndoWindowProps::new("Archived 214 newsletters")
                            .detail(Some("Older than 30 days, from 38 senders".to_owned()))
                            .undone_message(Some("214 newsletters are back in your inbox".to_owned()))
                            .on_undo(|reply| reply.done(())),
                    )),
                ),
                example(
                    "States",
                    grid()
                        .child(labelled(
                            "Paused",
                            undo_window(
                                UndoWindowProps::new("Moved 3 meetings to next week")
                                    .detail(Some("Design review, 1:1 with Ilse, vendor call".to_owned()))
                                    .paused(true),
                            ),
                        ))
                        .child(labelled(
                            "Toast",
                            undo_window(
                                UndoWindowProps::new("Deleted the staging branch")
                                    .detail(Some("feature/invoice-pdf, 12 commits".to_owned()))
                                    .duration(30)
                                    .variant(UndoVariant::Toast)
                                    .shortcut(Some("⌘Z".to_owned())),
                            ),
                        ))
                        .child(labelled(
                            "Small",
                            undo_window(UndoWindowProps::new("Renamed 14 files").size(UndoSize::Sm).duration(60)),
                        ))
                        .child(labelled(
                            "Undone",
                            undo_window(
                                UndoWindowProps::new("Archived 214 newsletters")
                                    .undone_message(Some("214 newsletters are back in your inbox".to_owned()))
                                    .default_state(UndoState::Undone),
                            ),
                        ))
                        .child(labelled(
                            "Window closed",
                            undo_window(
                                UndoWindowProps::new("Archived 214 newsletters").default_state(UndoState::Expired),
                            ),
                        ))
                        .child(labelled(
                            "Undo fails",
                            undo_window(UndoWindowProps::new("Sent the invoice").default_state(UndoState::Failed)),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Count, then undo.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(std::time::Duration::from_millis(2_000));
    s.settle()?;
    s.frame("counting")?;
    click_named(s, "undo-window-undo")?;
    s.frame("undone")?;
    Ok(())
}
