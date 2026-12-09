//! Gallery for password decrypt.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{PasswordDecryptProps, password_decrypt};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("password-decrypt")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Password decrypt",
            "",
            [example(
                "Password decrypt",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        password_decrypt(
                            PasswordDecryptProps::default()
                                .label("Create password".into())
                                .default_value("Example!Sample7".into()),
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
    crate::gallery::click_named(s, "password-decrypt-toggle")?;
    s.frame("revealed")?;
    crate::gallery::click_named(s, "password-decrypt-toggle")?;
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
