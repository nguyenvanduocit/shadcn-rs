use gui::ScenarioError;
use gui::prelude::*;
use shadcn::skeleton;

use crate::{Render, Shot, demo, page, section};

pub fn render() -> Render {
    Box::new(|| {
        page(
            "Skeleton",
            gui::column(|lay| {
                lay.hug(demo(
                    "SkeletonDemo.vue",
                    // `space-x-4` and `space-y-2` space the children as these gaps do.
                    gui::row(|lay| {
                        lay.hug(skeleton().height(48.0).width(48.0).radius(9999.0));
                        lay.hug(
                            gui::column(|lay| {
                                lay.hug(skeleton().height(16.0).width(250.0));
                                lay.hug(skeleton().height(16.0).width(200.0));
                            })
                            .gap(8.0),
                        );
                    })
                    .align_items(Align::Center)
                    .gap(16.0),
                ));
                lay.hug(section(
                    "Cards",
                    gui::row(|lay| {
                        for child in (0..2).map(|_| {
                            shadcn::card(|card| {
                                card.width(240.0)
                                    .header(|header| {
                                        header
                                            .child(
                                                skeleton()
                                                    .grid_column_start(1)
                                                    .height(16.0)
                                                    .width(Length::Fraction(2.0 / 3.0)),
                                            )
                                            .child(
                                                skeleton()
                                                    .grid_column_start(1)
                                                    .height(16.0)
                                                    .width(Length::Fraction(0.5)),
                                            )
                                    })
                                    .content(|content| content.child(skeleton().aspect_ratio(1.0).width(pct(100.0))))
                            })
                        }) {
                            lay.hug(child);
                        }
                    })
                    .gap(16.0)
                    .align_items(Align::Start),
                ));
            })
            .gap(32.0),
        )
    })
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("pulse start, opacity 1")?;
    s.at(1.0);
    s.frame("pulse middle, opacity 0.5")?;
    Ok(())
}
