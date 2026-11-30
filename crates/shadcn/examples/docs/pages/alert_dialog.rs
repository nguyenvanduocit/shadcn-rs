use gui::prelude::*;
use gui::{Modifiers, NamedKey, ScenarioError, Signal, text_bound};
use shadcn::{ButtonSize, ButtonVariant, alert_dialog, button};

use crate::{MOTION_MS, Render, Shot, demo, motion_frames, page};

pub fn render() -> Render {
    let confirmed = Signal::labeled("confirmed", 0_u32);
    Box::new(move || {
        const DESCRIPTION: &str = "This action cannot be undone. This will permanently delete your account and remove your data from our servers.";
        let dialog = alert_dialog("Are you absolutely sure?", |panel| {
            panel.description(DESCRIPTION).footer(|f| {
                f.cancel("Cancel")
                    .action("Continue", move |()| confirmed.update(|n| *n = n.saturating_add(1)))
            })
        })
        .trigger(button(ButtonVariant::Outline, ButtonSize::Default).child("Show Dialog"));
        page(
            "Alert Dialog",
            gui::column(|column| {
                column.hug(demo("AlertDialogDemo.vue", dialog));
                column.hug(
                    text_bound(move || format!("Continued {} times", confirmed.get()))
                        .text_size(14.0)
                        .line_height(20.0),
                );
            })
            .align_items(Align::Start)
            .gap(16.0),
        )
    })
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    motion_frames(s, "opening", &MOTION_MS, |s| s.click_text("Show Dialog"))?;
    motion_frames(s, "closing", &MOTION_MS, |s| {
        s.press(NamedKey::Escape, Modifiers::default());
        Ok(())
    })?;
    s.click_text("Show Dialog")?;
    s.frame("open")?;
    s.click(20.0, 600.0);
    s.frame("outside press keeps it open")?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.frame("tab to cancel")?;
    s.press(NamedKey::Escape, Modifiers::default());
    s.frame("escape closed")?;
    s.click_text("Show Dialog")?;
    s.settle()?;
    s.click_text("Continue")?;
    s.frame("continued")?;
    Ok(())
}
