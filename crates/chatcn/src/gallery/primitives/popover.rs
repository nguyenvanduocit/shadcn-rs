//! Popover: a title, a description and a control under a trigger, on the chatcn surface.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::gallery::{click_named, example, page_frame};
use crate::primitives::popover::{popover, popover_description, popover_title};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let details = popover(
            button(ButtonVariant::Outline, ButtonSize::Default)
                .named("popover-trigger")
                .child("Model details"),
            |p| {
                p.padding(12.0).width(280.0).child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(4.0)
                        .child(popover_title("Fast model"))
                        .child(popover_description(
                            "Answers quickly with a shorter context. Switch to the large model for long documents.",
                        )),
                )
            },
        );
        page_frame(
            "Popover",
            "Rich content anchored to a trigger; Escape or a click outside closes it and focus returns.",
            [example("Details", details)],
        )
    })
    .into_element()
}

/// Closed, then open.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("closed")?;
    click_named(s, "popover-trigger")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("open")?;
    s.press(gui::NamedKey::Escape, gui::Modifiers::default());
    s.wait(std::time::Duration::from_millis(300));
    s.frame("closed again")?;
    Ok(())
}
