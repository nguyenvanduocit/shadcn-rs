use gui::prelude::*;
use gui::{ScenarioError, Signal, div};
use shadcn::{
    ButtonSize, ButtonVariant, FieldOrientation, Orientation, button, button_group, field, field_description,
    field_label, input, input_file, label,
};

use crate::{Render, Shot, demo, page, section};

pub fn render() -> Render {
    let picture = Signal::labeled("picture", None::<String>);
    let api_key = shadcn::ControlLabel::new();
    // `grid w-full max-w-sm items-center gap-1.5`.
    let stack = || {
        div()
            .display(Display::Grid)
            .width(pct(100.0))
            .max_width(384.0)
            .align_items(Align::Center)
            .gap(6.0)
    };
    let vertical = || field(FieldOrientation::Vertical, false);
    page(
        "Input",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(demo(
                "InputDemo.vue",
                vertical()
                    .child(api_key.label(field_label("API Key")))
                    .child(
                        input()
                            .input_type(gui::InputType::Password)
                            .placeholder("sk-...")
                            .map(move |node| api_key.control(node)),
                    )
                    .child(field_description("Your API key is encrypted and stored securely.")),
            ))
            .child(
                div()
                    .display(Display::Grid)
                    .max_width(384.0)
                    .gap(12.0)
                    .child(label("Name"))
                    .child(input().default_value("Nguyễn Văn A")),
            )
            .child(section(
                "shadcn-vue demos",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(demo(
                        "InputDisabled.vue",
                        vertical()
                            .child(field_label("Email").disabled(true))
                            .child(input().placeholder("Email").disabled(true))
                            .child(field_description("This field is currently disabled.")),
                    ))
                    .child(demo(
                        "InputFile.vue",
                        vertical()
                            .child(field_label("Picture"))
                            .child(input_file(picture))
                            .child(field_description("Select a picture to upload.")),
                    ))
                    .child(demo(
                        "InputWithButton.vue",
                        vertical().child(field_label("Search")).child(
                            button_group(
                                Orientation::Horizontal,
                                [
                                    input().placeholder("Type to search...").into_element(),
                                    button(ButtonVariant::Outline, ButtonSize::Default)
                                        .child("Search")
                                        .into_element(),
                                ],
                            )
                            .width(pct(100.0)),
                        ),
                    ))
                    .child(demo(
                        "InputWithLabel.vue",
                        stack().child(label("Email")).child(input().placeholder("Email")),
                    ))
                    .child(demo(
                        "InputWithText.vue",
                        vertical()
                            .child(field_label("Username"))
                            .child(input().placeholder("Enter your username"))
                            .child(field_description("Choose a unique username for your account.")),
                    )),
            )),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    let (x, y) = s.locate("sk-...")?;
    s.click(x, y);
    s.type_text("demo-key");
    s.frame("typed")?;
    Ok(())
}
