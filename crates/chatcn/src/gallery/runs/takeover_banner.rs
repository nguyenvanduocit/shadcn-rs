//! Takeover banner: the agent drives, you pause it or take over, then hand back; and every state side by side,
//! the floating pill last.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::gallery::{click_named, example, page_frame};
use crate::runs::{TakeoverBannerProps, TakeoverMode, TakeoverVariant, takeover_banner};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let mode = Signal::new(TakeoverMode::Agent);
        let live = takeover_banner(move || {
            TakeoverBannerProps::new(mode.get())
                .target(Some("linear.app/harbor-goods".to_owned()))
                .on_take_over(move || mode.set(TakeoverMode::User))
                .on_pause(move || mode.set(TakeoverMode::Paused))
                .on_resume(move || mode.set(TakeoverMode::Agent))
                .on_stop(move || mode.set(TakeoverMode::Paused))
                .on_hand_back(move || mode.set(TakeoverMode::Agent))
        });
        let all = |m: TakeoverMode| {
            TakeoverBannerProps::new(m)
                .target(Some("github.com/pellet-grid/web".to_owned()))
                .on_take_over(|| {})
                .on_pause(|| {})
                .on_resume(|| {})
                .on_stop(|| {})
                .on_hand_back(|| {})
        };
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .align_items(Align::Center)
            .gap(12.0)
            .width(672.0)
            .child(div().width(Length::Fraction(1.0)).child(takeover_banner(
                all(TakeoverMode::Agent).agent_name("Release agent".to_owned()),
            )))
            .child(
                div()
                    .width(Length::Fraction(1.0))
                    .child(takeover_banner(all(TakeoverMode::Paused))),
            )
            .child(
                div()
                    .width(Length::Fraction(1.0))
                    .child(takeover_banner(all(TakeoverMode::User))),
            )
            .child(div().width(436.0).child(takeover_banner(
                all(TakeoverMode::Agent).variant(TakeoverVariant::Floating),
            )));
        page_frame(
            "Takeover banner",
            "Who controls the browser: the agent, with Pause, Stop and Take over, or you, with Hand back.",
            [
                example("Take over", div().width(672.0).child(live)),
                example("Every state", states),
            ],
        )
    })
    .into_element()
}

/// The agent drives; pause, resume, take over, hand back.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("agent")?;
    click_named(s, "takeover-pause")?;
    s.frame("paused")?;
    click_named(s, "takeover-take-over")?;
    s.frame("you")?;
    click_named(s, "takeover-hand-back")?;
    s.frame("agent again")?;
    Ok(())
}
