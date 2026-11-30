use gui::prelude::*;
use gui::{Bind, Modifiers, NamedKey, ScenarioError, TextField, div};
use shadcn::{
    ButtonSize, ButtonVariant, button, card, card_content, card_description, card_footer, card_header, card_title,
    input, label, tabs,
};

use crate::{Render, Shot, demo, page};

fn field(name: &str, field: &TextField) -> gui::Div {
    div()
        .display(Display::Grid)
        .gap(12.0)
        .child(label(name))
        .child(input().field(*field))
}

pub fn render() -> Render {
    let name = TextField::new("Pedro Duarte");
    let username = TextField::new("@peduarte");
    let current = TextField::new("");
    let new = TextField::new("");
    Box::new(move || {
        page(
            "Tabs",
            demo(
                "TabsDemo.vue",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .width(pct(100.0))
                    .max_width(384.0)
                    .gap(24.0)
                    .child(tabs(Bind::default_value("account".to_owned()), move |cx| {
                        [
                            cx.list(|l| {
                                [
                                    l.trigger("account").child("Account"),
                                    l.trigger("password").child("Password"),
                                ]
                            })
                            .into_element(),
                            cx.content("account")
                                .child(
                                    card()
                                        .child(card_header().child(card_title("Account")).child(card_description(
                                            "Make changes to your account here. Click save when you're done.",
                                        )))
                                        .child(
                                            card_content()
                                                .display(Display::Grid)
                                                .gap(24.0)
                                                .child(field("Name", &name))
                                                .child(field("Username", &username)),
                                        )
                                        .child(card_footer().child(
                                            button(ButtonVariant::Default, ButtonSize::Default).child("Save changes"),
                                        )),
                                )
                                .into_element(),
                            cx.content("password")
                                .child(
                                    card()
                                        .child(card_header().child(card_title("Password")).child(card_description(
                                            "Change your password here. After saving, you'll be logged out.",
                                        )))
                                        .child(
                                            card_content()
                                                .display(Display::Grid)
                                                .gap(24.0)
                                                .child(field("Current password", &current))
                                                .child(field("New password", &new)),
                                        )
                                        .child(card_footer().child(
                                            button(ButtonVariant::Default, ButtonSize::Default).child("Save password"),
                                        )),
                                )
                                .into_element(),
                        ]
                    })),
            ),
        )
    })
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("account")?;
    s.click_text("Password")?;
    s.frame("clicked password")?;
    s.press(NamedKey::ArrowRight, Modifiers::default());
    s.frame("arrow right wraps to account")?;
    s.press(NamedKey::End, Modifiers::default());
    s.frame("end selects password")?;
    Ok(())
}
