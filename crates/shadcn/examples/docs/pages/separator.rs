use gui::prelude::*;
use gui::text;
use shadcn::{Orientation, separator, use_theme};

use crate::{Render, Shot, demo, page};

pub fn render() -> Render {
    let t = use_theme();
    page(
        "Separator",
        demo(
            "SeparatorDemo.vue",
            gui::column(|lay| {
                lay.hug(
                    gui::column(|lay| {
                        lay.hug(
                            text("shadcn/ui")
                                .text_size(14.0)
                                .line_height(20.0)
                                .font_weight(500)
                                .line_height(LineHeight::Relative(1.0)),
                        );
                        lay.hug(
                            text("The Foundation for your Design System")
                                .text_size(14.0)
                                .line_height(20.0)
                                .text_color(move || t.color(shadcn::theme::ColorRole::MutedForeground)),
                        );
                    })
                    .gap(6.0),
                );
                lay.hug(separator(Orientation::Horizontal));
                lay.hug("A set of beautifully designed components that you can customize, extend, and build on.");
            })
            .max_width(384.0)
            .text_size(14.0)
            .line_height(20.0)
            .gap(16.0),
        ),
    )
}

pub fn script(s: &mut Shot) -> Result<(), gui::ScenarioError> {
    crate::still(s)
}
