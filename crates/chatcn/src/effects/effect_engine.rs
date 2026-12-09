//! Render retained effect cells from a shared, pausable frame clock.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{count_float, elapsed, pause, picture, pixel_count, size, tween, unit, visible};
use super::pixel_image::ordered;
use super::threshold_reveal::rise;
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::{Bind, Color, Figure, PathBuilder, Signal, div, text_bound};

/// Device-aligned dimensions and the sampling ratio that fits the pixel budget.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectBackingStore {
    /// Width in backing pixels.
    pub width: u32,
    /// Height in backing pixels.
    pub height: u32,
    /// Backing pixels per logical pixel.
    pub ratio: f32,
}

/// Fit a backing surface within the requested pixel budget.
#[must_use]
pub fn fit_effect_backing_store(width: f32, height: f32, dpr: f32, max_pixels: u32) -> EffectBackingStore {
    let (width, height) = (size(width, 1.0), size(height, 1.0));
    let dpr = size(dpr, 1.0).min(2.0);
    let budget = max_pixels.max(1);
    let pixels = f64::from(width) * f64::from(height) * f64::from(dpr).powi(2);
    let divider = (pixels / f64::from(budget)).sqrt().ceil().max(1.0);
    let ratio = crate::observability::parts::narrow(f64::from(dpr) / divider);
    let mut w = pixel_count((width * ratio).floor()).clamp(1, budget);
    let mut h = pixel_count((height * ratio).floor()).clamp(1, budget);
    if u64::from(w) * u64::from(h) > u64::from(budget) {
        if w >= h {
            w = (budget / h).max(1);
        } else {
            h = (budget / w).max(1);
        }
    }
    EffectBackingStore {
        width: w,
        height: h,
        ratio,
    }
}

/// Convert a logical cell pitch to a whole number of backing pixels.
#[must_use]
pub fn effect_cell_pixels(pitch: f32, store: EffectBackingStore) -> u32 {
    pixel_count((size(pitch, 1.0) * store.ratio).round()).max(1)
}

/// Read effect ink and paper inside the active theme.
pub fn use_effect_colors(
    ink: impl Fn() -> Option<Color> + 'static,
    paper: impl Fn() -> Option<Color> + 'static,
) -> Computed<(Color, Color)> {
    let c = use_chatcn();
    Computed::new(move || {
        let t = c.get();
        (ink().unwrap_or(t.fg), paper().unwrap_or(t.bg))
    })
}

/// Create an owned clock shared by the effects that use the returned value.
pub fn use_effect_clock(active: impl Fn() -> bool + Clone + 'static, fps: u8, still: f32) -> impl Fn() -> f32 + Copy {
    let interval = 1_000_u64.checked_div(u64::from(fps.clamp(1, 60))).unwrap_or(42);
    let time = elapsed(move || active() && visible() && !crate::motion::reduced(), interval);
    move || if crate::motion::reduced() { still } else { time() }
}

/// Follow producer progress and drift gently through silence without declaring completion.
pub fn use_effect_progress(
    reported: impl Fn() -> Option<f32> + Copy + 'static,
    done: impl Fn() -> bool + Copy + 'static,
    expected_ms: u32,
) -> impl Fn() -> f32 + Copy {
    effect_progress_while(reported, done, expected_ms, || true)
}

fn effect_progress_while(
    reported: impl Fn() -> Option<f32> + Copy + 'static,
    done: impl Fn() -> bool + Copy + 'static,
    expected_ms: u32,
    active: impl Fn() -> bool + Copy + 'static,
) -> impl Fn() -> f32 + Copy {
    let accepted = Signal::new(0.0_f32);
    let floor = Signal::new(0.0_f32);
    let baseline = Signal::new(0.0_f32);
    let finished = Signal::new(false);
    let from = Signal::new(0.0_f32);
    let elapsed = use_effect_clock(move || active() && !done() && !finished.get(), 8, 0.0);
    let actual = rise(move || accepted.get());
    let duration = count_float(expected_ms.max(1)) / 1_000.0;
    let drifted = Computed::new(move || {
        let t = (elapsed() - baseline.get()).max(0.0);
        let start = actual().max(floor.get()).min(0.95);
        let limit = if reported().is_some() { 0.95 } else { 0.90 };
        start + (limit - start).max(0.0) * (t / duration).clamp(0.0, 1.0)
    });
    gui::component::on_mounted(move || accepted.set(gui::untrack(reported).map_or(0.0, unit).min(0.95)));
    gui::watch(reported, move |next, _| {
        if let Some(next) = *next {
            let current = drifted.get_untracked();
            floor.set(current);
            accepted.set(unit(next).max(current).min(0.95));
            baseline.set(gui::untrack(elapsed));
            finished.set(false);
        }
    });
    gui::watch(
        move || drifted.get() >= (if reported().is_some() { 0.95 } else { 0.90 }),
        move |full, _| {
            if *full {
                finished.set(true);
            }
        },
    );
    gui::watch(done, move |done, _| {
        if *done {
            from.set(drifted.get_untracked());
        }
    });
    let finish = tween(done, || 0.3, false);
    move || {
        if done() {
            (1.0 - from.get()).mul_add(finish(), from.get())
        } else {
            drifted.get()
        }
    }
}

/// Create a retained effect drawing. Its dependencies are read only by the drawing phase.
pub fn create_effect_drawing(
    figures: impl Fn() -> Vec<Figure> + 'static,
    width: impl Fn() -> f32 + 'static,
    height: impl Fn() -> f32 + 'static,
) -> Element {
    canvas(figures)
        .width(width)
        .height(height)
        .aria_hidden(true)
        .into_element()
}

/// Inputs to [effect_engine].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct EffectEngineProps {
    /// progress.
    pub progress: Option<f32>,
    /// done.
    pub done: bool,
    /// paused.
    pub paused: Bind<bool>,
    /// speed.
    pub speed: f32,
    /// label.
    pub label: String,
    /// width.
    pub width: f32,
    /// height.
    pub height: f32,
    /// max pixels.
    pub max_pixels: u32,
    /// dpr.
    pub dpr: f32,
    /// offscreen.
    pub offscreen: bool,
}

impl Default for EffectEngineProps {
    fn default() -> Self {
        Self {
            progress: Default::default(),
            done: Default::default(),
            paused: Default::default(),
            speed: 1.0,
            label: "Effect runtime preview".into(),
            width: 384.0,
            height: 160.0,
            max_pixels: 1_500_000,
            dpr: 1.0,
            offscreen: Default::default(),
        }
    }
}

impl EffectEngineProps {
    /// Set progress.
    #[must_use]
    pub fn progress(mut self, value: Option<f32>) -> Self {
        self.progress = value;
        self
    }

    /// Set done.
    #[must_use]
    pub fn done(mut self, value: bool) -> Self {
        self.done = value;
        self
    }

    /// Set paused.
    #[must_use]
    pub fn paused(mut self, value: Bind<bool>) -> Self {
        self.paused = value;
        self
    }

    /// Set speed.
    #[must_use]
    pub fn speed(mut self, value: f32) -> Self {
        self.speed = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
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

    /// Set max pixels.
    #[must_use]
    pub fn max_pixels(mut self, value: u32) -> Self {
        self.max_pixels = value;
        self
    }

    /// Set dpr.
    #[must_use]
    pub fn dpr(mut self, value: f32) -> Self {
        self.dpr = value;
        self
    }

    /// Set offscreen.
    #[must_use]
    pub fn offscreen(mut self, value: bool) -> Self {
        self.offscreen = value;
        self
    }
}

/// Render retained effect cells from a shared, pausable frame clock.
pub fn effect_engine<M>(props: impl IntoValue<EffectEngineProps, M>) -> Element {
    let props: Value<EffectEngineProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let colors = use_effect_colors(|| None, || None);
        let paused = once::use_model(data.with_untracked(|p| p.paused.clone()));
        let active = move || {
            !paused.get().unwrap_or(false) && data.with(|p| !p.offscreen && p.speed.is_finite() && p.speed > 0.0)
        };
        let clock = use_effect_clock(active, 24, 1.5);
        let progress = effect_progress_while(
            move || data.with(|p| p.progress),
            move || data.with(|p| p.done),
            8_000,
            active,
        );
        let w = move || size(data.with(|p| p.width), 384.0);
        let h = move || size(data.with(|p| p.height), 160.0);
        let store = Computed::new(move || data.with(|p| fit_effect_backing_store(w(), h(), p.dpr, p.max_pixels)));
        picture("effect-engine", move || data.with(|p| p.label.clone()))
            .width(w)
            .height(h)
            .background(move || colors.get().1)
            .child(create_effect_drawing(
                move || {
                    let (ink, paper) = colors.get();
                    let phase = clock() * data.with(|p| p.speed);
                    let progress = progress();
                    let (dx, dy) = (w() / 8.0, h() / 5.0);
                    let extent = store.get();
                    let pitch = (count_float(effect_cell_pixels(3.0, extent)) / extent.ratio.max(0.001)).max(1.0);
                    let mut out = Vec::new();
                    for y in 0_u16..5 {
                        for x in 0_u16..8 {
                            let (a, b) = (f32::from(x) * dx + 2.0, f32::from(y) * dy + 2.0);
                            let tone = 0.5 + 0.48 * (f32::from(x) * 0.61 + f32::from(y) * 0.87 + phase).sin();
                            let tone = (tone + progress * 0.2).min(1.0);
                            for iy in 0_u16..8 {
                                for ix in 0_u16..8 {
                                    let color = if ordered(ix, iy, 8) < tone { ink } else { paper };
                                    let (cell_w, cell_h) = ((dx - 4.0) / 8.0, (dy - 4.0) / 8.0);
                                    out.push(
                                        PathBuilder::rect(
                                            a + f32::from(ix) * cell_w,
                                            b + f32::from(iy) * cell_h,
                                            cell_w.min(pitch),
                                            cell_h.min(pitch),
                                        )
                                        .fill(color),
                                    );
                                }
                            }
                        }
                    }
                    out
                },
                w,
                h,
            ))
            .child(
                div()
                    .position(Position::Absolute)
                    .left(6.0)
                    .bottom(6.0)
                    .child(text_bound(move || {
                        format!("{} × {} backing pixels", store.get().width, store.get().height)
                    })),
            )
            .child(pause("effect-engine-pause", paused, move || !crate::motion::reduced()))
    })
    .into_element()
}
