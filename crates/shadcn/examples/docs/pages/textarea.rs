use gui::prelude::*;
use gui::{Modifiers, NamedKey, ScenarioError, div, text};
use shadcn::{label, textarea};

use crate::{Render, Shot, demo, page, section};

pub fn render() -> Render {
    page(
        "Textarea",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(32.0)
            .child(demo(
                "TextareaDemo.vue",
                textarea().placeholder("Type your message here."),
            ))
            .child(demo(
                "TextareaDisabled.vue",
                shadcn::field(shadcn::FieldOrientation::Vertical, false)
                    .child(shadcn::field_label("Message").disabled(true))
                    .child(textarea().placeholder("Type your message here.").disabled(true)),
            ))
            .child(section(
                "With label and description",
                div()
                    .display(Display::Grid)
                    .gap(12.0)
                    .max_width(448.0)
                    .child(label("Your message"))
                    .child(textarea().placeholder("Type your message here."))
                    .child(
                        text("Type your message and press enter to send.")
                            .text_size(14.0)
                            .line_height(20.0)
                            .text_color(crate::palette_color(shadcn::theme::ColorRole::MutedForeground)),
                    ),
            )),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.frame("tab focus")?;
    s.type_text("First line of the message.");
    s.press(NamedKey::Enter, Modifiers::default());
    s.type_text("Second line, after Enter.");
    s.press(NamedKey::Enter, Modifiers::default());
    s.type_text(
        "A third line long enough to wrap across the width of the box, so the textarea grows with what is typed in it.",
    );
    s.frame("typed three lines")?;
    s.click(0.0, 0.0);
    let (x, y) = s.locate("Type your message here.")?;
    s.click(x, y);
    s.type_text("ignored");
    s.frame("disabled ignores typing")?;
    Ok(())
}
