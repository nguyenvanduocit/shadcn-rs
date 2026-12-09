//! Gallery for chip reorder.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{ChipReorderProps, chip_reorder};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Samples from a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("chip-reorder")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Chip reorder",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let items = gui::Signal::new(vec![
                            ChipReorderItem::new("notes", "Notes"),
                            ChipReorderItem::new("report", "Report").kind(ChipReorderKind::Link),
                            ChipReorderItem::new("art", "Preview").kind(ChipReorderKind::Image),
                        ]);
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(12.0)
                            .child(chip_reorder(move || {
                                ChipReorderProps::default().chips(items.get()).on_reorder(move |ids| {
                                    let old = items.get_untracked();
                                    items.set(
                                        ids.into_iter()
                                            .filter_map(|id| old.iter().find(|item| item.id == id).cloned())
                                            .collect(),
                                    );
                                })
                            }))
                    },
                ),
            )],
        )
        .into_element()
    })
    .into_element()
}

/// Record the start and final state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "chip-reorder-chip")?;
    s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default());
    s.press(gui::NamedKey::Escape, gui::Modifiers::default());

    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
