//! Run check interaction.

use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Color, Div, Figure, Icon, Path, Role, Signal, div, icon, text_bound};
use gui::{Computed, Element};
use std::time::Duration;

/// Lifecycle of the marked step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RunCheckStatus {
    /// Waiting for a turn.
    #[default]
    Queued,
    /// In progress.
    Running,
    /// Completed.
    Done,
    /// Failed.
    Error,
}

/// Accessible names for the mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunCheckLabels {
    /// Waiting state.
    pub queued: String,
    /// Active state.
    pub running: String,
    /// Successful state.
    pub done: String,
    /// Failed state.
    pub error: String,
}

impl Default for RunCheckLabels {
    fn default() -> Self {
        Self {
            queued: "Queued".into(),
            running: "Running".into(),
            done: "Done".into(),
            error: "Failed".into(),
        }
    }
}

impl RunCheckLabels {
    fn get(&self, status: RunCheckStatus) -> &str {
        match status {
            RunCheckStatus::Queued => &self.queued,
            RunCheckStatus::Running => &self.running,
            RunCheckStatus::Done => &self.done,
            RunCheckStatus::Error => &self.error,
        }
    }
}

fn stroke(points: &[(f32, f32)], scale: f32, amount: f32, color: Color) -> Option<Figure> {
    if amount <= 0.0 {
        return None;
    }
    let &(x, y) = points.first()?;
    let mut path = Path::builder().move_to(x * scale, y * scale);
    let distance = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
    let total = points
        .iter()
        .zip(points.iter().skip(1))
        .map(|(&a, &b)| distance(a, b))
        .sum::<f32>();
    let mut left = amount * total;
    for (&a, &b) in points.iter().zip(points.iter().skip(1)) {
        let length = distance(a, b);
        if length <= f32::EPSILON {
            continue;
        }
        let ratio = (left / length).clamp(0.0, 1.0);
        path = path.line_to((a.0 + (b.0 - a.0) * ratio) * scale, (a.1 + (b.1 - a.1) * ratio) * scale);
        left -= length;
        if left <= 0.0 {
            break;
        }
    }
    Some(Figure::new(
        path.build(),
        gui::PathStyle::stroke(gui::scene::Gradient::Solid(color), gui::Stroke::round(2.0 * scale)),
    ))
}

/// Provide row handling for run check labels.
pub(super) fn row() -> Div {
    div().display(Display::Flex).gap(8.0).align_items(Align::Center)
}

/// Provide column handling for run check labels.
pub(super) fn column() -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
}

/// Provide note handling for run check labels.
pub(super) fn note(read: impl Fn() -> String + 'static) -> gui::Text {
    let c = crate::use_chatcn();
    text_bound(read).text_size(13.0).text_color(move || c.get().fg_muted)
}

/// Provide icon mark handling for run check labels.
pub(super) fn icon_mark(mark: Icon, size: f32) -> gui::IconElement {
    icon(mark).size(size).aria_hidden(true)
}

/// Provide button handling for run check labels.
pub(super) fn button(
    name: &'static str,
    title: impl Fn() -> String + Copy + 'static,
    action: impl Fn() + 'static,
) -> Div {
    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
        .named(name)
        .aria_label(title)
        .child(text_bound(title))
        .on_click(move |_| action())
        .into_div()
}

/// Provide pointer motion handling for run check labels.
pub(super) fn pointer_motion() -> bool {
    !crate::motion::reduced() && gui::focus::modality() == gui::focus::Modality::Pointer
}

/// Provide toggled handling for run check labels.
pub(super) fn toggled(on: bool) -> Option<gui::Toggled> {
    Some(if on { gui::Toggled::True } else { gui::Toggled::False })
}

/// Sample only while a finite path animation has work.
pub(super) fn phase<K: PartialEq + 'static>(
    state: impl Fn() -> K + 'static,
    duration: Duration,
    enter: impl Fn(&K, &K) -> bool + 'static,
) -> (Signal<Option<Duration>>, Signal<Duration>) {
    timed_phase(state, move |old, new| enter(old, new).then_some(duration))
}

/// A finite phase whose length is determined by the value it reveals.
pub(super) fn timed_phase<K: PartialEq + 'static>(
    state: impl Fn() -> K + 'static,
    duration: impl Fn(&K, &K) -> Option<Duration> + 'static,
) -> (Signal<Option<Duration>>, Signal<Duration>) {
    let began = Signal::new(None);
    let tick = crate::agents::parts::use_now(Duration::from_millis(16), move || {
        began.get().is_some() && !crate::motion::reduced()
    });
    let timer = crate::generative_ui::parts::Timer::scoped();
    let _watch = gui::watch(state, move |new, old| {
        timer.stop();
        if pointer_motion()
            && let Some(duration) = duration(old, new).filter(|d| !d.is_zero())
        {
            began.set(Some(gui::clock::current_time()));
            timer.start(duration, move || began.set(None));
        } else {
            began.set(None);
        }
    });
    (began, tick)
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct RunCheckProps {
    /// status setting.
    pub status: RunCheckStatus,
    /// size setting.
    pub size: f32,
    /// labels setting.
    pub labels: RunCheckLabels,
}
impl Default for RunCheckProps {
    fn default() -> Self {
        Self {
            status: Default::default(),
            size: 16.0,
            labels: Default::default(),
        }
    }
}
impl RunCheckProps {
    setters!(status: RunCheckStatus, size: f32, labels: RunCheckLabels);
}

/// Build the run check.
pub fn run_check<M>(props: impl IntoValue<RunCheckProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let (began, tick) = phase(
            move || p.with(|p| p.status),
            Duration::from_millis(700),
            |old, new| old == RunCheckStatus::Running && matches!(new, RunCheckStatus::Done | RunCheckStatus::Error),
        );
        let spinning = move || p.with(|p| p.status == RunCheckStatus::Running);
        let spinner = crate::agents::parts::use_now(Duration::from_millis(16), move || {
            spinning() && !crate::motion::reduced()
        });
        let size = move || {
            p.with(|p| {
                if p.size.is_finite() {
                    p.size.clamp(14.0, 64.0)
                } else {
                    16.0
                }
            })
        };
        div()
            .named("run-check")
            .size(size)
            .role(Role::Image)
            .aria_label(move || p.with(|p| p.labels.get(p.status).to_owned()))
            .child(
                crate::data::parts::canvas(move || {
                    let edge = size();
                    let k = edge / 24.0;
                    let ink = c.get();
                    let status = p.with(|p| p.status);
                    let width = 2.0 * k;
                    let ring =
                        |a, b, color| crate::agents::parts::arc(12.0 * k, 12.0 * k, 8.5 * k, a, b).stroke(color, width);
                    if status == RunCheckStatus::Queued {
                        return (0..8_u8)
                            .map(|i| {
                                let start = f32::from(i) / 8.0;
                                ring(start, start + 0.055, ink.fg_faint)
                            })
                            .collect();
                    }
                    if spinning() {
                        let t = if crate::motion::reduced() {
                            0.0
                        } else {
                            (spinner.get().as_secs_f32() / 0.95).fract()
                        };
                        let tail = (0.24 + (t * std::f32::consts::TAU).sin() * 0.11).clamp(0.1, 0.4);
                        let end = t + tail;
                        let mut arcs = vec![ring(t, end.min(1.0), ink.accent)];
                        if end > 1.0 {
                            arcs.push(ring(0.0, end - 1.0, ink.accent));
                        }
                        return arcs;
                    }
                    let color = if status == RunCheckStatus::Done {
                        ink.status.green.fg
                    } else {
                        ink.status.red.fg
                    };
                    let closing = if crate::motion::reduced() { None } else { began.get() };
                    let elapsed = closing.map_or(1.0, |at| tick.get().saturating_sub(at).as_secs_f32());
                    if elapsed < 0.24 {
                        let from = closing.map_or(0.0, |at| (at.as_secs_f32() / 0.95).fract());
                        let initial = 0.24 + (from * std::f32::consts::TAU).sin() * 0.11;
                        let amount = initial + (1.0 - initial) * crate::motion::EASE_OUT.at(elapsed / 0.24);
                        let end = from + amount;
                        let mut open = vec![ring(from, end.min(1.0), color)];
                        if end > 1.0 {
                            open.push(ring(0.0, end - 1.0, color));
                        }
                        return open;
                    }
                    let travel = crate::motion::EASE_IN_OUT.at(((elapsed - 0.24) / 0.46).clamp(0.0, 1.0));
                    let mut out = Vec::new();
                    if travel < 1.0 {
                        out.push(ring(travel, 1.0, color.opacity(1.0 - travel)));
                    }
                    if status == RunCheckStatus::Done {
                        if let Some(mark) = stroke(&[(6.0, 12.0), (10.0, 16.0), (18.0, 7.0)], k, travel, color) {
                            out.push(mark);
                        }
                    } else {
                        out.extend(stroke(&[(7.0, 7.0), (17.0, 17.0)], k, (2.0 * travel).min(1.0), color));
                        out.extend(stroke(
                            &[(17.0, 7.0), (7.0, 17.0)],
                            k,
                            (2.0 * travel - 1.0).max(0.0),
                            color,
                        ));
                    }
                    out
                })
                .size(size)
                .aria_hidden(true),
            )
            .into_element()
    })
    .into_element()
}
