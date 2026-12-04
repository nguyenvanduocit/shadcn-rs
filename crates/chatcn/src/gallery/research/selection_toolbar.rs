//! Selection toolbar: select text to Ask, Rewrite, Explain or Copy; Ask turns it into a question field.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, TextField, div, text, text_bound, text_input};

use crate::gallery::{click_named, example, page_frame};
use crate::research::{SelectionToolbarProps, selection_toolbar};
use crate::theme::use_chatcn;

/// The passage the demo selects in.
pub const PASSAGE: &str = "Eye movement research explains part of the speed gain. Every line return is a long jump \
     that often lands slightly off and needs a correction, so fewer returns save time.\n\nThe same mechanism \
     explains why very long lines feel tiring: the jump back to the start of the next line gets harder to aim, and \
     readers lose their place.";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let field = TextField::new(PASSAGE);
        let said = Signal::new(String::new());
        let page = text_input(&field)
            .multiline()
            .read_only(true)
            .named("selection-toolbar-demo-text")
            .aria_label(Some("Answer".to_owned()))
            .selection_color(move || Some(c.get().fill_active))
            .width(pct(100.0))
            .text_size(15.0)
            .line_height(LineHeight::Px(26.0))
            .text_color(move || c.get().fg);
        let demo = div()
            .max_width(576.0)
            .margin_top(56.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(
                selection_toolbar(
                    SelectionToolbarProps::default()
                        .on_ask(move |q, s| {
                            said.set(format!("Asked \u{201c}{q}\u{201d} about \u{201c}{}\u{201d}", s.text))
                        })
                        .on_action(move |a, s| said.set(format!("{a}: \u{201c}{}\u{201d}", s.text))),
                    page,
                )
                .target(field),
            )
            .child(
                text("Select any text. Press Tab to reach the toolbar from the keyboard.")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
            )
            .child(
                text_bound(move || said.get())
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted),
            );
        page_frame(
            "Selection toolbar",
            "A floating toolbar over selected text with Ask, Rewrite, Explain and Copy.",
            [example("Selection toolbar", demo)],
        )
    })
    .into_element()
}

/// A selection shows the toolbar.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    click_named(s, "selection-toolbar-demo-text")?;
    s.press(gui::NamedKey::Home, gui::Modifiers::default());
    let shift = gui::Modifiers::default().shift(true);
    for _ in 0..5 {
        s.press(gui::NamedKey::ArrowRight, shift);
    }
    s.settle()?;
    s.frame("selected")?;
    Ok(())
}
