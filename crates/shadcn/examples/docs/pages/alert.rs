use gui::prelude::*;
use gui::{Icon, ScenarioError, Track, div, text};
use shadcn::AlertVariant;

use crate::{Render, Shot, demo, page, section};

pub fn render() -> Render {
    Box::new(|| {
        let destructive = AlertVariant::Destructive;
        page(
            "Alert",
            gui::column(|lay| {
                lay.hug(demo(
                    "AlertDemo.vue",
                    div()
                        .display(Display::Grid)
                        .width(pct(100.0))
                        .max_width(576.0)
                        .align_items(Align::Start)
                        .gap(16.0)
                        .child(shadcn::alert(AlertVariant::Default, Some(Icon::CircleCheck), |alert| {
                            alert
                                .title("Success! Your changes have been saved")
                                .description(|description| {
                                    description.child("This is an alert with icon, title and description.")
                                })
                        }))
                        .child(shadcn::alert(AlertVariant::Default, Some(Icon::Popcorn), |alert| {
                            alert.title("This Alert has a title and an icon. No description.")
                        }))
                        .child(shadcn::alert(destructive, Some(Icon::CircleAlert), |alert| {
                            alert
                                .title("Unable to process your payment.")
                                .description(|description| {
                                    description
                                        .child(
                                            text("Please verify your billing information and try again.")
                                                .line_height(LineHeight::Relative(1.625)),
                                        )
                                        .child(
                                            div()
                                                .margin_top(8.0)
                                                .display(Display::Flex)
                                                .flex_direction(FlexDirection::Column)
                                                .gap(4.0)
                                                .children(
                                                    [
                                                        "Check your card details",
                                                        "Ensure sufficient funds",
                                                        "Verify billing address",
                                                    ]
                                                    .map(|item| {
                                                        // `list-inside list-disc`: Chrome sets the text 19.5px
                                                        // after the marker's left edge (measured on its render).
                                                        div()
                                                            .display(Display::Grid)
                                                            .grid_columns(vec![Track::Px(19.5), Track::Fr(1.0)])
                                                            .child("•")
                                                            .child(item)
                                                    }),
                                                ),
                                        )
                                })
                        })),
                ));
                lay.hug(demo(
                    "AlertDestructive.vue",
                    shadcn::alert(destructive, Some(Icon::CircleAlert), |alert| {
                        alert.title("Error").description(|description| {
                            description.child("Your session has expired. Please log in again.")
                        })
                    }),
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
    })
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    crate::still(s)
}
