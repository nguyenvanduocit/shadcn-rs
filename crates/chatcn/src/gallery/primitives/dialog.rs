//! Dialog: a confirmation at the small size and a form at the default size, on the chatcn card surface.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::gallery::{click_named, example, page_frame};
use crate::primitives::dialog::{DialogSize, dialog};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let confirm = dialog(DialogSize::Sm, "Delete this conversation?", |p| {
            p.named("dialog-content")
                .description("Its messages and files are removed. This cannot be undone.")
                .footer(|f| {
                    f.close(
                        button(ButtonVariant::Outline, ButtonSize::Default)
                            .named("dialog-cancel")
                            .child("Cancel"),
                    )
                    .child(button(ButtonVariant::Destructive, ButtonSize::Default).child("Delete"))
                })
        })
        .trigger(
            button(ButtonVariant::Outline, ButtonSize::Default)
                .named("dialog-trigger")
                .child("Delete conversation"),
        );
        let rename = dialog(DialogSize::Md, "Rename conversation", |p| {
            p.description("A short name helps you find it later.")
                .child(shadcn::input().placeholder("Untitled"))
                .footer(|f| {
                    f.close(button(ButtonVariant::Outline, ButtonSize::Default).child("Cancel"))
                        .child(button(ButtonVariant::Default, ButtonSize::Default).child("Save"))
                })
        })
        .trigger(button(ButtonVariant::Outline, ButtonSize::Default).child("Rename"));
        page_frame(
            "Dialog",
            "A focused task over a scrim: focus stays inside, Escape closes it and focus returns to the trigger.",
            [example(
                "Confirm and rename",
                div().display(Display::Flex).gap(12.0).child(confirm).child(rename),
            )],
        )
    })
    .into_element()
}

/// Closed, open, then cancelled.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("closed")?;
    click_named(s, "dialog-trigger")?;
    s.wait(std::time::Duration::from_millis(400));
    s.frame("open")?;
    click_named(s, "dialog-cancel")?;
    s.wait(std::time::Duration::from_millis(400));
    s.frame("cancelled")?;
    Ok(())
}
