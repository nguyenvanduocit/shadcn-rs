//! Swipe actions gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{SwipeAction, SwipeActionsProps, swipe_actions};
use gui::{Element, IntoElement, Scenario, ScenarioError, text};

/// Render the swipe actions example.
pub fn render() -> Element {
    page_frame(
        "Swipe actions",
        "Reveal actions for a conversation row.",
        [example(
            "Swipe actions",
            swipe_actions(
                SwipeActionsProps::default()
                    .children(Some(text("Design notes").into_element()))
                    .trailing(vec![SwipeAction {
                        id: "archive".into(),
                        label: "Archive".into(),
                        disabled: false,
                        on_action: gui::Callback::from(|()| {}),
                    }]),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "swipe-actions-menu")?;
    s.frame("interaction")?;
    Ok(())
}
