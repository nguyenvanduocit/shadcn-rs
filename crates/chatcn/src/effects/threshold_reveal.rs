//! Develop a decoded picture from its ink or light tones.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{elapsed, picture, size, tween, unit, visible};
use super::pixel_image::{EffectImageStatus, EffectRaster, corrected, grid, raster_cells};
use crate::data::parts::canvas;
use crate::observability::parts::row;
use crate::theme::use_chatcn;
use gui::component::{dynamic_view, show};
use gui::{Callback, Color, Div, Live, Role, Signal, div, image, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

/// Source of progress for a visual reveal.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum RevealProgress {
    /// Use the configured duration.
    #[default]
    Timed,
    /// Waiting for a meaningful number from the producer.
    Indeterminate,
    /// Fraction reported by the producer.
    Fraction(f32),
}

/// Drawing path selected by the caller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RevealRenderer {
    /// Choose the drawing path available in gui.
    #[default]
    Auto,
    /// Draw sampled cells on the retained canvas.
    Canvas,
    /// Use an opacity-based image handoff.
    Plain,
}

#[derive(Clone, Debug, PartialEq)]
struct Decoded(gui::ImageSource);
impl Eq for Decoded {}

/// Provide photo handling for decoded.
pub(super) fn photo(
    source: impl Fn() -> Option<EffectRaster> + 'static,
    width: impl Fn() -> f32 + Copy + 'static,
    height: impl Fn() -> f32 + Copy + 'static,
    alpha: impl Fn() -> f32 + Copy + 'static,
) -> Element {
    decoded_photo(move || source().and_then(|r| r.original()), width, height, alpha)
}

/// Provide decoded photo handling for decoded.
pub(super) fn decoded_photo(
    source: impl Fn() -> Option<gui::ImageSource> + 'static,
    width: impl Fn() -> f32 + Copy + 'static,
    height: impl Fn() -> f32 + Copy + 'static,
    alpha: impl Fn() -> f32 + Copy + 'static,
) -> Element {
    let decoded = Computed::new(move || source().map(Decoded));
    dynamic_view(
        move || decoded.get(),
        move |source| {
            source.as_ref().map(|source| {
                image(source.0.clone())
                    .width(width)
                    .height(height)
                    .aria_hidden(true)
                    .opacity(alpha)
            })
        },
    )
    .into_element()
}

/// Provide image error handling for decoded.
pub(super) fn image_error(
    name: &'static str,
    message: impl Fn() -> String + 'static,
    label: impl Fn() -> String + 'static,
    enabled: impl Fn() -> bool + 'static,
    retry: impl Fn() + 'static,
) -> Div {
    let label = std::rc::Rc::new(label);
    let retry = std::rc::Rc::new(retry);
    row(8.0)
        .named(name)
        .role(Role::Alert)
        .padding(8.0)
        .child(text_bound(message))
        .child(show(enabled, move || {
            let label = label.clone();
            let retry = retry.clone();
            button(ButtonVariant::Outline, ButtonSize::Sm)
                .named("effect-image-retry")
                .child(text_bound(move || label()))
                .on_click(move |_| retry())
        }))
}

/// Provide rise handling for decoded.
pub(super) fn rise(target: impl Fn() -> f32 + Clone + 'static) -> impl Fn() -> f32 + Copy {
    rise_in_session(target, || 0)
}

/// Provide rise in session handling for decoded.
pub(super) fn rise_in_session(
    target: impl Fn() -> f32 + Clone + 'static,
    session: impl Fn() -> u64 + 'static,
) -> impl Fn() -> f32 + Copy {
    let begin = Signal::new(0.0_f32);
    let peak = Signal::new(0.0_f32);
    let motion = tween(move || peak.get(), || crate::motion::FAST, false);
    let shown = Computed::new(move || {
        let x = begin.get();
        (peak.get() - x).mul_add(motion(), x)
    });
    let initial = target.clone();
    gui::component::on_mounted(move || {
        let p = unit(gui::untrack(initial));
        begin.set(p);
        peak.set(p);
    });
    gui::watch(
        move || (session(), target()),
        move |(session, next), (before, _)| {
            let next = unit(*next);
            if session != before {
                begin.set(next);
                peak.set(next);
            } else if next > peak.get_untracked() {
                begin.set(shown.get_untracked());
                peak.set(next);
            }
        },
    );
    move || shown.get()
}

/// Provide fade seconds handling for decoded.
pub(super) fn fade_seconds(regular: f32) -> f32 {
    if crate::motion::reduced() {
        crate::motion::FAST
    } else {
        regular
    }
}

/// Inputs to [threshold_reveal].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ThresholdRevealProps {
    /// image.
    pub image: Option<EffectRaster>,
    /// alt.
    pub alt: String,
    /// progress.
    pub progress: RevealProgress,
    /// revealed.
    pub revealed: bool,
    /// duration ms.
    pub duration_ms: u16,
    /// softness.
    pub softness: f32,
    /// ink.
    pub ink: Option<Color>,
    /// paper.
    pub paper: Option<Color>,
    /// contrast.
    pub contrast: f32,
    /// renderer.
    pub renderer: RevealRenderer,
    /// width.
    pub width: f32,
    /// aspect ratio.
    pub aspect_ratio: f32,
    /// offscreen.
    pub offscreen: bool,
    /// status.
    pub status: EffectImageStatus,
    /// on revealed.
    pub on_revealed: Option<Callback<()>>,
    /// on status change.
    pub on_status_change: Option<Callback<EffectImageStatus>>,
    /// on retry.
    pub on_retry: Option<Callback<()>>,
}

impl Default for ThresholdRevealProps {
    fn default() -> Self {
        Self {
            image: Default::default(),
            alt: Default::default(),
            progress: Default::default(),
            revealed: true,
            duration_ms: 1_600,
            softness: 0.025,
            ink: Default::default(),
            paper: Default::default(),
            contrast: 1.15,
            renderer: Default::default(),
            width: 350.0,
            aspect_ratio: 1.5,
            offscreen: Default::default(),
            status: Default::default(),
            on_revealed: Default::default(),
            on_status_change: Default::default(),
            on_retry: Default::default(),
        }
    }
}

impl ThresholdRevealProps {
    /// Set image.
    #[must_use]
    pub fn image(mut self, value: Option<EffectRaster>) -> Self {
        self.image = value;
        self
    }

    /// Set alt.
    #[must_use]
    pub fn alt(mut self, value: String) -> Self {
        self.alt = value;
        self
    }

    /// Set progress.
    #[must_use]
    pub fn progress(mut self, value: RevealProgress) -> Self {
        self.progress = value;
        self
    }

    /// Set revealed.
    #[must_use]
    pub fn revealed(mut self, value: bool) -> Self {
        self.revealed = value;
        self
    }

    /// Set duration ms.
    #[must_use]
    pub fn duration_ms(mut self, value: u16) -> Self {
        self.duration_ms = value;
        self
    }

    /// Set softness.
    #[must_use]
    pub fn softness(mut self, value: f32) -> Self {
        self.softness = value;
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

    /// Set contrast.
    #[must_use]
    pub fn contrast(mut self, value: f32) -> Self {
        self.contrast = value;
        self
    }

    /// Set renderer.
    #[must_use]
    pub fn renderer(mut self, value: RevealRenderer) -> Self {
        self.renderer = value;
        self
    }

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: f32) -> Self {
        self.width = value;
        self
    }

    /// Set aspect ratio.
    #[must_use]
    pub fn aspect_ratio(mut self, value: f32) -> Self {
        self.aspect_ratio = value;
        self
    }

    /// Set offscreen.
    #[must_use]
    pub fn offscreen(mut self, value: bool) -> Self {
        self.offscreen = value;
        self
    }

    /// Set status.
    #[must_use]
    pub fn status(mut self, value: EffectImageStatus) -> Self {
        self.status = value;
        self
    }

    /// Set the on revealed callback.
    #[must_use]
    pub fn on_revealed(mut self, callback: impl Fn(()) + 'static) -> Self {
        self.on_revealed = Some(Callback::new(callback));
        self
    }

    /// Set the on status change callback.
    #[must_use]
    pub fn on_status_change(mut self, callback: impl Fn(EffectImageStatus) + 'static) -> Self {
        self.on_status_change = Some(Callback::new(callback));
        self
    }

    /// Set the on retry callback.
    #[must_use]
    pub fn on_retry(mut self, callback: impl Fn(()) + 'static) -> Self {
        self.on_retry = Some(Callback::new(callback));
        self
    }
}

/// Develop a decoded picture from its ink or light tones.
pub fn threshold_reveal<M>(props: impl IntoValue<ThresholdRevealProps, M>) -> Element {
    let props: Value<ThresholdRevealProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let w = move || size(data.with(|p| p.width), 350.0);
        let h = move || w() / size(data.with(|p| p.aspect_ratio), 1.5);
        let status = move || {
            data.with(|p| {
                if p.status == EffectImageStatus::Error {
                    p.status
                } else if p.image.is_some() {
                    EffectImageStatus::Ready
                } else {
                    p.status
                }
            })
        };
        let complete = Signal::new(false);
        let sweep_at_limit = Signal::new(false);
        let target = move || {
            data.with(|p| match p.progress {
                RevealProgress::Fraction(n) => n,
                _ => 0.0,
            })
        };
        let reported = rise(target);
        let runs = move || {
            status() == EffectImageStatus::Ready
                && data.with(|p| p.revealed && !p.offscreen)
                && visible()
                && !crate::motion::reduced()
                && !complete.get()
                && !sweep_at_limit.get()
        };
        let clock = elapsed(
            move || runs() && data.with(|p| !matches!(p.progress, RevealProgress::Fraction(_))),
            32,
        );
        let progress = move || {
            data.with(|p| match p.progress {
                RevealProgress::Fraction(_) => reported(),
                RevealProgress::Timed if !p.revealed => 0.0,
                RevealProgress::Timed if crate::motion::reduced() || p.offscreen || !visible() => 1.0,
                RevealProgress::Timed => unit(clock() / (f32::from(p.duration_ms.max(1)) / 1_000.0)),
                RevealProgress::Indeterminate => (1.0 - (-clock() * 0.38).exp()) * 0.86,
            })
        };
        gui::watch(
            move || progress() >= 0.856 && data.with(|p| p.progress == RevealProgress::Indeterminate),
            move |limit, _| {
                if *limit {
                    sweep_at_limit.set(true);
                }
            },
        );
        gui::watch(
            move || data.with(|p| (p.image.clone(), p.progress == RevealProgress::Indeterminate)),
            move |_, _| sweep_at_limit.set(false),
        );
        let shown = move || progress() >= 1.0 && status() == EffectImageStatus::Ready;
        let fade = tween(shown, || fade_seconds(crate::motion::DISCLOSE), false);
        let notify = move |state| {
            source.now(|p| {
                if let Some(call) = &p.on_status_change {
                    call.call(state);
                }
            })
        };
        gui::component::on_mounted(move || notify(gui::untrack(status)));
        gui::watch(status, move |s, _| notify(*s));
        gui::watch(
            move || shown() && fade() >= 1.0,
            move |done, _| {
                if *done && !complete.get_untracked() {
                    complete.set(true);
                    source.now(|p| {
                        if let Some(call) = &p.on_revealed {
                            call.call(());
                        }
                    });
                }
            },
        );
        picture("threshold-reveal", move || data.with(|p| p.alt.clone()))
            .width(w)
            .height(h)
            .overflow(Overflow::Hidden)
            .background(move || data.with(|p| p.paper.unwrap_or_else(|| c.get().bg)))
            .aria_busy(move || !shown() && status() != EffectImageStatus::Error)
            .child(
                canvas(move || {
                    data.with(|p| {
                        let Some(input) = &p.image else { return Vec::new() };
                        if p.renderer == RevealRenderer::Plain || shown() && fade() >= 1.0 {
                            return Vec::new();
                        }
                        let tokens = c.get();
                        let t = progress();
                        let ink = p.ink.unwrap_or(tokens.fg);
                        let paper = p.paper.unwrap_or(tokens.bg);
                        raster_cells(input, grid(w(), h(), None, 3.0), |l, _, _| {
                            let l = corrected(l, p.contrast, 0.0, false);
                            let strength = if tokens.dark { l } else { 1.0 - l };
                            let edge = 1.0 - t;
                            let alpha = if t <= 0.0 {
                                0.0
                            } else if p.softness <= 0.0 {
                                f32::from(u8::from(strength >= edge))
                            } else {
                                unit((strength - edge) / p.softness + 0.5)
                            };
                            paper.mix_oklab(ink, alpha * strength)
                        })
                    })
                })
                .width(w)
                .height(h)
                .aria_hidden(true),
            )
            .child(div().position(Position::Absolute).left(0.0).top(0.0).child(photo(
                move || data.with(|p| p.image.clone()),
                w,
                h,
                move || {
                    if shown() {
                        fade()
                    } else if data.with(|p| p.renderer == RevealRenderer::Plain) {
                        progress()
                    } else {
                        0.0
                    }
                },
            )))
            .child(div().aria_live(Live::Polite).child(text_bound(move || {
                if complete.get() {
                    data.with(|p| format!("Image ready: {}", p.alt))
                } else {
                    String::new()
                }
            })))
            .child(show(
                move || status() == EffectImageStatus::Error,
                move || {
                    image_error(
                        "threshold-reveal-error",
                        || "Image unavailable. Reload the image to continue.".into(),
                        || "Reload".into(),
                        move || data.with(|p| p.on_retry.is_some()),
                        move || {
                            source.now(|p| {
                                if let Some(retry) = &p.on_retry {
                                    retry.call(());
                                }
                            })
                        },
                    )
                },
            ))
    })
    .into_element()
}
