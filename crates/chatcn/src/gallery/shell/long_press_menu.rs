//! Long press menu gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{LongPressAction, LongPressMenuProps, long_press_menu};
use gui::{Element, IntoElement, Scenario, ScenarioError, text};

/// Render the long press menu example.
pub fn render() -> Element {
    page_frame(
        "Long press menu",
        "Open actions for a message with the keyboard or a hold.",
        [example(
            "Long press menu",
            long_press_menu(
                LongPressMenuProps::default()
                    .children(Some(text("The shipment arrives Tuesday.").into_element()))
                    .actions(vec![LongPressAction {
                        id: "copy".into(),
                        label: "Copy message".into(),
                        destructive: false,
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
    click_named(s, "long-press-menu-trigger")?;
    s.frame("interaction")?;
    Ok(())
}
