//! Gallery for acting tab bar.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{ActingTabBarProps, acting_tab_bar};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("acting-tab-bar")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Acting tab bar",
            "",
            [example(
                "Acting tab bar",
                show(
                    move || !stream.parts().is_empty(),
                    || acting_tab_bar(ActingTabBarProps::default().inbox_badge(true)),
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
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default());
    s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default());
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
