use gui::prelude::*;
use gui::{Bind, Modifiers, NamedKey, ScenarioError, TextField, div};
use shadcn::{ButtonSize, ButtonVariant, button, input, label, tabs};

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
                        vec![
                            cx.list(|l| vec![l.trigger("account", "Account"), l.trigger("password", "Password")]),
                            cx.content("account")
                                .child(shadcn::card(|card| {
                                    card.header(|header| {
                                        header.title("Account").description(
                                            "Make changes to your account here. Click save when you're done.",
                                        )
                                    })
                                    .content(|content| {
                                        content
                                            .display(Display::Grid)
                                            .gap(24.0)
                                            .child(field("Name", &name))
                                            .child(field("Username", &username))
                                    })
                                    .footer(|footer| {
                                        footer.child(
                                            button(ButtonVariant::Default, ButtonSize::Default).child("Save changes"),
                                        )
                                    })
                                }))
                                .finish(),
                            cx.content("password")
                                .child(shadcn::card(|card| {
                                    card.header(|header| {
                                        header.title("Password").description(
                                            "Change your password here. After saving, you'll be logged out.",
                                        )
                                    })
                                    .content(|content| {
                                        content
                                            .display(Display::Grid)
                                            .gap(24.0)
                                            .child(field("Current password", &current))
                                            .child(field("New password", &new))
                                    })
                                    .footer(|footer| {
                                        footer.child(
                                            button(ButtonVariant::Default, ButtonSize::Default).child("Save password"),
                                        )
                                    })
                                }))
                                .finish(),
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
