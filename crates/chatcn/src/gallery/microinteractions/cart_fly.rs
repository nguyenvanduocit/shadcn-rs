//! Gallery for cart fly.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{CartFlyProps, cart_fly, fly_to_cart};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("cart-fly")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Cart fly",
            "",
            [example(
                "Cart fly",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let request = gui::Signal::new(None);
                        let count = gui::Signal::new(0_u32);
                        let revision = gui::Signal::new(0_u64);
                        let bounds = gui::Signal::new(None);
                        column()
                            .child(cart_fly(move || {
                                CartFlyProps::default()
                                    .count(count.get())
                                    .total(24.0 * f64::from(count.get()))
                                    .flight(request.get())
                                    .on_land(move |_| count.update(|x| *x = x.saturating_add(1)))
                            }))
                            .child(
                                button(
                                    "cart-fly-demo",
                                    || "Add stoneware mug · $24".into(),
                                    move || {
                                        if let Some(from) = bounds.get_untracked() {
                                            revision.update(|id| *id = id.wrapping_add(1));
                                            request.set(Some(fly_to_cart(revision.get_untracked(), from, None, None)));
                                        }
                                    },
                                )
                                .on_measured(move |gui::Placed { bounds: b, .. }| bounds.set(Some(*b))),
                            )
                    },
                ),
            )],
        )
    })
    .into_element()
}
/// Capture the interaction at rest and after it has settled.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "cart-fly-demo")?;
    s.wait(Duration::from_millis(190));
    s.frame("active")?;
    s.wait(Duration::from_millis(1370));
    s.frame("settled")?;

    Ok(())
}
fn column() -> gui::Div {
    use gui::prelude::*;
    gui::div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
}

fn button(name: &'static str, label: impl Fn() -> String + 'static, action: impl Fn() + 'static) -> gui::Div {
    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
        .named(name)
        .child(gui::text_bound(label))
        .on_click(move |_| action())
        .into_div()
}
