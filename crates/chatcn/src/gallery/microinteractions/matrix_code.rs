//! Gallery for matrix code.
use crate::gallery::{example, page_frame};
use crate::microinteractions::MicrointeractionContent;
use crate::microinteractions::{MatrixCodeProps, matrix_code};
use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("matrix-code")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Matrix code",
            "",
            [example(
                "Matrix code",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        matrix_code(
                            MatrixCodeProps::default()
                                .hint(Some(MicrointeractionContent::new(gui::text(
                                    "Enter the six-digit sample code.",
                                ))))
                                .verify(|request| {
                                    let valid = request.code() == "246810";
                                    request.finish(valid);
                                }),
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
    crate::gallery::click_named(s, "matrix-code-input")?;
    s.type_text("246810");
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
