//! Gallery for drop refuse.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{DropRefuseProps, drop_refuse};

use crate::composer::{ComposerFile, FileDrop, FileSource};
use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("drop-refuse")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Drop refuse",
            "",
            [example(
                "Drop refuse",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let channel = FileDrop::new();
                        let attached = gui::Signal::new(Vec::new());
                        column()
                            .child(button(
                                "drop-refuse-demo",
                                || "Drop sample files".into(),
                                move || {
                                    channel.land(
                                        vec![
                                            ComposerFile::new("q3-report.pdf", "application/pdf", 2_300_000),
                                            ComposerFile::new("bundle.exe", "application/octet-stream", 150_000),
                                        ],
                                        FileSource::Drop,
                                    )
                                },
                            ))
                            .child(drop_refuse(move || {
                                DropRefuseProps::default()
                                    .drop(Some(channel))
                                    .accept(vec![".pdf".into(), ".png".into()])
                                    .max_size(Some(20_000_000))
                                    .attached(attached.get())
                                    .on_files(move |files| attached.set(files))
                            }))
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
    crate::gallery::click_named(s, "drop-refuse-demo")?;
    s.wait(Duration::from_millis(190));
    s.frame("active")?;
    s.wait(Duration::from_millis(1370));
    s.frame("settled")?;

    Ok(())
}
fn column() -> gui::Div {
    use gui::prelude::*;
    gui::div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
}

fn button(name: &'static str, label: impl Fn() -> String + 'static, action: impl Fn() + 'static) -> gui::Div {
    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
        .named(name)
        .child(gui::text_bound(label))
        .on_click(move |_| action())
        .into_div()
}
