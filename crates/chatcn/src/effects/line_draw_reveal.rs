//! Reveal paths at a constant pen speed.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use crate::data::parts::{canvas, stroke};
use crate::theme::use_chatcn;
use gui::{Callback, Color, Div, Figure, PathBuilder, Role, Signal, clock, div};
use std::time::Duration;

/// How the drawing distributes its pen travel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DrawOrder {
    /// Finish one stroke before starting the next.
    #[default]
    Sequence,
    /// Reveal all strokes at the same percentage.
    Together,
}

/// A measured polyline in unit view-box coordinates.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawStroke {
    /// Points in pen order.
    pub points: Vec<(f32, f32)>,
    /// Whether the stroke is visible from the start.
    pub always: bool,
    /// Whether a closed path fills when its stroke finishes.
    pub fill_after: bool,
}

/// Provide pixel count handling for draw stroke.
pub(super) fn pixel_count(value: f32) -> u32 {
    u32::try_from(crate::observability::parts::floor_count(f64::from(value))).unwrap_or(u32::MAX)
}
/// Provide count float handling for draw stroke.
pub(super) fn count_float(value: u32) -> f32 {
    crate::observability::parts::narrow(f64::from(value))
}
/// Provide count length handling for draw stroke.
pub(super) fn count_length(value: usize) -> f32 {
    count_float(u32::try_from(value).unwrap_or(u32::MAX))
}
/// Provide luma byte handling for draw stroke.
pub(super) fn luma_byte(value: f32) -> u8 {
    u8::try_from(pixel_count((unit(value) * 255.0).round())).unwrap_or(255)
}

/// Provide pause handling for draw stroke.
pub(super) fn pause(
    name: &'static str,
    paused: gui::component::once::UseModel<bool>,
    shown: impl Fn() -> bool + 'static,
) -> Element {
    use gui::component::show;
    use gui::text_bound;
    use shadcn::{ButtonSize, ButtonVariant, button};
    show(shown, move || {
        div().position(Position::Absolute).bottom(6.0).right(6.0).child(
            button(ButtonVariant::Outline, ButtonSize::Sm)
                .named(name)
                .child(text_bound(move || {
                    if paused.get().unwrap_or(false) { "Play" } else { "Pause" }.into()
                }))
                .on_click(move |_| paused.set(!paused.get_untracked().unwrap_or(false))),
        )
    })
    .into_element()
}

/// Provide unit handling for draw stroke.
pub(super) fn unit(value: f32) -> f32 {
    if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 }
}

/// Provide size handling for draw stroke.
pub(super) fn size(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

/// Provide picture handling for draw stroke.
pub(super) fn picture(name: &'static str, label: impl Fn() -> String + Clone + 'static) -> Div {
    let spoken = label.clone();
    div()
        .named(name)
        .position(Position::Relative)
        .role(move || {
            if spoken().is_empty() {
                Role::GenericContainer
            } else {
                Role::Image
            }
        })
        .aria_label(move || {
            let label = label();
            (!label.is_empty()).then_some(label)
        })
}

/// Provide visible handling for draw stroke.
pub(super) fn visible() -> bool {
    gui::environment::window_visible()
}

/// Provide elapsed handling for draw stroke.
pub(super) fn elapsed(active: impl Fn() -> bool + Clone + 'static, period_ms: u64) -> impl Fn() -> f32 + Copy {
    let start = Signal::new(None::<Duration>);
    let carried = Signal::new(Duration::ZERO);
    let initial = active.clone();
    gui::component::on_mounted(move || {
        if gui::untrack(initial) {
            start.set(Some(clock::current_time()));
        }
    });
    gui::watch(active.clone(), move |on, _| {
        let now = clock::current_time();
        if *on {
            start.set(Some(now));
        } else if let Some(begin) = start.get_untracked() {
            carried.update(|total| *total = total.saturating_add(now.saturating_sub(begin)));
            start.set(None);
        }
    });
    let ticks = crate::agents::parts::use_now(Duration::from_millis(period_ms.max(1)), active);
    move || {
        let extra = start
            .get()
            .map_or(Duration::ZERO, |begin| ticks.get().saturating_sub(begin));
        carried.get().saturating_add(extra).as_secs_f32()
    }
}

/// Provide tween handling for draw stroke.
pub(super) fn tween<T: Clone + PartialEq + 'static>(
    target: impl Fn() -> T + Clone + 'static,
    duration: impl Fn() -> f32 + Clone + 'static,
    intro: bool,
) -> impl Fn() -> f32 + Copy {
    let begin = Signal::new(None::<Duration>);
    let running = Signal::new(false);
    let restart = move || {
        begin.set(Some(clock::current_time()));
        running.set(true);
    };
    if intro {
        gui::component::on_mounted(restart);
    }
    gui::watch(target, move |_, _| restart());
    let duration_for_tick = duration.clone();
    let ticks = crate::agents::parts::use_now(Duration::from_millis(16), move || {
        running.get() && visible() && !crate::motion::reduced() && duration_for_tick() > 0.0
    });
    let d = duration.clone();
    gui::watch(
        move || (ticks.get(), crate::motion::reduced(), visible(), d()),
        move |(now, reduced, showing, seconds), _| {
            if running.get_untracked()
                && (*reduced
                    || !*showing
                    || *seconds <= 0.0
                    || begin
                        .get_untracked()
                        .is_some_and(|begin| now.saturating_sub(begin).as_secs_f32() >= *seconds))
            {
                running.set(false);
            }
        },
    );
    let phase = Computed::new(move || {
        if !running.get() || crate::motion::reduced() || !visible() {
            return 1.0;
        }
        let seconds = duration();
        if seconds <= 0.0 {
            return 1.0;
        }
        begin.get().map_or(1.0, |begin| {
            unit(ticks.get().saturating_sub(begin).as_secs_f32() / seconds)
        })
    });
    move || phase.get()
}

/// Provide moved path handling for draw stroke.
pub(super) fn moved_path(points: impl IntoIterator<Item = (f32, f32)>) -> Option<PathBuilder> {
    let mut points = points.into_iter();
    let (x, y) = points.next()?;
    Some(points.fold(PathBuilder::default().move_to(x, y), |path, (x, y)| path.line_to(x, y)))
}

fn prefix(points: &[(f32, f32)], walk: f32) -> (Vec<(f32, f32)>, f32) {
    let mut out = points.first().copied().into_iter().collect::<Vec<_>>();
    let mut remaining = walk.max(0.0);
    let mut total = 0.0;
    for pair in points.windows(2) {
        if let [a, b] = pair {
            let length = (b.0 - a.0).hypot(b.1 - a.1);
            total += length;
            if length <= remaining {
                out.push(*b);
            } else if remaining > 0.0 {
                let t = remaining / length;
                out.push(((b.0 - a.0).mul_add(t, a.0), (b.1 - a.1).mul_add(t, a.1)));
            }
            remaining = (remaining - length).max(0.0);
        }
    }
    (out, total)
}

fn draw(
    shapes: &[(Vec<(f32, f32)>, f32, bool, bool)],
    t: f32,
    order: DrawOrder,
    still: bool,
    pen: bool,
    ink: Color,
    accent: Color,
) -> Vec<Figure> {
    let mut remaining = shapes
        .iter()
        .filter(|(_, _, always, _)| !always)
        .map(|(_, n, _, _)| n)
        .sum::<f32>()
        * t;
    let mut figures = Vec::new();
    let mut tip = None;
    for (points, length, always, fill) in shapes {
        let walk = if *always {
            *length
        } else if order == DrawOrder::Together {
            t * length
        } else {
            let walk = remaining.min(*length);
            remaining = (remaining - length).max(0.0);
            walk
        };
        gui::watch(target, move |to, _| {
            if let Some(to) = *to
                && to > monotonic.get_untracked()
            {
                previous.set(fraction.get_untracked());
                monotonic.set(to);
            }
        });
        let complete = walk >= *length;
        if walk <= 0.0 || (still && !complete) {
            continue;
        }
        let (revealed, _) = prefix(points, walk);
        if let Some(path) = moved_path(revealed.iter().copied()) {
            if complete && *fill {
                figures.push(path.clone().close().fill(ink.opacity(0.13)));
            }
            figures.push(stroke(path, ink, 1.8, None));
        }
        if !*always {
            tip = revealed.last().copied();
        }
    }
    if pen
        && !still
        && t < 1.0
        && let Some((x, y)) = tip
    {
        figures.push(PathBuilder::circle(x, y, 3.0).fill(accent));
    }
    figures
}

/// Inputs to [line_draw_reveal].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct LineDrawRevealProps {
    /// strokes.
    pub strokes: Vec<DrawStroke>,
    /// progress.
    pub progress: Option<f32>,
    /// duration ms.
    pub duration_ms: u32,
    /// delay ms.
    pub delay_ms: u32,
    /// play.
    pub play: bool,
    /// order.
    pub order: DrawOrder,
    /// pen.
    pub pen: bool,
    /// on complete.
    pub on_complete: Option<Callback<()>>,
    /// label.
    pub label: String,
    /// reduced motion.
    pub reduced_motion: Option<bool>,
    /// width.
    pub width: f32,
    /// height.
    pub height: f32,
}

impl Default for LineDrawRevealProps {
    fn default() -> Self {
        Self {
            strokes: Default::default(),
            progress: Default::default(),
            duration_ms: 1_800,
            delay_ms: Default::default(),
            play: true,
            order: Default::default(),
            pen: true,
            on_complete: Default::default(),
            label: Default::default(),
            reduced_motion: Default::default(),
            width: 420.0,
            height: 160.0,
        }
    }
}

impl LineDrawRevealProps {
    /// Set strokes.
    #[must_use]
    pub fn strokes(mut self, value: Vec<DrawStroke>) -> Self {
        self.strokes = value;
        self
    }

    /// Set progress.
    #[must_use]
    pub fn progress(mut self, value: Option<f32>) -> Self {
        self.progress = value;
        self
    }

    /// Set duration ms.
    #[must_use]
    pub fn duration_ms(mut self, value: u32) -> Self {
        self.duration_ms = value;
        self
    }

    /// Set delay ms.
    #[must_use]
    pub fn delay_ms(mut self, value: u32) -> Self {
        self.delay_ms = value;
        self
    }

    /// Set play.
    #[must_use]
    pub fn play(mut self, value: bool) -> Self {
        self.play = value;
        self
    }

    /// Set order.
    #[must_use]
    pub fn order(mut self, value: DrawOrder) -> Self {
        self.order = value;
        self
    }

    /// Set pen.
    #[must_use]
    pub fn pen(mut self, value: bool) -> Self {
        self.pen = value;
        self
    }

    /// Set the on complete callback.
    #[must_use]
    pub fn on_complete(mut self, callback: impl Fn(()) + 'static) -> Self {
        self.on_complete = Some(Callback::new(callback));
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set reduced motion.
    #[must_use]
    pub fn reduced_motion(mut self, value: Option<bool>) -> Self {
        self.reduced_motion = value;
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
}

/// Reveal paths at a constant pen speed.
pub fn line_draw_reveal<M>(props: impl IntoValue<LineDrawRevealProps, M>) -> Element {
    let props: Value<LineDrawRevealProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let width = move || size(data.with(|p| p.width), 420.0);
        let height = move || size(data.with(|p| p.height), 160.0);
        let still = move || data.with(|p| p.reduced_motion).unwrap_or_else(crate::motion::reduced);
        let monotonic = Signal::new(0.0_f32);
        let done = Signal::new(false);
        let active = Signal::new(true);
        let timed = move || data.with(|p| p.progress.is_none() && p.play);
        let time = elapsed(move || active.get() && timed() && !still() && visible(), 16);
        let target = move || data.with(|p| p.progress.map(unit));
        let smoothing = tween(move || monotonic.get(), || crate::motion::FAST, false);
        let previous = Signal::new(0.0_f32);
        gui::component::on_mounted(move || {
            let initial = gui::untrack(target).unwrap_or(0.0);
            previous.set(initial);
            monotonic.set(initial);
        });
        let fraction = Computed::new(move || {
            data.with(|p| {
                if p.progress.is_some() {
                    let hi = monotonic.get();
                    if still() {
                        return hi;
                    }
                    let t = smoothing();
                    (hi - previous.get()).mul_add(t, previous.get())
                } else if still() && p.play {
                    1.0
                } else {
                    let elapsed = time() * 1_000.0;
                    let delay = count_float(p.delay_ms);
                    let duration = count_float(p.duration_ms.max(1));
                    let t = unit((elapsed - delay) / duration);
                    t * t * (3.0 - 2.0 * t)
                }
            })
        });
        let complete = move || {
            if !done.get_untracked() {
                done.set(true);
                active.set(false);
                source.now(|p| {
                    if let Some(call) = &p.on_complete {
                        call.call(());
                    }
                });
            }
        };
        gui::watch(
            move || fraction.get() >= 1.0,
            move |ready, _| {
                if *ready {
                    complete();
                }
            },
        );
        gui::component::on_mounted(move || {
            if gui::untrack(|| fraction.get() >= 1.0) {
                complete();
            }
        });
        let measured = Computed::new(move || {
            data.with(|p| {
                p.strokes
                    .iter()
                    .map(|shape| {
                        let points = shape
                            .points
                            .iter()
                            .filter(|(x, y)| x.is_finite() && y.is_finite())
                            .map(|&(x, y)| (x * width(), y * height()))
                            .collect::<Vec<_>>();
                        let (_, length) = prefix(&points, 0.0);
                        (points, length, shape.always, shape.fill_after)
                    })
                    .collect::<Vec<_>>()
            })
        });
        picture("line-draw-reveal", move || data.with(|p| p.label.clone()))
            .width(width)
            .height(height)
            .child(
                canvas(move || {
                    measured.with(|shapes| {
                        data.with(|p| {
                            draw(
                                shapes,
                                fraction.get(),
                                p.order,
                                still(),
                                p.pen,
                                c.get().fg,
                                c.get().accent,
                            )
                        })
                    })
                })
                .width(width)
                .height(height)
                .aria_hidden(true),
            )
    })
    .into_element()
}
