use gui::prelude::*;
use gui::{Modifiers, NamedKey, ScenarioError, TextField, div};
use shadcn::{ButtonSize, ButtonVariant, SheetSide, button, input, label, sheet};

use crate::{Render, Shot, demo, motion_frames, page, section};

const SIDES: [(&str, SheetSide); 4] = [
    ("Top", SheetSide::Top),
    ("Right", SheetSide::Right),
    ("Bottom", SheetSide::Bottom),
    ("Left", SheetSide::Left),
];

pub fn render() -> Render {
    let name = TextField::new("Pedro Duarte");
    let username = TextField::new("@peduarte");
    Box::new(move || {
        let field = |name: &str, f: &TextField| {
            div()
                .display(Display::Grid)
                .gap(12.0)
                .child(label(name))
                .child(input().field(*f))
        };
        let profile = |side: SheetSide| {
            sheet(side, "Edit profile", |p| {
                p.description("Make changes to your profile here. Click save when you're done.")
                    .child(
                        div()
                            .display(Display::Grid)
                            .flex(Flex::grow(1.0))
                            .grid_auto_rows(Track::MinContent)
                            .gap(24.0)
                            .padding_x(16.0)
                            .child(field("Name", &name))
                            .child(field("Username", &username)),
                    )
                    .footer(|f| {
                        f.child(button(ButtonVariant::Default, ButtonSize::Default).child("Save changes"))
                            .close(button(ButtonVariant::Outline, ButtonSize::Default).child("Close"))
                    })
            })
        };
        page(
            "Sheet",
            gui::column(|column| {
                column.hug(demo(
                    "SheetDemo.vue",
                    profile(SheetSide::Right)
                        .display(Display::Flex)
                        .trigger(button(ButtonVariant::Outline, ButtonSize::Default).child("Open")),
                ));
                column.hug(section(
                    "Sides",
                    div()
                        .display(Display::Flex)
                        .gap(8.0)
                        .children(SIDES.iter().map(|(name, side)| {
                            profile(*side).trigger(button(ButtonVariant::Outline, ButtonSize::Default).child(*name))
                        })),
                ));
            })
            .gap(32.0),
        )
    })
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    motion_frames(s, "opening", &[0, 125, 250, 500], |s| s.click_text("Open"))?;
    motion_frames(s, "closing", &[0, 75, 150, 300], |s| {
        s.press(NamedKey::Escape, Modifiers::default());
        Ok(())
    })?;
    s.click_text("Open")?;
    s.frame("right open")?;
    s.press(NamedKey::Escape, Modifiers::default());
    s.frame("escape closed")?;
    for side in ["Top", "Bottom", "Left"] {
        s.click_text(side)?;
        s.frame(&format!("{side} open"))?;
        s.click_text("Close")?;
        s.settle()?;
    }
    s.click_text("Left")?;
    s.settle()?;
    s.click(900.0, 320.0);
    s.frame("overlay press closed")?;
    Ok(())
}
