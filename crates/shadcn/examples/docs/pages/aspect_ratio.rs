use gui::prelude::*;
use gui::{ScenarioError, image};
use shadcn::{aspect_ratio, use_theme};

use crate::{Render, Shot, demo, page, photo};

pub fn render() -> Render {
    let source = photo("react-aspect-ratio");
    let t = use_theme();
    page(
        "Aspect Ratio",
        demo(
            "AspectRatioDemo.vue",
            gui::div().width(pct(100.0)).max_width(384.0).child(
                aspect_ratio(
                    16.0 / 9.0,
                    source.map(|s| {
                        image(s)
                            .size(pct(100.0))
                            .radius(10.0)
                            // React applies grayscale in both schemes.
                            .filters(move || {
                                if t.scheme() == shadcn::Scheme::Dark {
                                    gui::style::Filters::from([Filter::Brightness(0.2), Filter::Grayscale(1.0)])
                                } else {
                                    gui::style::Filters::from([Filter::Grayscale(1.0)])
                                }
                            })
                    }),
                )
                .background(move || t.color(shadcn::theme::ColorRole::Muted))
                .radius(10.0),
            ),
        ),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    crate::still(s)
}
