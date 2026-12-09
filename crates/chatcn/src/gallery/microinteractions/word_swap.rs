//! Gallery for word swap.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{WordSwapProps, WordSwapState, word_swap};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("word-swap")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Word swap",
            "",
            [example(
                "Word swap",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let state = gui::Signal::new(WordSwapState::Pending);
                        word_swap(move || {
                            WordSwapProps::default()
                                .text("We hope to ship next week, if all goes well.".into())
                                .suggestion("We will ship Tuesday.".into())
                                .state(state.get())
                                .on_accept(move || state.set(WordSwapState::Accepted))
                                .on_reject(move || state.set(WordSwapState::Rejected))
                        })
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
    crate::gallery::click_named(s, "word-swap-accept")?;
    s.wait(Duration::from_millis(190));
    s.frame("active")?;
    s.wait(Duration::from_millis(1370));
    s.frame("settled")?;

    Ok(())
}
