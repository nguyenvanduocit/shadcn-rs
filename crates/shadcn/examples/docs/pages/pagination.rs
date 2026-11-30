use gui::prelude::*;
use gui::{Model, ScenarioError, Signal, div, text};
use shadcn::{PaginationOptions, pagination};

use crate::{Render, Shot, demo, page, section};

pub fn render() -> Render {
    // The demo: 30 items, 10 a page, opening on page 2; the page below it reads it.
    let shown = Signal::labeled("pagination page", 2_usize);
    Box::new(move || {
        page(
            "Pagination",
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(32.0)
                .child(demo(
                    "PaginationDemo.vue",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(24.0)
                        .child(pagination(
                            Model::bind(shown),
                            PaginationOptions {
                                total: 30,
                                items_per_page: 10,
                                siblings: 1,
                                ..Default::default()
                            },
                            |p| {
                                p.previous();
                                p.pages();
                                p.ellipsis();
                                p.next();
                            },
                        )),
                ))
                .child(section(
                    "20 pages, edges shown",
                    pagination(
                        gui::Bind::default_value(10),
                        PaginationOptions {
                            total: 200,
                            items_per_page: 10,
                            siblings: 1,
                            show_edges: true,
                            ..Default::default()
                        },
                        |p| {
                            p.first();
                            p.previous();
                            p.pages();
                            p.next();
                            p.last();
                        },
                    ),
                ))
                .child(
                    text(format!("Page {} of 3", shown.get()))
                        .text_size(14.0)
                        .line_height(20.0),
                ),
        )
    })
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    let (x, y) = s.locate("Next")?;
    s.hover(x, y);
    s.frame("hover next")?;
    s.click_text("3")?;
    s.frame("page 3 next disabled")?;
    s.click_text("1")?;
    s.frame("page 1 previous disabled")?;
    s.click_text("Last")?;
    s.frame("last of 20")?;
    s.click_text("First")?;
    s.frame("first of 20")?;
    Ok(())
}
