//! Gallery for route draw.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{RouteDrawProps, RouteStop, route_draw};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("route-draw")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Route draw",
            "",
            [example(
                "Route draw",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let active = gui::Signal::new(false);
                        column()
                            .child(button(
                                "route-draw-demo",
                                || "Plan the route".into(),
                                move || active.update(|value| *value = !*value),
                            ))
                            .child(route_draw(move || {
                                RouteDrawProps::default()
                                    .stops(vec![
                                        RouteStop::new("office", "Office", 10.0, 43.0),
                                        RouteStop::new("coffee", "Coffee", 32.0, 21.0),
                                        RouteStop::new("station", "Station", 55.0, 36.0),
                                        RouteStop::new("airport", "Airport", 82.0, 14.0),
                                    ])
                                    .planned(active.get())
                                    .eta(24.0)
                                    .distance(8.2)
                            }))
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
    crate::gallery::click_named(s, "route-draw-demo")?;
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
