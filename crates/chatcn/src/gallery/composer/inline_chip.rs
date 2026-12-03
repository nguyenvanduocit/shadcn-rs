//! Inline chip: mentions, commands and variables inside prose, selected chips, and removable chips.

use gui::component::{each, once};
use gui::prelude::*;
use gui::{Element, FocusHandle, Scenario, ScenarioError, Signal, div, text};

use crate::composer::{InlineChipKind, InlineChipProps, inline_chip};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let chip = |kind, label: &str| inline_chip(InlineChipProps::new(kind, label));
        let prose = text("")
            .text_size(15.0)
            .line_height(LineHeight::Px(24.0))
            .text_color(move || c.get().fg)
            .child(chip(InlineChipKind::Command, "review"))
            .span(" the change to ")
            .child(inline_chip(
                InlineChipProps::new(InlineChipKind::File, "runs.ts").value(Some("src/server/runs.ts".to_owned())),
            ))
            .span(" and ")
            .child(chip(InlineChipKind::Symbol, "listRuns"))
            .span(", compare it with ")
            .child(chip(InlineChipKind::Url, "github.com/quarry-labs/api/pull/412"))
            .span(", post findings to ")
            .child(chip(InlineChipKind::Connector, "Linear"))
            .span(" and ask ")
            .child(chip(InlineChipKind::Agent, "Test runner"))
            .span(" to cover ")
            .child(chip(InlineChipKind::Variable, "edge case"))
            .span(".");
        let selected = text("")
            .text_size(15.0)
            .line_height(LineHeight::Px(24.0))
            .text_color(move || c.get().fg)
            .span("Fill ")
            .child(inline_chip(
                InlineChipProps::new(InlineChipKind::Variable, "symptom").selected(true),
            ))
            .span(" then ")
            .child(inline_chip(
                InlineChipProps::new(InlineChipKind::File, "pagination.ts").selected(true),
            ));
        let chips = Signal::new(vec![
            (InlineChipKind::File, "runs.ts".to_owned()),
            (InlineChipKind::Folder, "server".to_owned()),
            (InlineChipKind::Agent, "Reviewer".to_owned()),
            (InlineChipKind::Person, "Tom\u{e1}s Ferreira".to_owned()),
        ]);
        // One focus handle per label, so removing a chip hands focus to its neighbour.
        let handles: Vec<(String, FocusHandle)> = chips
            .get_untracked()
            .into_iter()
            .map(|(_, l)| (l, FocusHandle::new()))
            .collect();
        let removable = div()
            .named("inline-chip-removable")
            .display(Display::Flex)
            .flex_wrap(true)
            .gap(6.0)
            .child(each(
                move || chips.get(),
                |(_, l)| l.clone(),
                move |row| {
                    let (kind, label) = row.item_untracked();
                    let me = handles.iter().find(|(l, _)| *l == label).map(|(_, h)| *h);
                    let gone = label.clone();
                    let handles = handles.clone();
                    inline_chip(InlineChipProps::new(kind, label).focus(me).on_remove(move || {
                        // The neighbour after it, or before it when it was last, as the list is now.
                        let labels: Vec<String> = chips.get_untracked().into_iter().map(|(_, l)| l).collect();
                        let at = labels.iter().position(|l| *l == gone).unwrap_or(0);
                        let neighbour = labels
                            .get(at.saturating_add(1))
                            .or_else(|| at.checked_sub(1).and_then(|i| labels.get(i)));
                        let next = neighbour.and_then(|n| handles.iter().find(|(l, _)| l == n).map(|(_, h)| *h));
                        chips.update(|v| v.retain(|(_, l)| *l != gone));
                        if let Some(h) = next {
                            h.focus();
                        }
                    }))
                },
            ));
        page_frame(
            "Inline chip",
            "A token inside text for a mention, file, link, command or prompt variable: on the prose baseline, \
             inverted when selected, removed as one unit.",
            [
                example("In a sentence", prose),
                example("Selected, the way Tab or a click marks a chip in the editor", selected),
                example("Focus a chip and press Backspace to remove it", removable),
            ],
        )
    })
    .into_element()
}

/// Tab to the first removable chip and remove it.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.settle()?;
    s.frame("focused")?;
    s.press(gui::NamedKey::Backspace, gui::Modifiers::default());
    s.settle()?;
    s.frame("removed")?;
    Ok(())
}
