//! Gallery for redact sweep.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{RedactSweepPart, RedactSweepProps, redact_sweep};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("redact-sweep")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Redact sweep",
            "",
            [example(
                "Redact sweep",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let active = gui::Signal::new(false);
                        column()
                            .child(button(
                                "redact-sweep-demo",
                                || "Hide sensitive details".into(),
                                move || active.update(|value| *value = !*value),
                            ))
                            .child(redact_sweep(move || {
                                RedactSweepProps::default().redacted(active.get()).parts(vec![
                                    RedactSweepPart::Text("Refund the duplicate charge for".into()),
                                    RedactSweepPart::secret("billing@example.org", "email address"),
                                    RedactSweepPart::Text("on the card ending".into()),
                                    RedactSweepPart::secret("1234 5678 4321 4417", "card number"),
                                ])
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
    crate::gallery::click_named(s, "redact-sweep-demo")?;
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
