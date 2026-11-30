use gui::prelude::*;
use gui::{TextField, div, text};
use shadcn::{ButtonSize, ButtonVariant, button, input, label};

use crate::{Render, demo, page};

pub fn render() -> Render {
    let email = TextField::new("");
    let password = TextField::new("");
    Box::new(move || {
        page(
            "Card",
            demo(
                "CardDemo.vue",
                shadcn::card(|card| {
                    card.width(pct(100.0))
                        .max_width(384.0)
                        .header(|header| {
                            header
                                .title("Login to your account")
                                .description("Enter your email below to login to your account")
                                .action(|action| {
                                    action.child(button(ButtonVariant::Link, ButtonSize::Default).child("Sign Up"))
                                })
                        })
                        .content(|content| {
                            content.child(
                                div()
                                    .display(Display::Grid)
                                    .width(pct(100.0))
                                    .align_items(Align::Center)
                                    .gap(16.0)
                                    .child(
                                        gui::column(|lay| {
                                            lay.hug(label("Email"));
                                            lay.hug(input().field(email).placeholder("m@example.com"));
                                        })
                                        .gap(6.0),
                                    )
                                    .child(
                                        div()
                                            .display(Display::Flex)
                                            .flex_direction(FlexDirection::Column)
                                            .gap(6.0)
                                            .child(
                                                div()
                                                    .display(Display::Flex)
                                                    .align_items(Align::Center)
                                                    .child(label("Password"))
                                                    .child(
                                                        text("Forgot your password?")
                                                            .margin_left(Length::Auto)
                                                            .text_size(14.0)
                                                            .line_height(20.0)
                                                            .underline(true),
                                                    ),
                                            )
                                            .child(input().field(password)),
                                    ),
                            )
                        })
                        .footer(|footer| {
                            footer
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(8.0)
                                .child(
                                    button(ButtonVariant::Default, ButtonSize::Default)
                                        .width(pct(100.0))
                                        .child("Login"),
                                )
                                .child(
                                    button(ButtonVariant::Outline, ButtonSize::Default)
                                        .width(pct(100.0))
                                        .child("Login with Google"),
                                )
                        })
                }),
            ),
        )
    })
}

pub fn script(s: &mut crate::Shot) -> Result<(), gui::ScenarioError> {
    crate::still(s)
}
