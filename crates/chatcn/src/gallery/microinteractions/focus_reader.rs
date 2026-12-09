//! Gallery for focus reader.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{FocusReaderProps, focus_reader};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(||{
        let stream=crate::ChatcnStream::play(crate::script().assistant().tool_call("focus-reader").output(crate::Json::Null).build());
        page_frame("Focus reader","",[
            example("Focus reader",show(move ||!stream.parts().is_empty(),||{

                focus_reader(FocusReaderProps::default().text(
    "The refresh fails if the token is read before the cookie write. The race only shows on cold starts. Move the read below the awaited write. Add a regression test.".into()
).sentence_ms(Some(1200)))
            }))
        ])
    }).into_element()
}
/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.press(gui::NamedKey::ArrowDown, gui::Modifiers::default());
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
