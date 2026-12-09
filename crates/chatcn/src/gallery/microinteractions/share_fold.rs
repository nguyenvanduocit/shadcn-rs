//! Gallery for share fold.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{ShareFoldProps, share_fold};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Build the live example and alternate states.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("share-fold")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Share fold",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let link = gui::Signal::new(None::<String>);
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(12.0)
                                .child(share_fold(move || {
                                    ShareFoldProps::default()
                                        .title("Research recap".into())
                                        .excerpt("A short summary and the next steps.".into())
                                        .url(link.get())
                                        .on_share(move || link.set(Some("https://example.org/notes".into())))
                                        .on_reset(move || link.set(None))
                                }))
                        },
                    ),
                ),
                example(
                    "Link ready",
                    share_fold(ShareFoldProps::default().url(Some("https://example.org/notes".into()))),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Record the initial and settled interaction.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "share-fold-share")?;
    s.wait(Duration::from_millis(140));
    s.frame("in motion")?;
    s.wait(Duration::from_millis(710));
    s.frame("settled")?;
    Ok(())
}
