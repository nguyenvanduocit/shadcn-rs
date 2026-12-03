//! Math: a display formula, inline math in a sentence and an error.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, div, text};

use crate::content::{MathProps, math};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let display = math(
            MathProps::default()
                .tex(
                    "\\mathrm{Attention}(Q,K,V) = \\mathrm{softmax}\\left(\\frac{QK^T}{\\sqrt{d_k}}\\right)V"
                        .to_owned(),
                )
                .display(true),
        );
        let inline = div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .child(text("The loss falls as"))
            .child(math(MathProps::default().tex("x^2 + y^2 \\le r^2".to_owned())))
            .child(text("shrinks."));
        let broken = math(MathProps::default().tex("\\frac{a}{".to_owned()).display(true));
        page_frame(
            "Math",
            "TeX drawn as formulas: fractions, roots, scripts and operators; an error says why and shows the source.",
            [
                example("Display", div().width(620.0).child(display)),
                example("Inline", inline),
                example("Error", div().width(620.0).child(broken)),
            ],
        )
    })
    .into_element()
}
