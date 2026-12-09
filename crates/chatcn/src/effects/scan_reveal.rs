//! Reveal a native image behind a single crisp scan edge.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::dither_reveal::{ImageReveal, reveal_frame};
use super::threshold_reveal::photo;
use crate::theme::use_chatcn;
use gui::{Color, div};

/// Inputs to [scan_reveal].
#[derive(Clone, PartialEq, Default)]
#[non_exhaustive]
pub struct ScanRevealProps {
    /// reveal.
    pub reveal: ImageReveal,
    /// edge color.
    pub edge_color: Option<Color>,
    /// rtl.
    pub rtl: bool,
}

impl ScanRevealProps {
    /// Set reveal.
    #[must_use]
    pub fn reveal(mut self, value: ImageReveal) -> Self {
        self.reveal = value;
        self
    }

    /// Set edge color.
    #[must_use]
    pub fn edge_color(mut self, value: Option<Color>) -> Self {
        self.edge_color = value;
        self
    }

    /// Set rtl.
    #[must_use]
    pub fn rtl(mut self, value: bool) -> Self {
        self.rtl = value;
        self
    }
}

/// Reveal a native image behind a single crisp scan edge.
pub fn scan_reveal<M>(props: impl IntoValue<ScanRevealProps, M>) -> Element {
    let props: Value<ScanRevealProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        reveal_frame(
            "scan-reveal",
            move || data.with(|p| p.reveal.clone()),
            move || source.now(|p| p.reveal.clone()),
            1400,
            1,
            move |view| {
                let c = use_chatcn();
                let w = move || view.width();
                let h = move || view.height();
                let rtl = move || data.with(|p| p.rtl);
                let at = move || (view.progress.get() * w()).round();
                let edge = move || if rtl() { w() - at() } else { at() };
                div()
                    .position(Position::Relative)
                    .width(w)
                    .height(h)
                    .aria_hidden(true)
                    .child(
                        div()
                            .position(Position::Absolute)
                            .top(0.0)
                            .left(move || if rtl() { edge() } else { 0.0 })
                            .width(at)
                            .height(h)
                            .overflow(Overflow::Hidden)
                            .child(
                                div()
                                    .position(Position::Absolute)
                                    .top(0.0)
                                    .left(move || if rtl() { -edge() } else { 0.0 })
                                    .child(photo(move || view.input.with(|r| r.image.clone()), w, h, || 1.0)),
                            ),
                    )
                    .child(gui::component::show(
                        move || view.running.get() && !crate::motion::reduced(),
                        move || {
                            div()
                                .position(Position::Absolute)
                                .left(edge)
                                .top(0.0)
                                .width(1.0)
                                .height(h)
                                .background(move || data.with(|p| p.edge_color.unwrap_or_else(|| c.get().accent)))
                        },
                    ))
                    .into_element()
            },
        )
    })
    .into_element()
}
