//! Set a readable value behind a scrolling or changing dot display.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{count_length, elapsed, pixel_count, size, tween, unit, visible};
use super::pixel_font::{PixelDot, PixelFace, PixelTextLayout, layout_pixel_text};
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::{Live, PathBuilder, Signal, div, text_bound};

/// Values kept as text or right-aligned numbers.
#[derive(Clone, Debug, PartialEq)]
pub enum MatrixValue {
    /// Text to display verbatim to assistive technology.
    Text(String),
    /// Numeric readout.
    Number(f64),
}
impl Default for MatrixValue {
    fn default() -> Self {
        Self::Text(String::new())
    }
}
impl MatrixValue {
    /// Provide words handling for matrix value.
    pub(super) fn words(&self) -> String {
        match self {
            Self::Text(v) => v.clone(),
            Self::Number(v) if v.is_finite() => v.to_string(),
            Self::Number(_) => "—".into(),
        }
    }
    /// Provide numeric handling for matrix value.
    pub(super) fn numeric(&self) -> bool {
        matches!(self, Self::Number(_))
    }
}
/// Alignment inside a fixed display.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MatrixAlign {
    /// At the reading start.
    #[default]
    Start,
    /// In the middle.
    Center,
    /// Against the trailing edge.
    End,
}
/// Dot pitch.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum MatrixSize {
    /// 14 pixels tall.
    Badge,
    /// 21 pixels tall.
    #[default]
    Sm,
    /// 28 pixels tall.
    Md,
    /// 42 pixels tall.
    Lg,
    /// 70 pixels tall.
    Hero,
    /// A custom pixel pitch.
    Pitch(f32),
}
impl MatrixSize {
    /// Provide pitch handling for matrix size.
    pub(super) fn pitch(self) -> f32 {
        match self {
            Self::Badge => 2.0,
            Self::Sm => 3.0,
            Self::Md => 4.0,
            Self::Lg => 6.0,
            Self::Hero => 10.0,
            Self::Pitch(px) => size(px, 3.0),
        }
    }
}

/// Draw the same dot face in the running loader and the static matrix.
pub(super) fn dot_path(x: f32, y: f32, pitch: f32, shape: PixelDot) -> PathBuilder {
    if shape == PixelDot::Round {
        PathBuilder::circle(x + pitch * 0.5, y + pitch * 0.5, pitch * 0.36)
    } else {
        PathBuilder::rect(x + pitch * 0.11, y + pitch * 0.11, pitch * 0.78, pitch * 0.78)
    }
}

/// Provide letter width handling for matrix size.
pub(super) fn letter_width(chars: u16) -> usize {
    usize::from(chars.clamp(1, 96)).saturating_mul(6).saturating_sub(1)
}
fn mask(layout: &PixelTextLayout, cols: usize, offset: usize, pad: usize) -> Vec<bool> {
    let mut output = vec![false; cols.saturating_mul(7)];
    for &(x, y) in &layout.lit {
        if let Some(at) = x
            .saturating_add(pad)
            .checked_sub(offset)
            .filter(|x| *x < cols)
            .and_then(|x| output.get_mut(y.saturating_mul(cols).saturating_add(x)))
        {
            *at = true;
        }
    }
    output
}

/// Inputs to [led_matrix].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct LedMatrixProps {
    /// value.
    pub value: MatrixValue,
    /// length.
    pub length: Option<u16>,
    /// align.
    pub align: Option<MatrixAlign>,
    /// scroll.
    pub scroll: bool,
    /// speed.
    pub speed: f32,
    /// size.
    pub size: MatrixSize,
    /// shape.
    pub shape: PixelDot,
    /// transition.
    pub transition: bool,
    /// proportional.
    pub proportional: Option<bool>,
    /// live.
    pub live: bool,
    /// paused.
    pub paused: bool,
}

impl Default for LedMatrixProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            length: Default::default(),
            align: Default::default(),
            scroll: Default::default(),
            speed: 16.0,
            size: Default::default(),
            shape: PixelDot::Round,
            transition: true,
            proportional: Default::default(),
            live: Default::default(),
            paused: Default::default(),
        }
    }
}

impl LedMatrixProps {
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

    /// Set scroll.
    #[must_use]
    pub fn scroll(mut self, value: bool) -> Self {
        self.scroll = value;
        self
    }

    /// Set speed.
    #[must_use]
    pub fn speed(mut self, value: f32) -> Self {
        self.speed = value;
        self
    }

    /// Set size.
    #[must_use]
    pub fn size(mut self, value: MatrixSize) -> Self {
        self.size = value;
        self
    }

    /// Set shape.
    #[must_use]
    pub fn shape(mut self, value: PixelDot) -> Self {
        self.shape = value;
        self
    }

    /// Set transition.
    #[must_use]
    pub fn transition(mut self, value: bool) -> Self {
        self.transition = value;
        self
    }

    /// Set proportional.
    #[must_use]
    pub fn proportional(mut self, value: Option<bool>) -> Self {
        self.proportional = value;
        self
    }

    /// Set live.
    #[must_use]
    pub fn live(mut self, value: bool) -> Self {
        self.live = value;
        self
    }

    /// Set paused.
    #[must_use]
    pub fn paused(mut self, value: bool) -> Self {
        self.paused = value;
        self
    }
}

/// Set a readable value behind a scrolling or changing dot display.
pub fn led_matrix<M>(props: impl IntoValue<LedMatrixProps, M>) -> Element {
    let props: Value<LedMatrixProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let words = move || data.with(|p| p.value.words());
        let layout = Computed::new(move || {
            data.with(|p| {
                layout_pixel_text(
                    &p.value.words().replace(['\n', '\r'], " "),
                    PixelFace::Lcd,
                    1,
                    p.proportional.unwrap_or(!p.value.numeric()),
                    0,
                )
            })
        });
        let pitch = move || data.with(|p| p.size.pitch());
        let cols = move || {
            data.with(|p| {
                let total = layout.with(|l| l.width).max(1);
                let usual = p.length.map_or(total, letter_width);
                if crate::motion::reduced() && p.scroll {
                    total.max(usual)
                } else {
                    usual
                }
            })
        };
        let can_scroll = move || {
            data.with(|p| p.scroll && p.speed.is_finite() && p.speed > 0.0)
                && layout.with(|l| l.width) > cols()
                && !crate::motion::reduced()
        };
        let time = elapsed(move || can_scroll() && !data.with(|p| p.paused) && visible(), 25);
        let bits = Computed::new(move || {
            data.with(|p| {
                layout.with(|layout| {
                    let cols = cols();
                    let drawn = layout.width;
                    let align = p.align.unwrap_or(if p.value.numeric() {
                        MatrixAlign::End
                    } else {
                        MatrixAlign::Start
                    });
                    let gap = cols.saturating_sub(drawn);
                    let pad = match align {
                        MatrixAlign::Start => 0,
                        MatrixAlign::Center => gap / 2,
                        MatrixAlign::End => gap,
                    };
                    let excess = drawn.saturating_sub(cols);
                    let step = if can_scroll() {
                        let slide = (count_length(excess) / p.speed).max(0.001);
                        let t = time().rem_euclid(2.0 * slide + 1.2);
                        let advancing = if t < 0.6 {
                            0.0
                        } else if t < 0.6 + slide {
                            t - 0.6
                        } else if t < 1.2 + slide {
                            slide
                        } else {
                            2.0 * slide + 1.2 - t
                        };
                        usize::try_from(pixel_count(advancing * p.speed))
                            .unwrap_or(0)
                            .min(excess)
                    } else {
                        0
                    };
                    mask(layout, cols, step, pad)
                })
            })
        });
        let old = Signal::new(Vec::<bool>::new());
        let epoch = Signal::new(0_u64);
        let phase = tween(
            move || epoch.get(),
            move || {
                if data.with(|p| p.transition) && !can_scroll() {
                    0.24
                } else {
                    0.0
                }
            },
            false,
        );
        gui::watch(
            move || bits.get(),
            move |_, before| {
                old.set(before.clone());
                epoch.update(|n| *n = n.saturating_add(1));
            },
        );
        div()
            .named("led-matrix")
            .width(move || count_length(cols()) * pitch())
            .height(move || pitch() * 7.0)
            .position(Position::Relative)
            .child(
                canvas(move || {
                    bits.with(|dots| {
                        old.with(|old| {
                            let n = cols();
                            let p = pitch();
                            let t = phase();
                            let shape = data.with(|props| props.shape);
                            let ink = c.get().fg;
                            dots.iter()
                                .enumerate()
                                .map(|(i, &on)| {
                                    let before = old.get(i).copied().unwrap_or(on);
                                    let light = match (before, on) {
                                        (true, true) => 1.0,
                                        (false, false) => 0.12,
                                        (false, true) => 0.12 + 0.88 * unit(t * 2.67),
                                        (true, false) => 1.0 - 0.88 * t,
                                    };
                                    let x = count_length(i.checked_rem(n).unwrap_or(0)) * p;
                                    let y = count_length(i.checked_div(n).unwrap_or(0)) * p;
                                    dot_path(x, y, p, shape).fill(ink.opacity(light))
                                })
                                .collect()
                        })
                    })
                })
                .width(move || count_length(cols()) * pitch())
                .height(move || pitch() * 7.0)
                .aria_hidden(true),
            )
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
    })
    .into_element()
}
