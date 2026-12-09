//! Gallery for kbd press.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{KbdPressProps, kbd_press};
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
                .tool_call("kbd-press")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Kbd press",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let count = gui::Signal::new(0_u64);
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(12.0)
                            .child(kbd_press(move || {
                                KbdPressProps::default()
                                    .keys(vec!["mod".into(), "shift".into(), "k".into()])
                                    .listen(true)
                                    .press(count.get())
                            }))
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("kbd-press-demo-action")
                                    .child("Play shortcut")
                                    .on_click(move |_| (move || count.update(|n| *n = n.wrapping_add(1)))()),
                            )
                    },
                ),
            )],
        )
        .into_element()
    })
    .into_element()
}

/// Record the initial and settled interaction.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "kbd-press-demo-action")?;
    s.wait(Duration::from_millis(850));
    s.frame("settled")?;
    Ok(())
}
