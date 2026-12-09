//! Gallery for hold delete.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{HoldDeleteProps, hold_delete};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("hold-delete")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Hold delete",
            "",
            [example(
                "Hold delete",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let done = gui::Signal::new(false);
                        hold_delete(move || {
                            HoldDeleteProps::default()
                                .label("Delete project".into())
                                .hold_ms(850)
                                .done(done.get())
                                .on_confirm(move || done.set(true))
                        })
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
    s.hold(gui::NamedKey::Space, 70);
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
