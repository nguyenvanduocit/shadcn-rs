//! Product carousel: six gift picks with a compare tray, and the states.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::commerce::{CarouselProduct, ProductCarouselProps, product_carousel};
use crate::gallery::content::picture;
use crate::gallery::{click_named, example, page_frame};

/// Six gift picks.
#[must_use]
pub fn gifts() -> Vec<CarouselProduct> {
    let p = |id: &str, title: &str, price: f64, top: [u8; 3]| {
        CarouselProduct::new(id, title, price)
            .merchant(Some("Lowtide".to_owned()))
            .image(picture(200, 200, top, [30, 30, 40]))
            .rating(Some(4.5))
            .review_count(Some(320))
            .delivery(Some("Arrives Fri".to_owned()))
    };
    vec![
        p("h2", "Halcyon H2 headphones", 249.0, [200, 190, 180]).tag(Some("Best pick".to_owned())),
        p("k1", "Kettle K1, gooseneck", 89.0, [180, 200, 190]).sale_price(Some(74.0)),
        p("c3", "Camera strap, leather", 59.0, [160, 120, 90]),
        p("l4", "Desk lamp, brass", 139.0, [220, 200, 140]).available(false),
        p("b5", "Notebook set", 24.0, [210, 210, 220]),
        p("s6", "Speaker S6", 399.0, [90, 110, 140]),
    ]
}

/// The page.
#[must_use]
pub fn render() -> Element {
    let row = |p: ProductCarouselProps| div().max_width(720.0).child(product_carousel(p));
    page_frame(
        "Product carousel",
        "A snapping row of products with receipt style prices, one tab stop and a compare tray.",
        [
            example(
                "Product carousel",
                row(ProductCarouselProps::new(gifts())
                    .title(Some("Gift ideas under $450".to_owned()))
                    .default_compare(vec!["h2".to_owned()])
                    .on_select(|_| {})
                    .on_compare(|_| {})),
            ),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .child(row(ProductCarouselProps::default().loading(true)))
                    .child(row(ProductCarouselProps::new(gifts())
                        .max_compare(2)
                        .default_compare(vec!["h2".to_owned(), "k1".to_owned()])
                        .on_compare(|_| {})))
                    .child(row(ProductCarouselProps::default()
                        .empty(Some("Nothing under $20 ships before Friday.".to_owned()))))
                    .child(row(ProductCarouselProps::default()
                        .error(Some("Search timed out.".to_owned()))
                        .on_retry(|| {}))),
            ),
        ],
    )
    .into_element()
}

/// Picks a second product and compares.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "product-carousel-clear")?;
    s.frame("cleared")?;
    Ok(())
}
