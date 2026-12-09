//! Resolve a noisy generation preview into the finished frame.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::dissolve_transition::grain_at;
use super::line_draw_reveal::{count_float, elapsed, pause, picture, pixel_count, size, tween, unit, visible};
use super::pixel_image::{EffectRaster, grid};
use super::threshold_reveal::{fade_seconds, image_error, photo, rise_in_session};
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Bind, Callback, Color, Div, Live, PathBuilder, Role, Signal, div, text_bound};

/// State of an image generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageGenerationStatus {
    /// A selection or original is waiting for a request.
    Idle,
    /// Work is in progress.
    Generating,
    /// The final image is decoded.
    Done,
    /// The job failed.
    Error,
}

/// Shared inputs for effects driven by an image generation service.
#[derive(Clone, PartialEq)]
pub struct ImageGeneration {
    /// Distinguishes successive jobs in the same slot.
    pub id: u64,
    /// Decoded final image.
    pub image: Option<EffectRaster>,
    /// Accessible name of the finished image.
    pub alt: String,
    /// Explicit producer status, when known.
    pub status: Option<ImageGenerationStatus>,
    /// Current sampler step.
    pub step: Option<u32>,
    /// Total number of sampler steps.
    pub total_steps: Option<u32>,
    /// Producer fraction.
    pub progress: Option<f32>,
    /// Reserved width.
    pub width: f32,
    /// Width over height.
    pub aspect_ratio: f32,
    /// Optional status chip label.
    pub label: String,
    /// Show the visual status label.
    pub show_status: bool,
    /// Failure explanation.
    pub error_message: String,
    /// Retry the failed job.
    pub on_retry: Option<Callback<()>>,
    /// Called once after the final frame is visible.
    pub on_revealed: Option<Callback<()>>,
    /// Caller has scrolled the frame out of view.
    pub offscreen: bool,
    /// Upper bound on the number of sampled cells.
    pub max_cells: usize,
}
impl Default for ImageGeneration {
    fn default() -> Self {
        Self {
            id: 0,
            image: None,
            alt: String::new(),
            status: None,
            step: None,
            total_steps: None,
            progress: None,
            width: 360.0,
            aspect_ratio: 1.5,
            label: String::new(),
            show_status: true,
            error_message: "Generation failed. Try again.".into(),
            on_retry: None,
            on_revealed: None,
            offscreen: false,
            max_cells: 20_000,
        }
    }
}
impl ImageGeneration {
    /// Provide state handling for image generation.
    pub(super) fn state(&self) -> ImageGenerationStatus {
        self.status.unwrap_or(if self.image.is_some() {
            ImageGenerationStatus::Done
        } else {
            ImageGenerationStatus::Generating
        })
    }
    /// Read the producer's progress, preferring measured sampler steps.
    #[must_use]
    pub fn reported_progress(&self) -> Option<f32> {
        self.step
            .zip(self.total_steps)
            .filter(|(_, total)| *total > 0)
            .map(|(step, total)| unit(count_float(step) / count_float(total)))
            .or_else(|| self.progress.map(unit))
    }
}

/// Generation clock for this component.
#[derive(Clone, Copy)]
pub(super) struct GenerationClock {
    /// Current progress, if available.
    pub progress: Computed<f32>,
    /// The ready for this record.
    pub ready: Computed<bool>,
    /// The alpha for this record.
    pub alpha: Computed<f32>,
    /// The announced for this record.
    pub announced: Signal<bool>,
}
/// Provide generation clock handling for generation clock.
pub(super) fn generation_clock(
    job: impl Fn() -> ImageGeneration + Copy + 'static,
    read_live: impl Fn() -> ImageGeneration + Copy + 'static,
    fade: f32,
) -> GenerationClock {
    let peak = Signal::new(0.0_f32);
    let settled = Signal::new(true);
    let announced = Signal::new(false);
    let initialized = Signal::new(false);
    let serial = Signal::new(0_u64);
    let ready = Computed::new(move || {
        let p = job();
        p.state() == ImageGenerationStatus::Done && p.image.is_some()
    });
    let show = move || ready.get();
    let ready_transition = tween(
        move || serial.get(),
        move || if job().offscreen { 0.0 } else { fade_seconds(fade) },
        false,
    );
    let ready_alpha = Computed::new(move || if ready.get() { ready_transition() } else { 0.0 });
    let report = move || {
        announced.set(true);
        let job = read_live();
        if let Some(done) = &job.on_revealed {
            done.call(());
        }
    };
    gui::component::on_mounted(move || {
        let p = gui::untrack(job);
        initialized.set(true);
        settled.set(false);
        peak.set(p.reported_progress().unwrap_or(0.0));
    });
    let session = Signal::new(0_u64);
    let baseline = Signal::new(0.0_f32);
    let elapsed = elapsed(
        move || {
            let p = job();
            p.state() == ImageGenerationStatus::Generating
                && p.reported_progress().is_none()
                && !p.offscreen
                && visible()
                && !crate::motion::reduced()
                && !settled.get()
        },
        125,
    );
    let reported = rise_in_session(move || peak.get(), move || session.get());
    gui::watch(
        move || {
            let p = job();
            (p.id, p.state(), p.reported_progress())
        },
        move |next, prev| {
            if next.0 != prev.0
                || next.1 == ImageGenerationStatus::Generating && prev.1 != ImageGenerationStatus::Generating
            {
                baseline.set(gui::untrack(elapsed));
                peak.set(next.2.unwrap_or(0.0));
                session.update(|s| *s = s.saturating_add(1));
                announced.set(false);
                settled.set(false);
            } else if let Some(next) = next.2 {
                peak.set(peak.get_untracked().max(next));
            }
        },
    );
    gui::watch(show, move |ready, _| {
        if *ready && initialized.get_untracked() {
            if gui::untrack(crate::motion::reduced) || gui::untrack(|| job().offscreen) || !gui::untrack(visible) {
                report();
            } else {
                serial.update(|s| *s = s.saturating_add(1));
            }
        }
    });
    gui::watch(
        move || ready_alpha.get() >= 1.0,
        move |yes, _| {
            if *yes && !announced.get_untracked() {
                report();
            }
        },
    );
    let creep = Computed::new(move || ((elapsed() - baseline.get()).max(0.0) * 0.041).min(0.83));
    gui::watch(
        move || creep.get() >= 0.83,
        move |done, _| {
            if *done {
                settled.set(true);
            }
        },
    );
    let progress = Computed::new(move || {
        if ready.get() {
            1.0
        } else if job().reported_progress().is_some() {
            reported()
        } else {
            creep.get()
        }
    });
    GenerationClock {
        progress,
        ready,
        alpha: ready_alpha,
        announced,
    }
}

/// Provide canvas grid handling for generation clock.
pub(super) fn canvas_grid(w: f32, h: f32, pitch: f32, budget: usize) -> (u16, u16, f32, f32) {
    let min = (w * h / super::line_draw_reveal::count_length(budget.clamp(1, 262_144))).sqrt();
    grid(w, h, None, pitch.max(min))
}

/// Provide job chrome handling for generation clock.
pub(super) fn job_chrome(
    job: impl Fn() -> ImageGeneration + Copy + 'static,
    read_live: impl Fn() -> ImageGeneration + Copy + 'static,
    clock: GenerationClock,
    fallback: &'static str,
    detail: impl Fn() -> String + Copy + 'static,
) -> Div {
    let c = use_chatcn();
    let pending = move || job().state() == ImageGenerationStatus::Generating;
    div()
        .position(Position::Absolute)
        .left(8.0)
        .right(8.0)
        .bottom(7.0)
        .child(show(pending, move || {
            div()
                .role(Role::ProgressIndicator)
                .aria_label(move || Some(fallback.into()))
                .aria_value_range(move || {
                    let j = job();
                    let fraction = j.reported_progress().map(|_| f64::from(clock.progress.get()) * 100.0);
                    gui::ValueRange::default()
                        .min(0.0)
                        .max(100.0)
                        .now(fraction)
                        .text(Some(detail()))
                })
                .child(show(
                    move || job().show_status,
                    move || {
                        div()
                            .aria_hidden(true)
                            .padding(5.0)
                            .background(move || c.get().card.opacity(0.94))
                            .radius(move || c.get().radius.sm)
                            .child(text_bound(move || {
                                let label = job().label;
                                let label = if label.is_empty() { fallback } else { &label };
                                format!("{label} · {}", detail())
                            }))
                    },
                ))
        }))
        .child(show(
            move || job().state() == ImageGenerationStatus::Error,
            move || {
                image_error(
                    "image-generation-error",
                    move || job().error_message,
                    || "Retry".into(),
                    move || job().on_retry.is_some(),
                    move || {
                        if let Some(retry) = read_live().on_retry {
                            retry.call(());
                        }
                    },
                )
            },
        ))
        .child(div().aria_live(Live::Polite).child(text_bound(move || {
            if clock.announced.get() {
                format!("Image ready: {}", job().alt)
            } else {
                String::new()
            }
        })))
}
/// Provide job detail handling for generation clock.
pub(super) fn job_detail(job: &ImageGeneration, progress: f32) -> String {
    if let Some((step, total)) = job.step.zip(job.total_steps).filter(|(_, total)| *total > 0) {
        format!("Step {} of {total}", step.min(total))
    } else if job.reported_progress().is_some() {
        format!("{:.0}%", unit(progress) * 100.0)
    } else {
        "Working".into()
    }
}
/// Provide haze handling for generation clock.
pub(super) fn haze(x: f32, y: f32, seed: u32) -> f32 {
    unit(0.55 + 0.22 * (x * 9.6 + y * 5.1 + count_float(seed % 119) * 0.37).sin() + 0.17 * (x * 5.5 - y * 11.5).cos())
}

/// Inputs to [denoise_placeholder].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct DenoisePlaceholderProps {
    /// job.
    pub job: ImageGeneration,
    /// preview.
    pub preview: Option<EffectRaster>,
    /// seed.
    pub seed: u32,
    /// grain.
    pub grain: f32,
    /// ink.
    pub ink: Option<Color>,
    /// paper.
    pub paper: Option<Color>,
    /// paused.
    pub paused: Bind<bool>,
    /// pause control.
    pub pause_control: bool,
}

impl Default for DenoisePlaceholderProps {
    fn default() -> Self {
        Self {
            job: Default::default(),
            preview: Default::default(),
            seed: 1,
            grain: 2.0,
            ink: Default::default(),
            paper: Default::default(),
            paused: Default::default(),
            pause_control: true,
        }
    }
}

impl DenoisePlaceholderProps {
    /// Set job.
    #[must_use]
    pub fn job(mut self, value: ImageGeneration) -> Self {
        self.job = value;
        self
    }

    /// Set preview.
    #[must_use]
    pub fn preview(mut self, value: Option<EffectRaster>) -> Self {
        self.preview = value;
        self
    }

    /// Set seed.
    #[must_use]
    pub fn seed(mut self, value: u32) -> Self {
        self.seed = value;
        self
    }

    /// Set grain.
    #[must_use]
    pub fn grain(mut self, value: f32) -> Self {
        self.grain = value;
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

/// Resolve a noisy generation preview into the finished frame.
pub fn denoise_placeholder<M>(props: impl IntoValue<DenoisePlaceholderProps, M>) -> Element {
    let props: Value<DenoisePlaceholderProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let job = move || data.with(|p| p.job.clone());
        let live = move || source.now(|p| p.job.clone());
        let progress = generation_clock(job, live, 0.5);
        let paused = once::use_model(data.with_untracked(|p| p.paused.clone()));
        let w = move || size(job().width, 360.0);
        let h = move || w() / size(job().aspect_ratio, 1.5);
        let time = elapsed(
            move || {
                job().state() == ImageGenerationStatus::Generating
                    && !job().offscreen
                    && visible()
                    && !crate::motion::reduced()
                    && !paused.get().unwrap_or(false)
            },
            42,
        );
        picture("denoise-placeholder", move || job().alt)
            .width(w)
            .height(h)
            .overflow(Overflow::Hidden)
            .aria_busy(move || job().state() == ImageGenerationStatus::Generating)
            .background(move || data.with(|p| p.paper.unwrap_or_else(|| c.get().inset)))
            .child(
                canvas(move || {
                    data.with(|p| {
                        if progress.ready.get() && progress.alpha.get() >= 1.0 {
                            return Vec::new();
                        }
                        let (w, h) = (w(), h());
                        let (cols, rows, dx, dy) = canvas_grid(w, h, size(p.grain, 2.0), p.job.max_cells);
                        let t = progress.progress.get();
                        let tick = if crate::motion::reduced() {
                            pixel_count(t * 128.0)
                        } else {
                            pixel_count(time() * 24.0)
                        };
                        let ink = p.ink.unwrap_or_else(|| c.get().fg_subtle);
                        let bg = p.paper.unwrap_or_else(|| c.get().inset);
                        let mut cells = Vec::with_capacity(usize::from(cols).saturating_mul(usize::from(rows)));
                        for y in 0..rows {
                            for x in 0..cols {
                                let (u, v) = (f32::from(x) / f32::from(cols), f32::from(y) / f32::from(rows));
                                let base = p
                                    .preview
                                    .as_ref()
                                    .map_or_else(|| haze(u, v, p.seed), |frame| frame.cell(x, y, cols, rows));
                                let noise = grain_at(x, y, p.seed.wrapping_add(tick));
                                let shade = unit((base - 0.5).mul_add(t, 0.5) + (noise - 0.5) * (1.0 - t) * 0.93);
                                cells.push(
                                    PathBuilder::rect(f32::from(x) * dx, f32::from(y) * dy, dx, dy)
                                        .fill(ink.mix_oklab(bg, shade)),
                                );
                            }
                        }
                        cells
                    })
                })
                .width(w)
                .height(h)
                .aria_hidden(true),
            )
            .child(div().position(Position::Absolute).left(0.0).top(0.0).child(photo(
                move || job().image,
                w,
                h,
                move || progress.alpha.get(),
            )))
            .child(job_chrome(job, live, progress, "Developing", move || {
                job_detail(&job(), progress.progress.get())
            }))
            .child(pause("denoise-placeholder-pause", paused, move || {
                data.with(|p| p.pause_control)
                    && job().state() == ImageGenerationStatus::Generating
                    && !crate::motion::reduced()
            }))
    })
    .into_element()
}
