//! Gallery for ink range.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{InkRangeProps, InkRangeValue, ink_range};
use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use shadcn::CalendarDate;
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("ink-range")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Ink range",
            "",
            [example(
                "Ink range",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        ink_range(
                            InkRangeProps::default()
                                .month(CalendarDate::new(2026, 11, 1))
                                .min_day(14)
                                .default_value(InkRangeValue::between(16, 23)),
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
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
