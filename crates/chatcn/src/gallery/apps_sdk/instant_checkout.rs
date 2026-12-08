//! Instant checkout gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget and an alternate state.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "Instant checkout",
            "Confirm an order using a masked payment method.",
            [
                example("Interactive widget", {
                    let state = gui::Signal::new(CheckoutStatus::Ready);
                    instant_checkout(
                        InstantCheckoutProps::default()
                            .merchant("Studio Pantry".to_owned())
                            .lines(vec![CheckoutLine {
                                id: "coffee".to_owned(),
                                title: "Coffee".to_owned(),
                                detail: "250 g".to_owned(),
                                price: 850,
                                quantity: 2,
                                image: None,
                            }])
                            .shipping_options(vec![CheckoutShipping {
                                id: "standard".to_owned(),
                                label: "Standard".to_owned(),
                                eta: "Friday".to_owned(),
                                price: 250,
                            }])
                            .payments(vec![CheckoutPayment {
                                id: "card".to_owned(),
                                label: "Card ending 1148".to_owned(),
                                ..Default::default()
                            }])
                            .tax_basis_points(2000)
                            .status(move || state.get())
                            .on_confirm(move |_| state.set(CheckoutStatus::Done))
                            .order_number("1002".to_owned()),
                    )
                }),
                example(
                    "Alternate state",
                    instant_checkout(InstantCheckoutProps::default().status(CheckoutStatus::Empty)),
                ),
            ],
        )
    })
    .into_element()
}
/// Exercise the recorded page and capture its frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "checkout-pay")?;
    s.frame("changed")?;

    Ok(())
}
