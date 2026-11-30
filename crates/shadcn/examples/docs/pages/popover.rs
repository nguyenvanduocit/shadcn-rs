use gui::prelude::*;
use gui::{Modifiers, NamedKey, ScenarioError, TextField, text};
use shadcn::{ButtonSize, ButtonVariant, button, input, label, popover};

use crate::{MOTION_MS, Render, Shot, demo, motion_frames, page};

pub fn render() -> Render {
    let fields = [
        ("Width", TextField::new("100%")),
        ("Max. width", TextField::new("300px")),
        ("Height", TextField::new("25px")),
        ("Max. height", TextField::new("none")),
    ];
    Box::new(move || {
        let t = shadcn::use_theme();
        let trigger = button(ButtonVariant::Outline, ButtonSize::Default).child("Open popover");
        page(
            "Popover",
            demo(
                "PopoverDemo.vue",
                popover(trigger, |panel| {
                    panel.width(320.0).child(
                        gui::column(|body| {
                            body.hug(
                                gui::column(|header| {
                                    header.hug(
                                        text("Dimensions")
                                            .font_weight(500)
                                            .line_height(LineHeight::Relative(1.0)),
                                    );
                                    header.hug(
                                        text("Set the dimensions for the layer.")
                                            .text_size(14.0)
                                            .line_height(20.0)
                                            .text_color(t.bind_ink(shadcn::theme::Tone::role(
                                                shadcn::theme::ColorRole::MutedForeground,
                                            ))),
                                    );
                                })
                                .gap(8.0),
                            );
                            body.hug(
                                gui::column(|form| {
                                    for (name, field) in fields {
                                        form.hug(
                                            gui::row(|row| {
                                                row.fill(1.0, label(name));
                                                row.fill(2.0, input().field(field).height(32.0));
                                            })
                                            .gap(16.0)
                                            .align_items(Align::Center),
                                        );
                                    }
                                })
                                .gap(8.0),
                            );
                        })
                        .gap(16.0),
                    )
                }),
            ),
        )
    })
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    motion_frames(s, "opening", &MOTION_MS, |s| s.click_text("Open popover"))?;
    motion_frames(s, "closing", &MOTION_MS, |s| {
        s.press(NamedKey::Escape, Modifiers::default());
        Ok(())
    })?;
    s.click_text("Open popover")?;
    s.frame("open")?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.frame("tab into content")?;
    s.press(NamedKey::Escape, Modifiers::default());
    s.frame("escape closed")?;
    s.click_text("Open popover")?;
    s.settle()?;
    s.click(800.0, 500.0);
    s.frame("outside press closed")?;
    s.click_text("Open popover")?;
    s.settle()?;
    s.click_text("Open popover")?;
    s.frame("trigger press closed")?;
    Ok(())
}
