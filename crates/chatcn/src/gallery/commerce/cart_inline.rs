//! Cart inline: a cart heading toward free delivery, and the states.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::commerce::{CartInlineProps, CartLine, cart_inline};
use crate::gallery::content::picture;
use crate::gallery::{click_named, example, page_frame};

/// Three lines.
#[must_use]
pub fn lines() -> Vec<CartLine> {
    vec![
        CartLine::new("tarn", "Tarn 22 L daypack", 138.0, 1)
            .detail(Some("Navy".to_owned()))
            .image(picture(40, 40, [200, 210, 220], [30, 36, 52])),
        CartLine::new("flask", "Steel flask 750 ml", 24.0, 2).max(Some(4)),
        CartLine::new("socks", "Merino hiking socks", 22.0, 3).detail(Some("M".to_owned())),
    ]
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Cart inline",
        "A cart in a message: steppers, Undo, a rolling subtotal and the way to free delivery.",
        [
            example(
                "Cart inline",
                cart_inline(
                    CartInlineProps::new(lines())
                        .shipping(Some(7.5))
                        .free_shipping_at(Some(400.0))
                        .on_checkout(|_, reply| reply.done(None)),
                ),
            ),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(16.0)
                    .child(cart_inline(
                        CartInlineProps::new(
                            lines()
                                .into_iter()
                                .map(|l| {
                                    if l.id == "flask" {
                                        l.issue(Some("Only 3 left".to_owned()))
                                    } else {
                                        l
                                    }
                                })
                                .chain([CartLine::new("tent", "Two person tent", 260.0, 1)])
                                .collect(),
                        )
                        .free_shipping_at(Some(400.0))
                        .on_checkout(|_, reply| reply.failed("Payment declined. Nothing was charged.")),
                    ))
                    .child(cart_inline(CartInlineProps::default().on_checkout(|_, _| {})))
                    .child(cart_inline(CartInlineProps::default().loading(true)))
                    .child(cart_inline(CartInlineProps::new(lines()).disabled(true))),
            ),
        ],
    )
    .into_element()
}

/// Adds a flask, then checks out.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "cart-inline-checkout")?;
    s.frame("checked-out")?;
    Ok(())
}
