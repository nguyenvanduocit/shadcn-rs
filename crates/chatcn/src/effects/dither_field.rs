//! Draw a pausable field of thresholded waves or pointer-centered ripples.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::denoise_placeholder::canvas_grid;
use super::dither_progress_placeholder::threshold_for;
use super::dither_video::DitherAlgorithm;
use super::line_draw_reveal::{elapsed, pause, picture, size, tween, unit, visible};
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::{Bind, Color, PathBuilder, Signal, div, text_bound};

/// Field sampled underneath the ordered threshold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DitherFieldMode {
    /// Layered, drifting terrain.
    Simplex,
    /// Curved cross-waves.
    #[default]
    Warp,
    /// Rings moving outward from a focus.
    Ripple,
}
fn field(mode: DitherFieldMode, x: f32, y: f32, t: f32, center: (f32, f32), scale: f32) -> f32 {
    let (x, y) = (x * scale, y * scale);
    match mode {
        DitherFieldMode::Simplex => {
            0.5 + 0.19 * (x * 6.3 + y * 4.5 + t * 0.53).sin()
                + 0.18 * (x * 8.1 - y * 6.2 - t * 0.84).cos()
                + 0.12 * (x * 12.9 + y * 10.2 + t * 0.23).sin()
        }
        DitherFieldMode::Warp => {
            0.5 + 0.48 * (x * 11.0 + (y * 7.1 + t * 0.69).sin() * 2.4 + (x * 3.6 - t * 0.48).cos()).sin()
        }
        DitherFieldMode::Ripple => {
            let (cx, cy) = (center.0 * scale, center.1 * scale);
            let distance = (x - cx).hypot(y - cy);
            0.5 + 0.47 * (distance * 24.0 - t * 4.0).cos()
        }
    }
}

/// Inputs to [dither_field].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct DitherFieldProps {
    /// mode.
    pub mode: DitherFieldMode,
    /// algorithm.
    pub algorithm: DitherAlgorithm,
    /// pixel size.
    pub pixel_size: f32,
    /// scale.
    pub scale: f32,
    /// density.
    pub density: f32,
    /// speed.
    pub speed: f32,
    /// fps.
    pub fps: u8,
    /// still.
    pub still: f32,
    /// follow pointer.
    pub follow_pointer: bool,
    /// paused.
    pub paused: Bind<bool>,
    /// pause control.
    pub pause_control: bool,
    /// label.
    pub label: String,
    /// ink.
    pub ink: Option<Color>,
    /// paper.
    pub paper: Option<Color>,
    /// width.
    pub width: f32,
    /// height.
    pub height: f32,
    /// caption.
    pub caption: String,
    /// offscreen.
    pub offscreen: bool,
}

impl Default for DitherFieldProps {
    fn default() -> Self {
        Self {
            mode: Default::default(),
            algorithm: DitherAlgorithm::Bayer4,
            pixel_size: 3.0,
            scale: 1.0,
            density: 0.5,
            speed: 1.0,
            fps: 24,
            still: 6.0,
            follow_pointer: true,
            paused: Default::default(),
            pause_control: true,
            label: "Dither field".into(),
            ink: Default::default(),
            paper: Default::default(),
            width: 360.0,
            height: 180.0,
            caption: Default::default(),
            offscreen: Default::default(),
        }
    }
}

impl DitherFieldProps {
    /// Set mode.
    #[must_use]
    pub fn mode(mut self, value: DitherFieldMode) -> Self {
        self.mode = value;
        self
    }

    /// Set algorithm.
    #[must_use]
    pub fn algorithm(mut self, value: DitherAlgorithm) -> Self {
        self.algorithm = value;
        self
    }

    /// Set pixel size.
    #[must_use]
    pub fn pixel_size(mut self, value: f32) -> Self {
        self.pixel_size = value;
        self
    }

    /// Set scale.
    #[must_use]
    pub fn scale(mut self, value: f32) -> Self {
        self.scale = value;
        self
    }

    /// Set density.
    #[must_use]
    pub fn density(mut self, value: f32) -> Self {
        self.density = value;
        self
    }

    /// Set speed.
    #[must_use]
    pub fn speed(mut self, value: f32) -> Self {
        self.speed = value;
        self
    }

    /// Set fps.
    #[must_use]
    pub fn fps(mut self, value: u8) -> Self {
        self.fps = value;
        self
    }

    /// Set still.
    #[must_use]
    pub fn still(mut self, value: f32) -> Self {
        self.still = value;
        self
    }

    /// Set follow pointer.
    #[must_use]
    pub fn follow_pointer(mut self, value: bool) -> Self {
        self.follow_pointer = value;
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

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set ink.
    #[must_use]
    pub fn ink(mut self, value: Option<Color>) -> Self {
        self.ink = value;
        self
    }

    /// Set paper.
    #[must_use]
    pub fn paper(mut self, value: Option<Color>) -> Self {
        self.paper = value;
        self
    }

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: f32) -> Self {
        self.width = value;
        self
    }

    /// Set height.
    #[must_use]
    pub fn height(mut self, value: f32) -> Self {
        self.height = value;
        self
    }

    /// Set caption.
    #[must_use]
    pub fn caption(mut self, value: String) -> Self {
        self.caption = value;
        self
    }

    /// Set offscreen.
    #[must_use]
    pub fn offscreen(mut self, value: bool) -> Self {
        self.offscreen = value;
        self
    }
}

/// Draw a pausable field of thresholded waves or pointer-centered ripples.
pub fn dither_field<M>(props: impl IntoValue<DitherFieldProps, M>) -> Element {
    let props: Value<DitherFieldProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let paused = once::use_model(data.with_untracked(|p| p.paused.clone()));
        let w = move || size(data.with(|p| p.width), 360.0);
        let h = move || size(data.with(|p| p.height), 180.0);
        let allowed =
            move || data.with(|p| p.speed.is_finite() && p.speed > 0.0 && !p.offscreen) && !crate::motion::reduced();
        let seconds = elapsed(move || allowed() && visible() && !paused.get().unwrap_or(false), 32);
        let paced = Computed::new(move || {
            data.with(|p| {
                if crate::motion::reduced() {
                    return p.still;
                }
                let fps = f32::from(p.fps.clamp(12, 30));
                (seconds() * fps).floor() / fps * p.speed
            })
        });
        let center = Signal::new((0.5_f32, 0.5_f32));
        let from = Signal::new((0.5_f32, 0.5_f32));
        let target = Signal::new((0.5_f32, 0.5_f32));
        let phase = tween(move || target.get(), || crate::motion::FAST, false);
        gui::watch(
            move || center.get(),
            move |next, _| {
                let (a, b) = from.get_untracked();
                let (x, y) = target.get_untracked();
                let t = gui::untrack(phase);
                from.set(((x - a).mul_add(t, a), (y - b).mul_add(t, b)));
                target.set(*next);
            },
        );
        let focus = Computed::new(move || {
            if crate::motion::reduced() {
                return (0.5, 0.5);
            }
            let (a, b) = from.get();
            let (x, y) = target.get();
            let t = phase();
            ((x - a).mul_add(t, a), (y - b).mul_add(t, b))
        });
        picture("dither-field", move || data.with(|p| p.label.clone()))
            .width(w)
            .height(h)
            .overflow(Overflow::Hidden)
            .on_pointer_move(move |ev| {
                if gui::untrack(allowed)
                    && !paused.get_untracked().unwrap_or(false)
                    && data.with_untracked(|p| p.follow_pointer && p.mode == DitherFieldMode::Ripple)
                {
                    center.set((
                        unit((ev.x - ev.bounds.x) / ev.bounds.width.max(1.0)),
                        unit((ev.y - ev.bounds.y) / ev.bounds.height.max(1.0)),
                    ));
                }
            })
            .child(
                canvas(move || {
                    data.with(|p| {
                        let (cols, rows, dx, dy) = canvas_grid(w(), h(), size(p.pixel_size, 3.0), 24_000);
                        let ink = p.ink.unwrap_or_else(|| c.get().fg);
                        let paper = p.paper.unwrap_or(Color::TRANSPARENT);
                        let t = paced.get();
                        let focus = focus.get();
                        let scale = size(p.scale, 1.0);
                        let mut figures = Vec::with_capacity(usize::from(cols).saturating_mul(usize::from(rows)));
                        for y in 0..rows {
                            for x in 0..cols {
                                let v = field(
                                    p.mode,
                                    f32::from(x) / f32::from(cols),
                                    f32::from(y) / f32::from(rows),
                                    t,
                                    focus,
                                    scale,
                                ) + unit(p.density)
                                    - 0.5;
                                let fill = if unit(v) >= threshold_for(p.algorithm, x, y, 0) {
                                    ink
                                } else {
                                    paper
                                };
                                figures
                                    .push(PathBuilder::rect(f32::from(x) * dx, f32::from(y) * dy, dx, dy).fill(fill));
                            }
                        }
                        figures
                    })
                })
                .width(w)
                .height(h)
                .aria_hidden(true),
            )
            .child(
                div()
                    .position(Position::Absolute)
                    .left(8.0)
                    .top(8.0)
                    .child(text_bound(move || data.with(|p| p.caption.clone()))),
            )
            .child(pause("dither-field-pause", paused, move || {
                allowed() && data.with(|p| p.pause_control)
            }))
    })
    .into_element()
}
