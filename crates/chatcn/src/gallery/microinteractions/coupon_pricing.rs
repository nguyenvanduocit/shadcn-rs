//! Gallery for coupon pricing.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{CouponBilled, CouponOffer, CouponPrice, CouponPricingProps, coupon_pricing};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("coupon-pricing")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Coupon pricing",
            "",
            [example(
                "Coupon pricing",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        coupon_pricing(
                            CouponPricingProps::default()
                                .tagline("Build with your agents".into())
                                .price(CouponPrice {
                                    monthly: 42,
                                    yearly: 35,
                                })
                                .billed(CouponBilled {
                                    monthly: "Billed monthly".into(),
                                    yearly: "$420 billed yearly".into(),
                                })
                                .coupon(Some(CouponOffer {
                                    title: "2 months free".into(),
                                    detail: Some("Save $84".into()),
                                }))
                                .features(vec!["Unlimited agent runs".into(), "Priority support".into()])
                                .cta("Start trial".into())
                                .on_cta(|| {}),
                        )
                    },
                ),
            )],
        )
    })
    .into_element()
}
/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "coupon-pricing-yearly")?;
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
