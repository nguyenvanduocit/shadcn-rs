//! Resolve an ordered print into a decoded photograph.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::denoise_placeholder::canvas_grid;
use super::line_draw_reveal::{elapsed, picture, size, tween, unit, visible};
use super::pixel_image::{EffectImageStatus, EffectRaster, corrected, ordered, raster_cells};
use super::threshold_reveal::{RevealProgress, RevealRenderer, image_error, photo, rise_in_session};
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Callback, Color, Div, Live, Signal, div, text_bound};

/// Lifecycle state emitted by the shared image reveal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageRevealStatus {
    /// Waiting for decoded pixels.
    Loading,
    /// Holding the opening frame.
    Ready,
    /// The transition is in progress.
    Revealing,
    /// The native color image is visible.
    Revealed,
    /// The source failed to decode.
    Error,
}

/// Inputs shared by the staged image effects.
#[derive(Clone, PartialEq)]
pub struct ImageReveal {
    /// The decoded source supplied by the host.
    pub image: Option<EffectRaster>,
    /// The image's accessible description.
    pub alt: String,
    /// Producer progress, indeterminate work, or timed playback.
    pub progress: RevealProgress,
    /// Whether timer mode can play.
    pub revealed: bool,
    /// Override the effect's timing.
    pub duration_ms: Option<u32>,
    /// Stable slot width.
    pub width: f32,
    /// Explicit height, if the slot is not aspect based.
    pub height: Option<f32>,
    /// Width divided by height.
    pub aspect_ratio: f32,
    /// Frame ground.
    pub paper: Option<Color>,
    /// Decode state for missing or failed images.
    pub status: EffectImageStatus,
    /// A new key plays the same decoded source again.
    pub replay_key: u64,
    /// Disable the polite completion announcement.
    pub announce: bool,
    /// Text to announce instead of the default.
    pub announcement: Option<String>,
    /// Explanation for a decode failure.
    pub error_text: String,
    /// Text shown on the retry control.
    pub retry_label: String,
    /// Reload action provided by the host.
    pub on_retry: Option<Callback<()>>,
    /// Once per completed reveal.
    pub on_revealed: Option<Callback<()>>,
    /// Decode and reveal transitions.
    pub on_status_change: Option<Callback<ImageRevealStatus>>,
    /// Host reports that the frame is outside its viewport.
    pub offscreen: bool,
    /// Bound the number of CPU-rendered cells.
    pub max_cells: usize,
}
impl Default for ImageReveal {
    fn default() -> Self {
        Self {
            image: None,
            alt: String::new(),
            progress: RevealProgress::Timed,
            revealed: true,
            duration_ms: None,
            width: 360.0,
            height: None,
            aspect_ratio: 1.5,
            paper: None,
            status: EffectImageStatus::Loading,
            replay_key: 0,
            announce: true,
            announcement: None,
            error_text: "Image unavailable. Reload the image to try again.".into(),
            retry_label: "Reload image".into(),
            on_retry: None,
            on_revealed: None,
            on_status_change: None,
            offscreen: false,
            max_cells: 24_000,
        }
    }
}
impl ImageReveal {
    /// Build a reveal from a decoded image and its description.
    #[must_use]
    pub fn decoded(image: Option<EffectRaster>, alt: impl Into<String>) -> Self {
        Self {
            image,
            alt: alt.into(),
            ..Self::default()
        }
    }
    /// Hold at an event-driven progress fraction.
    #[must_use]
    pub fn at(mut self, progress: f32) -> Self {
        self.progress = RevealProgress::Fraction(progress);
        self
    }
}

/// Reveal view for this component.
#[derive(Clone, Copy)]
pub(super) struct RevealView {
    /// The input for this record.
    pub input: Computed<ImageReveal>,
    /// Current progress, if available.
    pub progress: Computed<f32>,
    /// The running for this record.
    pub running: Computed<bool>,
}
impl RevealView {
    /// Provide width handling for reveal view.
    pub fn width(self) -> f32 {
        size(self.input.with(|p| p.width), 360.0)
    }
    /// Provide height handling for reveal view.
    pub fn height(self) -> f32 {
        self.input.with(|p| {
            p.height
                .filter(|height| height.is_finite() && *height > 0.0)
                .unwrap_or_else(|| self.width() / size(p.aspect_ratio, 1.5))
        })
    }
    /// Provide cells handling for reveal view.
    pub fn cells(self) -> usize {
        self.input.with(|p| p.max_cells)
    }
}

/// Provide reveal frame handling for reveal view.
pub(super) fn reveal_frame(
    name: &'static str,
    input: impl Fn() -> ImageReveal + Copy + 'static,
    live: impl Fn() -> ImageReveal + Copy + 'static,
    duration: u32,
    resolve: f32,
    build: impl FnOnce(RevealView) -> Element,
) -> Div {
    let c = use_chatcn();
    let input = Computed::new(input);
    let session = Signal::new(0_u64);
    let baseline = Signal::new(0.0_f32);
    let stopped = Signal::new(false);
    let announced = Signal::new(false);
    let active = move || {
        input.with(|p| {
            p.image.is_some()
                && p.status != EffectImageStatus::Error
                && !p.offscreen
                && match p.progress {
                    RevealProgress::Timed => p.revealed,
                    RevealProgress::Indeterminate => true,
                    RevealProgress::Fraction(_) => false,
                }
        }) && visible()
            && !crate::motion::reduced()
            && !stopped.get()
    };
    let time = elapsed(active, 25);
    let source_progress = move || {
        input.with(|p| {
            if let RevealProgress::Fraction(n) = p.progress {
                unit(n)
            } else {
                0.0
            }
        })
    };
    let reported = rise_in_session(source_progress, move || session.get());
    gui::watch(
        move || input.with(|p| (p.replay_key, p.image.clone())),
        move |_, _| {
            baseline.set(gui::untrack(time));
            session.update(|n| *n = n.saturating_add(1));
            stopped.set(false);
            announced.set(false);
        },
    );
    let raw = Computed::new(move || {
        input.with(|p| {
            let elapsed = (time() - baseline.get()).max(0.0);
            match p.progress {
                RevealProgress::Fraction(_) => reported(),
                RevealProgress::Timed if !p.revealed => 0.0,
                RevealProgress::Timed if crate::motion::reduced() => 1.0,
                RevealProgress::Timed => unit(
                    elapsed * 1_000.0 / super::line_draw_reveal::count_float(p.duration_ms.unwrap_or(duration).max(1)),
                ),
                RevealProgress::Indeterminate => (elapsed * 0.11).min(0.86),
            }
        })
    });
    gui::watch(
        move || raw.get() >= 1.0 || input.with(|p| p.progress == RevealProgress::Indeterminate) && raw.get() >= 0.86,
        move |done, _| {
            if *done {
                stopped.set(true);
            }
        },
    );
    let available = move || input.with(|p| p.image.is_some() && p.status != EffectImageStatus::Error);
    let finish = move || available() && raw.get() >= 1.0;
    let reduce_fade = tween(finish, || crate::motion::DISCLOSE, false);
    let alpha = move || {
        if !available() {
            return 0.0;
        }
        if crate::motion::reduced() {
            return if finish() { reduce_fade() } else { 0.0 };
        }
        if raw.get() >= 1.0 {
            1.0
        } else if resolve >= 1.0 {
            0.0
        } else {
            unit((raw.get() - resolve) / (1.0 - resolve))
        }
    };
    let done = move || finish() && alpha() >= 1.0;
    let stage = move || {
        if input.with(|p| p.status == EffectImageStatus::Error) {
            ImageRevealStatus::Error
        } else if !available() {
            ImageRevealStatus::Loading
        } else if done() {
            ImageRevealStatus::Revealed
        } else if raw.get() > 0.0 {
            ImageRevealStatus::Revealing
        } else {
            ImageRevealStatus::Ready
        }
    };
    let report = move || {
        if !announced.get_untracked() {
            announced.set(true);
            if let Some(call) = live().on_revealed {
                call.call(());
            }
        }
    };
    gui::component::on_mounted(move || {
        if let Some(call) = live().on_status_change {
            call.call(gui::untrack(stage));
        }
        if gui::untrack(done) {
            report();
        }
    });
    gui::watch(stage, move |s, _| {
        if let Some(call) = live().on_status_change {
            call.call(*s);
        }
    });
    gui::watch(
        move || (done(), session.get()),
        move |(done, _), _| {
            if *done {
                report();
            }
        },
    );
    let visual = Computed::new(move || if crate::motion::reduced() { 0.0 } else { raw.get() });
    let running = Computed::new(move || available() && !done());
    let view = RevealView {
        input,
        progress: visual,
        running,
    };
    let (w, h) = (move || view.width(), move || view.height());
    picture(name, move || input.with(|p| p.alt.clone()))
        .width(w)
        .height(h)
        .overflow(Overflow::Hidden)
        .background(move || input.with(|p| p.paper.unwrap_or_else(|| c.get().bg)))
        .aria_busy(move || !matches!(stage(), ImageRevealStatus::Revealed | ImageRevealStatus::Error))
        .child(build(view))
        .child(div().position(Position::Absolute).left(0.0).top(0.0).child(photo(
            move || input.with(|p| p.image.clone()),
            w,
            h,
            alpha,
        )))
        .child(show(
            move || stage() == ImageRevealStatus::Error,
            move || {
                image_error(
                    "image-reveal-error",
                    move || input.with(|p| p.error_text.clone()),
                    move || input.with(|p| p.retry_label.clone()),
                    move || input.with(|p| p.on_retry.is_some()),
                    move || {
                        if let Some(retry) = live().on_retry {
                            retry.call(());
                        }
                    },
                )
            },
        ))
        .child(div().aria_live(Live::Polite).child(text_bound(move || {
            if done() && announced.get() && input.with(|p| p.announce) {
                input.with(|p| {
                    p.announcement
                        .clone()
                        .unwrap_or_else(|| format!("Image ready: {}", p.alt))
                })
            } else {
                String::new()
            }
        })))
}

/// Inputs to [dither_reveal].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct DitherRevealProps {
    /// reveal.
    pub reveal: ImageReveal,
    /// pixel size.
    pub pixel_size: f32,
    /// ink.
    pub ink: Option<Color>,
    /// contrast.
    pub contrast: f32,
    /// renderer.
    pub renderer: RevealRenderer,
}

impl Default for DitherRevealProps {
    fn default() -> Self {
        Self {
            reveal: Default::default(),
            pixel_size: 2.0,
            ink: Default::default(),
            contrast: 1.1,
            renderer: Default::default(),
        }
    }
}

impl DitherRevealProps {
    /// Set reveal.
    #[must_use]
    pub fn reveal(mut self, value: ImageReveal) -> Self {
        self.reveal = value;
        self
    }

    /// Set pixel size.
    #[must_use]
    pub fn pixel_size(mut self, value: f32) -> Self {
        self.pixel_size = value;
        self
    }

    /// Set ink.
    #[must_use]
    pub fn ink(mut self, value: Option<Color>) -> Self {
        self.ink = value;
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
}

/// Resolve an ordered print into a decoded photograph.
pub fn dither_reveal<M>(props: impl IntoValue<DitherRevealProps, M>) -> Element {
    let props: Value<DitherRevealProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        reveal_frame(
            "dither-reveal",
            move || data.with(|p| p.reveal.clone()),
            move || source.now(|p| p.reveal.clone()),
            1_800,
            0.60,
            move |view| {
                let band = Computed::new(move || {
                    let t = view.progress.get();
                    if t < 0.32 {
                        (1_u8, (unit(t / 0.32) * 64.0).floor() / 64.0)
                    } else if t < 0.46 {
                        (3, 1.0)
                    } else {
                        (7, 1.0)
                    }
                });
                canvas(move || {
                    data.with(|p| {
                        if !view.running.get() || p.renderer == RevealRenderer::Plain {
                            return Vec::new();
                        }
                        let Some(raster) = &p.reveal.image else {
                            return Vec::new();
                        };
                        let (levels, sweep) = band.get();
                        let half = f32::from(levels);
                        let tokens = c.get();
                        let paper = p.reveal.paper.unwrap_or(tokens.bg);
                        let ink = p.ink.unwrap_or(tokens.fg);
                        raster_cells(
                            raster,
                            canvas_grid(view.width(), view.height(), size(p.pixel_size, 2.0), view.cells()),
                            |gray, x, y| {
                                let threshold = ordered(x, y, 8);
                                if threshold > sweep {
                                    return paper;
                                }
                                let gray = corrected(gray, p.contrast, 0.0, tokens.dark);
                                let step = unit((gray * half + threshold).floor() / half);
                                ink.mix_oklab(paper, step)
                            },
                        )
                    })
                })
                .width(move || view.width())
                .height(move || view.height())
                .aria_hidden(true)
                .into_element()
            },
        )
    })
    .into_element()
}
