//! Set text and signal levels on a mechanical dot board.

use super::line_draw_reveal::{count_length, pixel_count};
use crate::observability::parts::narrow;
use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{elapsed, picture, size, tween, unit, visible};
use super::pixel_font::{PixelFace, layout_pixel_text};
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Bind, Callback, Color, PathBuilder, Signal, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

/// How wide text is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlipDotOverflow {
    /// Scroll and hold at both ends.
    #[default]
    Scroll,
    /// Show the starting columns only.
    Clip,
}
/// How changed discs start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlipDotSweep {
    /// A mechanically irregular ripple.
    #[default]
    Random,
    /// A wave from the left column.
    Column,
}

fn frame_at(p: &FlipDotDisplayProps, text: &super::pixel_font::PixelTextLayout, cols: u16, offset: usize) -> Vec<bool> {
    let rows = p.rows.clamp(1, 64);
    let mut cells = vec![false; usize::from(rows).saturating_mul(usize::from(cols))];
    if !p.columns.is_empty() {
        for (x, value) in p.columns.iter().copied().take(usize::from(cols)).enumerate() {
            let lit = pixel_count((unit(value) * f32::from(rows)).round());
            let start = rows.saturating_sub(u16::try_from(lit).unwrap_or(rows));
            for y in start..rows {
                if let Some(cell) = cells.get_mut(usize::from(y).saturating_mul(usize::from(cols)).saturating_add(x)) {
                    *cell = true;
                }
            }
        }
    } else if !p.frame.is_empty() {
        for (cell, value) in cells.iter_mut().zip(&p.frame) {
            *cell = *value != 0;
        }
    } else {
        for &(x, y) in &text.lit {
            if let Some(x) = x.checked_sub(offset).filter(|x| *x < usize::from(cols))
                && let Some(cell) = cells.get_mut(y.saturating_mul(usize::from(cols)).saturating_add(x))
            {
                *cell = true;
            }
        }
    }
    cells
}

/// Inputs to [flip_dot_display].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct FlipDotDisplayProps {
    /// text.
    pub text: String,
    /// frame.
    pub frame: Vec<u8>,
    /// columns.
    pub columns: Vec<f32>,
    /// rows.
    pub rows: u16,
    /// cols.
    pub cols: Option<u16>,
    /// pitch.
    pub pitch: f32,
    /// overflow.
    pub overflow: FlipDotOverflow,
    /// sweep.
    pub sweep: FlipDotSweep,
    /// on flip.
    pub on_flip: Option<Callback<usize>>,
    /// label.
    pub label: String,
    /// face.
    pub face: Option<Color>,
    /// reduced motion.
    pub reduced_motion: Option<bool>,
    /// paused.
    pub paused: Bind<bool>,
    /// pause control.
    pub pause_control: bool,
}

impl Default for FlipDotDisplayProps {
    fn default() -> Self {
        Self {
            text: Default::default(),
            frame: Default::default(),
            columns: Default::default(),
            rows: 7,
            cols: Default::default(),
            pitch: 10.0,
            overflow: Default::default(),
            sweep: Default::default(),
            on_flip: Default::default(),
            label: Default::default(),
            face: Default::default(),
            reduced_motion: Default::default(),
            paused: Default::default(),
            pause_control: true,
        }
    }
}

impl FlipDotDisplayProps {
    /// Set text.
    #[must_use]
    pub fn text(mut self, value: String) -> Self {
        self.text = value;
        self
    }

    /// Set frame.
    #[must_use]
    pub fn frame(mut self, value: Vec<u8>) -> Self {
        self.frame = value;
        self
    }

    /// Set columns.
    #[must_use]
    pub fn columns(mut self, value: Vec<f32>) -> Self {
        self.columns = value;
        self
    }

    /// Set rows.
    #[must_use]
    pub fn rows(mut self, value: u16) -> Self {
        self.rows = value;
        self
    }

    /// Set cols.
    #[must_use]
    pub fn cols(mut self, value: Option<u16>) -> Self {
        self.cols = value;
        self
    }

    /// Set pitch.
    #[must_use]
    pub fn pitch(mut self, value: f32) -> Self {
        self.pitch = value;
        self
    }

    /// Set overflow.
    #[must_use]
    pub fn overflow(mut self, value: FlipDotOverflow) -> Self {
        self.overflow = value;
        self
    }

    /// Set sweep.
    #[must_use]
    pub fn sweep(mut self, value: FlipDotSweep) -> Self {
        self.sweep = value;
        self
    }

    /// Set the on flip callback.
    #[must_use]
    pub fn on_flip(mut self, callback: impl Fn(usize) + 'static) -> Self {
        self.on_flip = Some(Callback::new(callback));
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set face.
    #[must_use]
    pub fn face(mut self, value: Option<Color>) -> Self {
        self.face = value;
        self
    }

    /// Set reduced motion.
    #[must_use]
    pub fn reduced_motion(mut self, value: Option<bool>) -> Self {
        self.reduced_motion = value;
        self
    }

    /// Set paused.
    #[must_use]
    pub fn paused(mut self, value: Bind<bool>) -> Self {
        self.paused = value;
        self
    }

    /// Set pause control.
    #[must_use]
    pub fn pause_control(mut self, value: bool) -> Self {
        self.pause_control = value;
        self
    }
}

/// Set text and signal levels on a mechanical dot board.
pub fn flip_dot_display<M>(props: impl IntoValue<FlipDotDisplayProps, M>) -> Element {
    let props: Value<FlipDotDisplayProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let paused = once::use_model(data.with_untracked(|p| p.paused.clone()));
        let label = Computed::new(move || {
            data.with(|p| {
                if p.label.is_empty() {
                    p.text.clone()
                } else {
                    p.label.clone()
                }
            })
        });
        let text =
            Computed::new(move || data.with(|p| layout_pixel_text(&p.text.to_uppercase(), PixelFace::Lcd, 1, true, 0)));
        let cols = move || {
            data.with(|p| {
                p.cols
                    .unwrap_or_else(|| u16::try_from(text.with(|l| l.width)).unwrap_or(u16::MAX).max(28))
                    .clamp(1, 256)
            })
        };
        let rows = move || data.with(|p| p.rows.clamp(1, 64));
        let wide = move || text.with(|l| l.width).saturating_sub(usize::from(cols()));
        let still = move || data.with(|p| p.reduced_motion).unwrap_or_else(crate::motion::reduced);
        let loops = move || {
            data.with(|p| p.overflow == FlipDotOverflow::Scroll && p.frame.is_empty() && p.columns.is_empty())
                && wide() > 0
                && !still()
        };
        let seconds = elapsed(move || loops() && !paused.get().unwrap_or(false) && visible(), 80);
        let cells = Computed::new(move || {
            let extra = wide();
            let span = count_length(extra) * 0.08;
            let tick = (seconds() % (span * 2.0 + 1.6)) - 0.8;
            let at = if tick <= span {
                tick
            } else if tick <= span + 0.8 {
                span
            } else {
                span * 2.0 + 0.8 - tick
            };
            let offset = if loops() {
                usize::try_from(pixel_count((at / 0.08).floor().max(0.0)))
                    .unwrap_or(0)
                    .min(extra)
            } else {
                0
            };
            text.with(|text| data.with(|p| frame_at(p, text, cols(), offset)))
        });
        let from = Signal::new(Vec::<bool>::new());
        let delays = Signal::new(Vec::<f32>::new());
        let phase = tween(
            move || cells.get(),
            move || {
                if still() || paused.get().unwrap_or(false) {
                    0.0
                } else if loops() {
                    0.075
                } else {
                    0.37
                }
            },
            false,
        );
        gui::watch(
            move || cells.get(),
            move |next, old| {
                from.set(old.clone());
                let count = next
                    .iter()
                    .enumerate()
                    .filter(|(i, bit)| old.get(*i).copied().unwrap_or(false) != **bit)
                    .count();
                let sweep = data.with_untracked(|p| p.sweep);
                if !gui::untrack(loops) && !gui::untrack(still) {
                    let cols = usize::from(gui::untrack(cols));
                    delays.set(
                        next.iter()
                            .enumerate()
                            .map(|(i, bit)| {
                                if old.get(i).copied().unwrap_or(false) == *bit {
                                    0.0
                                } else if sweep == FlipDotSweep::Column {
                                    count_length(i.checked_rem(cols).unwrap_or(0)) / count_length(cols.max(1)) * 0.58
                                } else {
                                    narrow(gui::random::unit()) * 0.58
                                }
                            })
                            .collect(),
                    );
                }
                if count > 0 {
                    source.now(|p| {
                        if let Some(flip) = &p.on_flip {
                            flip.call(count);
                        }
                    });
                }
            },
        );
        let pitch = move || size(data.with(|p| p.pitch), 10.0).round().max(1.0);
        let width = move || f32::from(cols()) * pitch();
        let height = move || f32::from(rows()) * pitch();
        picture("flip-dot-display", move || label.get())
            .width(width)
            .height(height)
            .background(move || c.get().inset)
            .radius(move || c.get().radius.sm)
            .child(
                canvas(move || {
                    let t = phase();
                    let pitch = pitch();
                    let cols = usize::from(cols());
                    let ink = data.with(|p| p.face.unwrap_or_else(|| c.get().fg));
                    let off = c.get().fill_active;
                    cells.with(|cells| {
                        from.with(|from| {
                            delays.with(|delays| {
                                cells
                                    .iter()
                                    .enumerate()
                                    .map(|(index, &bit)| {
                                        let x =
                                            count_length(index.checked_rem(cols).unwrap_or(0)) * pitch + pitch * 0.5;
                                        let y =
                                            count_length(index.checked_div(cols).unwrap_or(0)) * pitch + pitch * 0.5;
                                        let old = from.get(index).copied().unwrap_or(bit);
                                        let delay = if loops() {
                                            0.0
                                        } else {
                                            delays.get(index).copied().unwrap_or(0.0)
                                        };
                                        let turn = if old == bit {
                                            1.0
                                        } else {
                                            unit((t - delay) / (1.0 - delay))
                                        };
                                        let face = if turn < 0.5 { old } else { bit };
                                        let band = (turn * std::f32::consts::PI).cos().abs().max(0.08);
                                        let r = pitch * 0.38;
                                        let paint = if face { ink } else { off };
                                        if band >= 0.98 {
                                            PathBuilder::circle(x, y, r).fill(paint)
                                        } else {
                                            PathBuilder::rect(x - r * band, y - r, 2.0 * r * band, 2.0 * r)
                                                .fill(paint.opacity(0.65 + 0.35 * band))
                                        }
                                    })
                                    .collect()
                            })
                        })
                    })
                })
                .width(width)
                .height(height)
                .aria_hidden(true),
            )
            .child(show(
                move || loops() && data.with(|p| p.pause_control),
                move || {
                    div().position(Position::Absolute).bottom(2.0).right(2.0).child(
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("flip-dot-display-pause")
                            .child(text_bound(move || {
                                if paused.get().unwrap_or(false) { "Play" } else { "Pause" }.into()
                            }))
                            .on_click(move |_| paused.set(!paused.get_untracked().unwrap_or(false))),
                    )
                },
            ))
    })
    .into_element()
}
