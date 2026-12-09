//! Gallery for file to context.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{FileToContextProps, file_to_context};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("file-to-context")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "File to context",
            "",
            [example(
                "File to context",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        file_to_context(FileToContextProps::default().files(vec![
                            "src/auth/refresh.ts".into(),
                            "src/auth/session.ts".into(),
                            "README.md".into(),
                        ]))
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
    crate::gallery::click_named(s, "file-to-context-file")?;
    s.wait(Duration::from_millis(190));
    s.frame("active")?;
    s.wait(Duration::from_millis(1370));
    s.frame("settled")?;
    crate::gallery::click_named(s, "file-to-context-remove")?;
    s.frame("removed")?;
    Ok(())
}
