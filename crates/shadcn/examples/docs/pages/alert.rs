use gui::prelude::*;
use gui::{Icon, ScenarioError, div};
use shadcn::AlertVariant;

use crate::{Render, Shot, demo, page, section};

pub fn render() -> Render {
    let destructive = AlertVariant::Destructive;
    page(
        "Alert",
        gui::column(|lay| {
            lay.hug(demo(
                "AlertDemo.vue",
                div()
                    .display(Display::Grid)
                    .width(pct(100.0))
                    .max_width(448.0)
                    .align_items(Align::Start)
                    .gap(16.0)
                    .child(shadcn::alert(AlertVariant::Default, Some(Icon::CircleCheck), |alert| {
                        alert.title("Payment successful").description(|description| {
                            description.child("Your payment of $29.99 has been processed. A receipt has been sent to your email address.")
                        })
                    }))
                    .child(shadcn::alert(AlertVariant::Default, Some(Icon::Info), |alert| {
                        alert.title("New feature available").description(|description| {
                            description.child("We've added dark mode support. You can enable it in your account settings.")
                        })
                    })),
            ));
            lay.hug(demo(
                "AlertDestructive.vue",
                shadcn::alert(destructive, Some(Icon::CircleAlert), |alert| {
                    alert.title("Payment failed").description(|description| {
                        description.child("Your payment could not be processed. Please check your payment method and try again.")
                    })
                })
                .max_width(448.0),
            ));
            lay.hug(section(
                "Without an icon",
                div()
                    .width(576.0)
                    .child(shadcn::alert(AlertVariant::Default, None, |alert| {
                        alert.title("Heads up!").description(|description| {
                            description.child("An alert with no icon keeps its text in the second column.")
                        })
                    })),
            ));
        })
        .gap(32.0),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    crate::still(s)
}
