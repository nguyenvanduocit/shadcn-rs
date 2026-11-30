use gui::prelude::*;
use gui::text;
use shadcn::{Orientation, separator, use_theme};

use crate::{Render, Shot, demo, page};

pub fn render() -> Render {
    Box::new(|| {
        let t = use_theme();
        page(
            "Separator",
            demo(
                "SeparatorDemo.vue",
                gui::column(|lay| {
                    lay.hug(
                        gui::column(|lay| {
                            lay.hug(
                                text("Radix Primitives")
                                    .text_size(14.0)
                                    .line_height(20.0)
                                    .font_weight(500)
                                    .line_height(LineHeight::Relative(1.0)),
                            );
                            lay.hug(
                                text("An open-source UI component library.")
                                    .text_size(14.0)
                                    .line_height(20.0)
                                    .text_color(move || t.color(shadcn::theme::ColorRole::MutedForeground)),
                            );
                        })
                        .gap(4.0),
                    );
                    lay.hug(separator(Orientation::Horizontal).margin_y(16.0));
                    lay.hug(
                        gui::row(|lay| {
                            lay.hug("Blog");
                            lay.hug(separator(Orientation::Vertical));
                            lay.hug("Docs");
                            lay.hug(separator(Orientation::Vertical));
                            lay.hug("Source");
                        })
                        .height(20.0)
                        .align_items(Align::Center)
                        .gap(16.0)
                        .text_size(14.0)
                        .line_height(20.0),
                    );
                }),
            ),
        )
    })
}

pub fn script(s: &mut Shot) -> Result<(), gui::ScenarioError> {
    crate::still(s)
}
