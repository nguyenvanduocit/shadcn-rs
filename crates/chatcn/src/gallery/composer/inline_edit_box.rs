//! Inline edit box: a note to residents. A sentence is selected, Cmd K asks for a friendlier version, and it streams
//! into the page to accept. Then the states side by side.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, Signal, div, text};

use crate::composer::{DefaultEdit, EditRequest, InlineEditBoxProps, inline_edit_box};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// The note.
pub const NOTE: &str = "Water shutoff on Thursday\n\nWe will need to shut off the water on Thursday from 9 to 1 \
because the plumbers are replacing the riser in the east stairwell. Residents must fill containers in advance.\n\n\
The lifts and heating are not affected. If you work nights and need a quiet morning, let Odile at the front desk \
know and we will start with the floors furthest from you.\n\nThank you for your patience,\nHenrike Vos, building \
manager";

/// The note's first two paragraphs, for the states.
const SHORT: &str = "Water shutoff on Thursday\n\nWe will need to shut off the water on Thursday from 9 to 1 because \
the plumbers are replacing the riser in the east stairwell. Residents must fill containers in advance.";

/// The friendlier take.
const FRIENDLIER: &str = "On Thursday the water will be off from 9:00 to 13:00 while plumbers replace the riser in \
the east stairwell. It is worth filling a jug or two the night before, and the lifts keep running as usual.";

/// The selected sentence's range in [`NOTE`] and [`SHORT`] (both start the same).
fn sentence() -> (usize, usize) {
    let start = SHORT.find("We will").unwrap_or(0);
    (start, SHORT.len())
}

/// A writer on gui's clock: the take arrives a few words every 80 ms.
fn stream(req: EditRequest) {
    let words: Vec<String> = FRIENDLIER.split_inclusive(' ').map(str::to_owned).collect();
    fn next(req: EditRequest, words: std::rc::Rc<Vec<String>>, k: usize) {
        if !req.is_current() {
            return;
        }
        let Some(chunk) = words.get(k..k.saturating_add(3).min(words.len())) else {
            req.finish();
            return;
        };
        if chunk.is_empty() {
            req.finish();
            return;
        }
        req.push(&chunk.concat());
        let _ = gui::clock::after(Duration::from_millis(80), move || {
            next(req.clone(), words.clone(), k.saturating_add(3))
        });
    }
    next(req, std::rc::Rc::new(words), 0);
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let (start, end) = sentence();
        // Replay mounts the demo again, from its selection.
        let take = Signal::new(0_u32);
        let demo = div()
            .width(672.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(gui::component::dynamic_view(
                move || take.get(),
                move |_| {
                    inline_edit_box(
                        InlineEditBoxProps::default()
                            .default_edit(Some(
                                DefaultEdit::new(start, end)
                                    .instruction(Some("Friendlier, and say the lifts still work".to_owned())),
                            ))
                            .on_edit(stream),
                    )
                    .default_value(NOTE)
                    .into_element()
                },
            ))
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Between)
                    .child(
                        text("Select text and press Cmd K. The edit lands in the page for you to accept.")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(
                        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                            .named("inline-edit-box-replay")
                            .child(text("Replay"))
                            .on_click(move |_| take.update(|t| *t = t.wrapping_add(1))),
                    ),
            );
        let w = || div().width(672.0);
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(32.0)
            .child(state(
                "Asking, the selection marked",
                w().child(
                    inline_edit_box(
                        InlineEditBoxProps::default()
                            .default_edit(Some(DefaultEdit::new(start, end)))
                            .on_edit(stream),
                    )
                    .default_value(SHORT),
                ),
            ))
            .child(state(
                "Reviewing the edit in place",
                w().child(
                    inline_edit_box(
                        InlineEditBoxProps::default()
                            .default_edit(Some(DefaultEdit::new(start, end).result(Some(FRIENDLIER.to_owned()))))
                            .on_edit(stream),
                    )
                    .default_value(SHORT),
                ),
            ))
            .child(state(
                "Could not edit",
                w().child(
                    inline_edit_box(
                        InlineEditBoxProps::default()
                            .default_edit(Some(
                                DefaultEdit::new(start, end).instruction(Some("Friendlier".to_owned())),
                            ))
                            .on_edit(|req| req.fail("")),
                    )
                    .default_value(SHORT),
                ),
            ))
            .child(state(
                "Empty",
                w().child(inline_edit_box(InlineEditBoxProps::default())),
            ))
            .child(state(
                "Disabled",
                w().child(inline_edit_box(InlineEditBoxProps::default().disabled(true)).default_value(SHORT)),
            ));
        page_frame(
            "Inline edit box",
            "Select, press Cmd K, and the edit streams into the page where it will land, to read in context before \
             accepting.",
            [example("Inline edit box", demo), example("States", states)],
        )
    })
    .into_element()
}

/// A captioned state.
fn state(caption: &'static str, body: Div) -> Div {
    let c = use_chatcn();
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .child(
            text(caption)
                .text_size(12.0)
                .font_weight(500)
                .text_color(move || c.get().fg_subtle),
        )
        .child(body)
}

/// Send the instruction, watch it stream, accept; the failing state's send.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("asking")?;
    crate::gallery::click_named(s, "inline-edit-box-send")?;
    s.wait(Duration::from_millis(300));
    s.frame("writing")?;
    s.wait(Duration::from_millis(1500));
    s.frame("review")?;
    crate::gallery::click_named(s, "inline-edit-box-accept")?;
    s.wait(Duration::from_millis(400));
    s.frame("accepted")?;
    crate::gallery::click_named(s, "inline-edit-box-replay")?;
    s.frame("replayed")?;
    Ok(())
}
