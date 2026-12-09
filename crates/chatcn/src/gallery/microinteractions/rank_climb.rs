//! Gallery for rank climb.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{RankClimbProps, RankClimbRow, rank_climb};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("rank-climb")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Rank climb",
            "",
            [example(
                "Rank climb",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let active = gui::Signal::new(false);
                        column()
                            .child(button(
                                "rank-climb-demo",
                                || "Update scores".into(),
                                move || active.update(|value| *value = !*value),
                            ))
                            .child(rank_climb(move || {
                                RankClimbProps::default().unit("%".into()).rows(vec![
                                    RankClimbRow::new("alt", "Altair", if active.get() { 86.3 } else { 81.2 }),
                                    RankClimbRow::new("bor", "Boreal", 85.9),
                                    RankClimbRow::new("cyg", "Cygnus", 79.4),
                                ])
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
    crate::gallery::click_named(s, "rank-climb-demo")?;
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
