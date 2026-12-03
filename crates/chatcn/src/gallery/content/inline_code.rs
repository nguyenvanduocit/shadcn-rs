//! Inline code: a chip in a sentence, and one that copies.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, div, text};

use crate::content::{InlineCodeProps, inline_code};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let sentence = div()
            .display(Display::Flex)
            .flex_wrap(true)
            .align_items(Align::Center)
            .gap(6.0)
            .child(text("Set"))
            .child(inline_code(InlineCodeProps::default().code("NODE_OPTIONS".to_owned())))
            .child(text("before the build."));
        let copyable = inline_code(
            InlineCodeProps::default()
                .code("pnpm add chatcn".to_owned())
                .copyable(true),
        );
        page_frame(
            "Inline code",
            "A monospace chip inside text; a copyable one says Copied when it copies.",
            [example("In text", sentence), example("Copyable", div().child(copyable))],
        )
    })
    .into_element()
}
