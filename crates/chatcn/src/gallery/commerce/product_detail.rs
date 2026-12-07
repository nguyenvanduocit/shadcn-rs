//! Product detail: the agent's pick checked against what was asked, and the states.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::commerce::{FitItem, ProductDetailLayout, ProductDetailProps, ProductPhoto, StockLevel, product_detail};
use crate::gallery::content::picture;
use crate::gallery::{click_named, example, page_frame};

/// The daypack the agent picked.
#[must_use]
pub fn daypack() -> ProductDetailProps {
    let photos = [[200, 210, 220], [120, 130, 150], [90, 100, 120]]
        .into_iter()
        .filter_map(|top| picture(224, 224, top, [30, 36, 52]))
        .map(ProductPhoto::new)
        .collect();
    ProductDetailProps::new("Tarn 22 L daypack", 138.0)
        .merchant(Some("Northfold Supply".to_owned()))
        .merchant_verified(true)
        .images(photos)
        .rating(Some(4.7))
        .review_count(Some(1284))
        .stock(Some(StockLevel::InStock))
        .delivery(Some("Arrives Sat 8 Nov".to_owned()))
        .returns(Some("Free returns for 30 days".to_owned()))
        .summary(Some(
            "Recycled 600D shell with a taped base, padded sleeve for a 16 in laptop, 840 g.".to_owned(),
        ))
        .matches(vec![
            FitItem::new("Under $150", true),
            FitItem::new("Waterproof", true),
            FitItem::new("Fits a 16 in laptop", true),
            FitItem::new("Before Friday", false),
        ])
        .href(Some("https://northfold.example/tarn".to_owned()))
        .bought_note(Some(
            "Order NF-20481 placed. Confirmation sent to your email.".to_owned(),
        ))
        .on_open_url(|_| {})
        .on_buy(|reply| reply.done(None))
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Product detail",
        "One product in a message: photos, price, stock and delivery, how it fits what was asked, and one Buy button.",
        [
            example("Product detail", product_detail(daypack())),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .child(product_detail(
                        daypack()
                            .layout(ProductDetailLayout::Compact)
                            .sale_price(Some(118.0))
                            .images(Vec::new()),
                    ))
                    .child(product_detail(
                        ProductDetailProps::new(
                            "Cairn 30 L roll-top pack with a removable hip belt and side pockets",
                            164.0,
                        )
                        .stock(Some(StockLevel::OutOfStock)),
                    ))
                    .child(product_detail(daypack().on_buy(|reply| {
                        reply.failed("Your card was declined. Nothing was charged.")
                    })))
                    .child(product_detail(ProductDetailProps::default().loading(true)))
                    .child(product_detail(
                        ProductDetailProps::default()
                            .error(Some("The store did not answer.".to_owned()))
                            .on_retry(|| {}),
                    ))
                    .child(product_detail(daypack().stock(Some(StockLevel::Preorder)))),
            ),
        ],
    )
    .into_element()
}

/// Buys the daypack.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "product-detail-buy")?;
    s.frame("bought")?;
    Ok(())
}
