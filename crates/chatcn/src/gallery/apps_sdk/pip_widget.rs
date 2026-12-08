//! PiP widget gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget and an alternate state.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "PiP widget",
            "Move the corner window or minimize its retained timer.",
            [
                example(
                    "Interactive widget",
                    gui::div()
                        .height(280.0)
                        .child(pip_widget(
                            PipWidgetProps::default()
                                .strategy(WidgetStrategy::Absolute)
                                .width(275.0)
                                .summary("Timer paused".to_owned())
                                .content(Some(std::rc::Rc::new(|| {
                                    countdown_widget(CountdownWidgetProps::default().title("Steep tea".to_owned()))
                                }))),
                        ))
                        .into_element(),
                ),
                example(
                    "Alternate state",
                    gui::div()
                        .height(190.0)
                        .child(pip_widget(
                            PipWidgetProps::default()
                                .strategy(WidgetStrategy::Absolute)
                                .minimized(gui::Bind::default_value(true))
                                .summary("Heads-up summary".to_owned()),
                        ))
                        .into_element(),
                ),
            ],
        )
    })
    .into_element()
}
/// Exercise the recorded page and capture its frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "pip-minimize")?;
    s.frame("changed")?;

    Ok(())
}
