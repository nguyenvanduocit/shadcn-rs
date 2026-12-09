//! Screen recording gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Callback, TextField, div, text_bound};
use std::time::Duration;

/// A scripted adapter driving the same text field the visitor can use.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let field = TextField::new("");
        let run = crate::ChatcnStream::new(
            crate::script()
                .user("Why did checkout slow down?")
                .assistant()
                .wait(Duration::from_millis(320))
                .text("The checkout flow waits for the shipping quote before it displays the total.")
                .build(),
        );
        let script = recording()
            .move_to(
                RecordingTarget::Named("composer".into()),
                Some(Duration::from_millis(370)),
            )
            .click(Some(RecordingTarget::Named("composer".into())))
            .type_text(
                "Why did checkout slow down?",
                Some(Duration::from_millis(38)),
                Some("composer".into()),
            )
            .press(["Enter".into()])
            .wait(Duration::from_millis(720))
            .build();
        let source = ScreenRecordingProps::default()
            .script(script)
            .repeat(false)
            .resolver(Some(gui::Derive::new(|name: String| {
                (name == "composer").then_some(RecordingPoint { x: 0.25, y: 0.25 })
            })))
            .on_reset(Some(Callback::new(move |()| {
                run.stop();
                field.set_text("");
            })))
            .on_input(Some(Callback::new(move |input| match input {
                RecordingInput::Click(_, Some(name)) if name == "composer" => field.focus.focus(),
                RecordingInput::Type(ch, _) => field.set_text(format!("{}{ch}", field.text())),
                RecordingInput::Press(keys) if keys.iter().any(|key| key == "Enter") => run.start(),
                _ => {}
            })));
        let demo = screen_recording(
            source,
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .padding(10.0)
                .child(
                    shadcn::input()
                        .field(field)
                        .named("recording-demo-input")
                        .placeholder("Ask about checkout"),
                )
                .child(text_bound(move || {
                    run.messages()
                        .iter()
                        .rev()
                        .find(|m| m.role == crate::Role::Assistant)
                        .map_or_else(String::new, crate::ChatcnMessage::text)
                })),
        );
        page_frame("Screen recording", "", [example("Scripted question", demo)])
    })
    .into_element()
}
/// Drive the prompt and capture the answer.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_millis(940));
    s.frame("typing")?;
    s.wait(Duration::from_secs(2));
    s.frame("answered")?;
    Ok(())
}
