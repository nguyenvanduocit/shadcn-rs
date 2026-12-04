//! Product card: three shopping results, the same card as list rows, and every state.

use gui::prelude::*;
use gui::{Color, Element, Scenario, ScenarioError, div};

use crate::gallery::content::picture;
use crate::gallery::{click_named, example, page_frame};
use crate::generative_ui::{
    CartState, ProductCardProps, ProductLayout, ProductOption, ProductStock, ProductVariant, product_card,
};

/// A suede brogue on sale, with a colour and a size to choose.
#[must_use]
pub fn brogue() -> ProductCardProps {
    ProductCardProps::new("Harlow suede brogue, Goodyear welted", 140.0)
        .sale_price(Some(112.0))
        .merchant(Some("Fieldhouse Shoemakers".to_owned()))
        .href(Some("https://example.com/harlow".to_owned()))
        .image(picture(288, 216, [92, 160, 140], [40, 72, 64]))
        .image_alt(Some("A moss suede brogue".to_owned()))
        .badge(Some("Best match".to_owned()))
        .rating(Some(4.6))
        .review_count(Some(2140))
        .variants(vec![
            ProductVariant::new(
                "Color",
                vec![
                    ProductOption::new("moss", "Moss").swatch(Some(Color::hex(0x3f_8f_78))),
                    ProductOption::new("tan", "Tan").swatch(Some(Color::hex(0x8a_5a_3c))),
                    ProductOption::new("slate", "Slate")
                        .swatch(Some(Color::hex(0x3a_3f_48)))
                        .available(false),
                ],
            ),
            ProductVariant::new(
                "Size",
                ["40", "41", "42", "43", "44"]
                    .iter()
                    .map(|s| ProductOption::new(*s, *s).available(*s != "40"))
                    .collect(),
            ),
        ])
        .default_selection([("Color".to_owned(), "moss".to_owned())].into_iter().collect())
        .stock(Some(ProductStock::InStock))
        .shipping(Some("Free delivery Thu, Oct 29".to_owned()))
        .comparable(true)
        .default_compared(true)
        .on_open_url(|_| {})
        .on_add_to_cart(|_, reply| reply.done(None))
}

fn jacket() -> ProductCardProps {
    ProductCardProps::new("Ridgeway leather biker jacket", 129.0)
        .merchant(Some("Northbank Outfitters".to_owned()))
        .image(picture(288, 216, [200, 200, 196], [36, 36, 38]))
        .rating(Some(4.3))
        .review_count(Some(486))
        .variants(vec![ProductVariant::new(
            "Size",
            ["XS", "S", "M", "L", "XL"]
                .iter()
                .map(|s| ProductOption::new(*s, *s).available(*s != "XL"))
                .collect(),
        )])
        .default_selection([("Size".to_owned(), "M".to_owned())].into_iter().collect())
        .stock(Some(ProductStock::LowStock))
        .stock_count(Some(3))
        .shipping(Some("Arrives Mon, Nov 2".to_owned()))
        .comparable(true)
        .on_add_to_cart(|_, reply| reply.done(None))
}

fn daypack() -> ProductCardProps {
    ProductCardProps::new("Daypack 22 L, recycled ripstop", 165.0)
        .currency("EUR".to_owned())
        .merchant(Some("Alto Outdoor Supply".to_owned()))
        .image(picture(288, 216, [200, 210, 220], [34, 44, 70]))
        .rating(Some(4.8))
        .review_count(Some(12_890))
        .stock(Some(ProductStock::Preorder))
        .shipping(Some("Ships Dec 2".to_owned()))
        .comparable(true)
        .on_add_to_cart(|_, reply| reply.done(None))
}

fn grid() -> gui::Div {
    div()
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Stretch)
        .gap(16.0)
}

fn column() -> gui::Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Product card",
        "A shopping result: price and sale price, a rating, variants that are radio groups, stock, compare and an Add to cart that confirms.",
        [
            example(
                "Shopping results",
                grid()
                    .child(product_card(brogue()))
                    .child(product_card(jacket()))
                    .child(product_card(daypack())),
            ),
            example(
                "List rows",
                column()
                    .child(product_card(jacket().layout(ProductLayout::List)))
                    .child(product_card(daypack().layout(ProductLayout::List))),
            ),
            example(
                "States",
                grid()
                    .child(product_card(ProductCardProps::default().loading(true)))
                    .child(product_card(jacket().cart_state(Some(CartState::Adding))))
                    .child(product_card(daypack().cart_state(Some(CartState::Added))))
                    .child(product_card(
                        ProductCardProps::new("Trail runner", 95.0)
                            .error(Some("The store's catalogue did not answer. Try again in a minute.".to_owned()))
                            .on_retry(|| {}),
                    ))
                    .child(product_card(ProductCardProps::default().empty(Some(
                        "No waterproof trail runners under \u{20ac}80 in size 44. Raise the budget or try 43.5."
                            .to_owned(),
                    ))))
                    .child(product_card(
                        ProductCardProps::new(
                            "Merino wool crew-neck sweater, relaxed fit, garment dyed in small batches in Portugal",
                            89.0,
                        )
                        .merchant(Some("A very long merchant name for the wool and knitwear shop".to_owned()))
                        .stock(Some(ProductStock::OutOfStock)),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Chooses a size, then adds to the cart.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.click_text("42")?;
    s.settle()?;
    s.frame("size")?;
    click_named(s, "product-card-add")?;
    s.frame("added")?;
    Ok(())
}
