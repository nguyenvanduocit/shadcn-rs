//! Gallery for page flip reader.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{PageFlipReaderPage, PageFlipReaderProps, page_flip_reader};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Show the response in its native states.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("page-flip-reader")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Page flip reader",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let read = gui::Signal::new(0_usize);
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(10.0)
                            .child(page_flip_reader(move || {
                                PageFlipReaderProps::default()
                                    .pages(vec![
                                        PageFlipReaderPage::new("one", "Site plan", "Planning"),
                                        PageFlipReaderPage::new("two", "Traffic report", "Operations"),
                                    ])
                                    .read(read.get())
                            }))
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("page-flip-reader-demo-0")
                                    .child("Finish current page")
                                    .on_click(move |_| (move || read.update(|n| *n = n.saturating_add(1).min(2)))()),
                            )
                    },
                ),
            )],
        )
        .into_element()
    })
    .into_element()
}

/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "page-flip-reader-demo-0")?;

    s.wait(Duration::from_millis(180));
    s.frame("active")?;

    s.wait(Duration::from_millis(1120));
    s.frame("settled")?;
    Ok(())
}
