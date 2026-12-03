use gui::prelude::*;
use gui::{Modifiers, NamedKey, ScenarioError, Signal, div};
use shadcn::{
    ControlLabel, FieldOrientation, checkbox, field, field_content, field_description, field_group, field_label,
    field_label_card, field_title, label,
};

use crate::{Render, Shot, demo, page};

/// The centre of the `nth` node named `name` in the last frame.
fn spot(s: &Shot, name: &str, nth: usize) -> Result<(f32, f32), ScenarioError> {
    s.last()
        .nodes
        .iter()
        .filter(|n| n.name == Some(name))
        .nth(nth)
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .map(|b| (b.x + b.width / 2.0, b.y + b.height / 2.0))
        .ok_or_else(|| ScenarioError::TextNotFound(format!("{name} #{nth}")))
}

pub fn render() -> Render {
    let card_checked = Signal::labeled("notifications", false);
    let [terms, described, card] = std::array::from_fn(|_| ControlLabel::new());
    let row = || field(FieldOrientation::Horizontal, false);
    let disabled = || {
        let pair = ControlLabel::new();
        row()
            .child(checkbox().disabled(true).class(move |d| pair.control(d)))
            .child(pair.label(field_label("Enable notifications").disabled(true)))
    };
    page(
        "Checkbox",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(32.0)
            .child(demo(
                "CheckboxDemo.vue",
                field_group()
                    .max_width(384.0)
                    .child(
                        row()
                            .child(checkbox().class(move |d| terms.control(d)))
                            .child(terms.label(label("Accept terms and conditions"))),
                    )
                    .child(
                        row()
                            .child(checkbox().default_checked(true).class(move |d| described.control(d)))
                            .child(
                                field_content()
                                    .child(described.label(field_label("Accept terms and conditions")))
                                    .child(field_description("By clicking this checkbox, you agree to the terms.")),
                            ),
                    )
                    .child(disabled())
                    .child(
                        card.label(field_label_card(
                            row()
                                .child(checkbox().model(card_checked).class(move |d| card.control(d)))
                                .child(field_content().child(field_title("Enable notifications")).child(
                                    field_description("You can enable or disable notifications at any time."),
                                )),
                            move || card_checked.get(),
                        ))
                        .named("checkbox-card"),
                    ),
            ))
            .child(demo(
                "CheckboxDisabled.vue",
                field_group().width(224.0).margin_x(Length::Auto).child(disabled()),
            )),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    let (x, y) = spot(s, "checkbox", 0)?;
    s.click(x, y);
    s.frame("clicked first")?;
    s.click_text("Accept terms and conditions")?;
    s.frame("label click unchecks")?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.frame("tab focus")?;
    s.press(NamedKey::Space, Modifiers::default());
    s.frame("space checks")?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.frame("tab to checked")?;
    let (x, y) = spot(s, "checkbox", 2)?;
    s.click(x, y);
    s.frame("disabled ignores click")?;
    let (x, y) = spot(s, "checkbox-card", 0)?;
    s.click(x, y);
    s.frame("card click checks")?;
    Ok(())
}
