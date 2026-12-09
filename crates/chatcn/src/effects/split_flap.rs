//! Flip only changed cards on a fixed-width departure board.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::led_matrix::{MatrixAlign, MatrixValue};
use super::line_draw_reveal::{count_length, tween, unit};
use super::tile_flip_loader::LoaderSize;
use crate::observability::parts::row;
use crate::theme::use_chatcn;
use gui::component::each;
use gui::{Live, Signal, div, text_bound};

fn cards(text: &str, n: Option<u16>, align: MatrixAlign) -> Vec<char> {
    let chars = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .collect::<Vec<_>>();
    let Some(n) = n.map(usize::from) else { return chars };
    let n = n.min(256);
    let blank = n.saturating_sub(chars.len());
    let start = match align {
        MatrixAlign::Start => 0,
        MatrixAlign::Center => blank / 2,
        MatrixAlign::End => blank,
    };
    let chop = if align == MatrixAlign::End {
        chars.len().saturating_sub(n)
    } else {
        0
    };
    std::iter::repeat_n(' ', start)
        .chain(chars.into_iter().skip(chop))
        .chain(std::iter::repeat_n(' ', blank.saturating_sub(start)))
        .take(n)
        .collect()
}

/// Inputs to [split_flap].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct SplitFlapProps {
    /// value.
    pub value: MatrixValue,
    /// length.
    pub length: Option<u16>,
    /// align.
    pub align: Option<MatrixAlign>,
    /// size.
    pub size: LoaderSize,
    /// stagger ms.
    pub stagger_ms: u16,
    /// animate.
    pub animate: bool,
    /// live.
    pub live: bool,
}

impl Default for SplitFlapProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            length: Default::default(),
            align: Default::default(),
            size: Default::default(),
            stagger_ms: 30,
            animate: true,
            live: Default::default(),
        }
    }
}

impl SplitFlapProps {
    /// Set value.
    #[must_use]
    pub fn value(mut self, value: MatrixValue) -> Self {
        self.value = value;
        self
    }

    /// Set length.
    #[must_use]
    pub fn length(mut self, value: Option<u16>) -> Self {
        self.length = value;
        self
    }

    /// Set align.
    #[must_use]
    pub fn align(mut self, value: Option<MatrixAlign>) -> Self {
        self.align = value;
        self
    }

    /// Set size.
    #[must_use]
    pub fn size(mut self, value: LoaderSize) -> Self {
        self.size = value;
        self
    }

    /// Set stagger ms.
    #[must_use]
    pub fn stagger_ms(mut self, value: u16) -> Self {
        self.stagger_ms = value;
        self
    }

    /// Set animate.
    #[must_use]
    pub fn animate(mut self, value: bool) -> Self {
        self.animate = value;
        self
    }

    /// Set live.
    #[must_use]
    pub fn live(mut self, value: bool) -> Self {
        self.live = value;
        self
    }
}

/// Flip only changed cards on a fixed-width departure board.
pub fn split_flap<M>(props: impl IntoValue<SplitFlapProps, M>) -> Element {
    let props: Value<SplitFlapProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let words = move || data.with(|p| p.value.words());
        let letters = Computed::new(move || {
            data.with(|p| {
                cards(
                    &p.value.words(),
                    p.length,
                    p.align.unwrap_or(if p.value.numeric() {
                        MatrixAlign::End
                    } else {
                        MatrixAlign::Start
                    }),
                )
            })
        });
        let old = Signal::new(Vec::<char>::new());
        let phase = tween(
            move || letters.get(),
            move || if data.with(|p| p.animate) { 0.4 } else { 0.0 },
            false,
        );
        gui::watch(move || letters.get(), move |_, before| old.set(before.clone()));
        let font = move || data.with(|p| p.size.pixels());
        let w = move || font() * 0.82;
        let h = move || font() * 1.22;
        row(2.0)
            .named("split-flap")
            .position(Position::Relative)
            .child(
                div()
                    .position(Position::Absolute)
                    .left(0.0)
                    .top(0.0)
                    .width(0.0)
                    .height(0.0)
                    .aria_live(move || if data.with(|p| p.live) { Live::Polite } else { Live::Off })
                    .child(text_bound(words).opacity(0.0)),
            )
            .child(row(2.0).aria_hidden(true).child(each(
                move || (0..letters.with(Vec::len)).collect::<Vec<_>>(),
                |i| *i,
                move |item| {
                    let at = item.key();
                    let next = move || letters.with(|c| c.get(at).copied().unwrap_or(' '));
                    let prev = move || old.with(|c| c.get(at).copied().unwrap_or_else(next));
                    let slide = move || {
                        if next() == prev() || phase() >= 1.0 || crate::motion::reduced() {
                            return 1.0;
                        }
                        let rank = old.with(|old| {
                            letters.with(|new| {
                                new.iter()
                                    .take(at)
                                    .enumerate()
                                    .filter(|(i, ch)| old.get(*i) != Some(*ch))
                                    .count()
                            })
                        });
                        let delay = (count_length(rank) * data.with(|p| f32::from(p.stagger_ms))).min(120.0);
                        unit((phase() * 400.0 - delay) / 280.0)
                    };
                    let half = move |top: bool| {
                        let face = move || if slide() < 0.43 { prev() } else { next() };
                        div()
                            .position(Position::Relative)
                            .height(move || h() * 0.5 - 0.5)
                            .width(w)
                            .overflow(Overflow::Hidden)
                            .background(move || {
                                let t = c.get();
                                if top {
                                    t.inset.mix_oklab(t.fg, 0.06 + 0.11 * (1.0 - slide()))
                                } else {
                                    t.inset
                                }
                            })
                            .opacity(move || {
                                let p = slide();
                                if top && p < 0.43 {
                                    1.0 - p * 1.15
                                } else if !top && p < 0.43 {
                                    1.0
                                } else {
                                    0.55 + 0.45 * unit((p - 0.43) / 0.57)
                                }
                            })
                            .child(
                                text_bound(move || face().to_string())
                                    .font_family(move || c.mono())
                                    .text_size(font)
                                    .position(Position::Absolute)
                                    .left(0.0)
                                    .top(move || if top { 0.0 } else { -h() * 0.5 })
                                    .width(w)
                                    .height(h)
                                    .line_height(move || LineHeight::Px(h()))
                                    .text_align(TextAlign::Center),
                            )
                    };
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(1.0)
                        .width(w)
                        .height(h)
                        .child(half(true))
                        .child(half(false))
                },
            )))
    })
    .into_element()
}
