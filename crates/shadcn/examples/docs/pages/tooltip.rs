use std::time::Duration;

use gui::prelude::*;
use gui::{Modifiers, NamedKey, ScenarioError, Side, SideAlign, column, row, text};
use shadcn::{ButtonSize, ButtonVariant, button, tooltip};

use crate::{MOTION_MS, Render, Shot, demo, motion_frames, page, section};

const SIDES: [(&str, Side); 4] = [
    ("Left", Side::Left),
    ("Top", Side::Top),
    ("Bottom", Side::Bottom),
    ("Right", Side::Right),
];

pub fn render() -> Render {
    let hover_button = |label: &str| button(ButtonVariant::Outline, ButtonSize::Default).child(label.to_owned());
    page(
        "Tooltip",
        column(|lay| {
            lay.hug(demo(
                "TooltipDemo.vue",
                tooltip(hover_button("Hover"), text("Add to library")),
            ));
            lay.hug(section(
                "Sides",
                row(|buttons| {
                    for (name, side) in SIDES {
                        buttons.hug(
                            tooltip(hover_button(name), text("Add to library"))
                                .side(side)
                                .align(SideAlign::Center),
                        );
                    }
                })
                .gap(8.0)
                .padding_left(112.0),
            ));
            lay.hug(section(
                "700ms delay",
                row(|buttons| {
                    buttons.hug(
                        tooltip(hover_button("Wait for it"), text("Took its time"))
                            .delay_duration(Duration::from_millis(700)),
                    );
                }),
            ));
        })
        .gap(40.0),
    )
}

/// Let a delay pass, running the timers it started.
fn wait(s: &mut Shot, ms: u64) {
    s.wait(Duration::from_millis(ms));
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    motion_frames(s, "opening", &MOTION_MS, |s| {
        let (x, y) = s.locate("Hover")?;
        s.hover(x, y);
        wait(s, 500);
        Ok(())
    })?;
    motion_frames(s, "closing", &MOTION_MS, |s| {
        s.press(NamedKey::Escape, Modifiers::default());
        Ok(())
    })?;
    s.hover(800.0, 600.0);
    wait(s, 400);
    let (x, y) = s.locate("Hover")?;
    s.hover(x, y);
    wait(s, 400);
    s.frame("hovered 400ms: hidden")?;
    wait(s, 100);
    s.frame("hovered 500ms: shown")?;
    s.press(NamedKey::Escape, Modifiers::default());
    s.frame("escape hides it")?;
    // Within the skip delay of the last one, each opens at once.
    for (name, _) in SIDES {
        let (x, y) = s.locate(name)?;
        s.hover(x, y);
        s.frame(&format!("{name} side"))?;
    }
    s.hover(800.0, 600.0);
    s.frame("pointer left")?;
    // Past the skip delay.
    wait(s, 400);
    let (x, y) = s.locate("Wait for it")?;
    s.hover(x, y);
    wait(s, 200);
    s.frame("delayed, 200ms: hidden")?;
    wait(s, 550);
    s.frame("delayed, 750ms: shown")?;
    s.click(x, y);
    s.frame("press hides it")?;
    s.hover(800.0, 600.0);
    s.press(NamedKey::Tab, Modifiers::default());
    s.frame("tab focus shows it")?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.frame("tab on: the next one's")?;
    Ok(())
}
