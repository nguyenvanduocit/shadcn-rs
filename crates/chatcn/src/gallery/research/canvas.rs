//! Canvas: a document with suggested edits to accept or reject, a selection toolbar and a version history.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, text_bound};

use crate::gallery::{click_named, example, page_frame};
use crate::research::{CanvasBlock, CanvasBlockKind, CanvasDoc, CanvasSuggestion, canvas, use_canvas_suggestions};
use crate::theme::use_chatcn;

/// The demo document.
#[must_use]
pub fn draft() -> Vec<CanvasBlock> {
    use CanvasBlockKind::{Heading, Paragraph, Title};
    vec![
        CanvasBlock::new("title", Title, "Reading width for long answers"),
        CanvasBlock::new(
            "intro",
            Paragraph,
            "We want long answers in the assistant to be really easy to read. Right now the message column basically \
             stretches to the full width of the window, which means that lines can run to 140 characters on a large \
             monitor.",
        ),
        CanvasBlock::new("research", Heading, "What the research says"),
        CanvasBlock::new(
            "findings",
            Paragraph,
            "Typographers have recommended somewhere between 45 and 75 characters per line for a very long time. \
             Studies of reading on screens found that longer lines can be read a little faster, but in order to \
             understand the text, readers do not do any better, and they say they prefer shorter lines.",
        ),
        CanvasBlock::new("proposal", Heading, "Proposal"),
        CanvasBlock::new(
            "plan",
            Paragraph,
            "Cap the message column at 68 characters and let code blocks and tables break out to the full width when \
             they need it. We should probably test it with five readers before it ships.",
        ),
    ]
}

/// The edit replacing the first `old` in block `id` of `blocks` with `new`.
fn edit(blocks: &[CanvasBlock], id: &str, old: &str, new: &str, reason: &str) -> CanvasSuggestion {
    let text = blocks
        .iter()
        .find(|b| b.id == id)
        .map(|b| b.text.as_str())
        .unwrap_or_default();
    let from = text
        .find(old)
        .map_or(0, |b| text.get(..b).map_or(0, |p| p.chars().count()));
    CanvasSuggestion::new(id, from, from.saturating_add(old.chars().count()), new).reason(Some(reason.to_owned()))
}

/// The agent's five edits of [`draft`].
#[must_use]
pub fn edits(blocks: &[CanvasBlock]) -> Vec<CanvasSuggestion> {
    vec![
        edit(blocks, "intro", "really ", "", "Cut filler"),
        edit(blocks, "intro", "basically ", "", "Cut filler"),
        edit(
            blocks,
            "findings",
            "in order to understand the text, readers do not do any better",
            "comprehension does not improve",
            "Shorter",
        ),
        edit(blocks, "plan", "We should probably test", "Test", "Direct"),
        edit(blocks, "plan", " before it ships", "", "Implied"),
    ]
}

/// A document holding [`draft`] with its [`edits`] suggested.
#[must_use]
pub fn reviewed() -> CanvasDoc {
    let doc = use_canvas_suggestions(draft());
    for e in edits(&draft()) {
        let _ = doc.suggest(e);
    }
    doc
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let doc = reviewed();
        let blank = use_canvas_suggestions(vec![
            CanvasBlock::new("title", CanvasBlockKind::Title, ""),
            CanvasBlock::new("p", CanvasBlockKind::Paragraph, ""),
        ]);
        let said = Signal::new(String::new());
        let demo = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(
                div()
                    .height(520.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .child(canvas(move || {
                        doc.props("Reading width for long answers")
                            .notice(Some(
                                "Review the edits, then select any passage to ask about it.".to_owned(),
                            ))
                            .placeholder("Write something\u{2026}".to_owned())
                            .on_ask(move |q, s| {
                                said.set(format!("Asked \u{201c}{q}\u{201d} about \u{201c}{}\u{201d}", s.text))
                            })
                            .on_selection_action(move |a, s| said.set(format!("{a}: \u{201c}{}\u{201d}", s.text)))
                    })),
            )
            .child(
                text_bound(move || said.get())
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted),
            );
        let empty = div()
            .height(260.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .child(canvas(move || {
                blank
                    .props("Untitled")
                    .placeholder("Write something, or ask the agent to draft it\u{2026}".to_owned())
            }));
        page_frame(
            "Canvas",
            "A document to write with an agent: suggested edits to accept or reject, a selection toolbar and versions.",
            [example("Suggested edits", demo), example("Empty", empty)],
        )
    })
    .into_element()
}

/// Accept the first edit by pointer, then the next by key.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("review")?;
    click_named(s, "canvas-accept")?;
    s.settle()?;
    s.frame("accepted")?;
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.frame("keyed")?;
    Ok(())
}
