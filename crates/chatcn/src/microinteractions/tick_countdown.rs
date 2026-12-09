//! Tick countdown interaction.

use super::run_check::{column, note};
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, Signal, div, text_bound};
use std::time::Duration;

fn remaining_ms(deadline: u64) -> u64 {
    let now = gui::clock::wall_time()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    deadline.saturating_sub(u64::try_from(now.as_millis()).unwrap_or(u64::MAX))
}
fn seconds_left(deadline: u64) -> u64 {
    remaining_ms(deadline).div_ceil(1000)
}
fn update_countdown(
    deadline: u64,
    value: Signal<Option<(u64, u64)>>,
    done: Signal<Option<u64>>,
    timer: crate::generative_ui::parts::Timer,
    finish: impl Fn() + Copy + 'static,
) {
    let ms = remaining_ms(deadline);
    value.set(Some((deadline, ms.div_ceil(1000))));
    if ms == 0 {
        if done.get_untracked() != Some(deadline) {
            done.set(Some(deadline));
            finish();
        }
        return;
    }
    let delay = ms.saturating_sub(1) % 1000 + 1;
    let next = timer.clone();
    timer.start(Duration::from_millis(delay), move || {
        update_countdown(deadline, value, done, next.clone(), finish)
    });
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct TickCountdownProps {
    /// ends at setting.
    pub ends_at: Option<u64>,
    /// seconds setting.
    pub seconds: Option<u64>,
    /// label setting.
    pub label: String,
    /// on done setting.
    pub on_done: Option<gui::Callback<()>>,
}
impl Default for TickCountdownProps {
    fn default() -> Self {
        Self {
            ends_at: Default::default(),
            seconds: Default::default(),
            label: "Starts in".into(),
            on_done: None,
        }
    }
}
impl TickCountdownProps {
    setters!(ends_at: Option<u64>, seconds: Option<u64>, label: String);
    /// Install the on done callback.
    #[must_use]
    pub fn on_done(mut self, f: impl Fn() + 'static) -> Self {
        self.on_done = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the tick countdown.
pub fn tick_countdown<M>(props: impl IntoValue<TickCountdownProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let deadline = move || p.with(|p| p.seconds.is_none().then_some(p.ends_at).flatten());
        let manual = move || p.with(|p| p.seconds);
        let timer = crate::generative_ui::parts::Timer::scoped();
        let measured = Signal::new(None::<(u64, u64)>);
        let done = Signal::new(None::<u64>);
        let sample = {
            let timer = timer.clone();
            std::rc::Rc::new(move |end: Option<u64>| {
                timer.stop();
                if let Some(value) = end {
                    update_countdown(value, measured, done, timer.clone(), move || {
                        if let Some(action) = source.now(|p| {
                            (p.ends_at == Some(value) && p.seconds.is_none())
                                .then(|| p.on_done.clone())
                                .flatten()
                        }) {
                            let _ = action.call(());
                        }
                    });
                }
            })
        };
        let initial = sample.clone();
        gui::component::on_mounted(move || initial(deadline()));
        let _refresh = gui::watch(deadline, move |next, old| {
            if next != old {
                done.set(None);
            }
            sample(*next);
        });
        let seconds = move || {
            manual()
                .or_else(|| {
                    deadline().map(|end| {
                        measured.with(|v| v.filter(|x| x.0 == end).map_or_else(|| seconds_left(end), |x| x.1))
                    })
                })
                .unwrap_or(0)
        };
        let (at, tick) = super::run_check::phase(seconds, Duration::from_millis(1000), |old, next| next < old);
        let from = Signal::new(0_u64);
        let _prev = gui::watch(seconds, move |_, old| from.set(*old));
        let phase = move || {
            at.get()
                .filter(|_| !crate::motion::reduced())
                .map_or(1.0, |t| tick.get().saturating_sub(t).as_secs_f32().clamp(0.0, 1.0))
        };
        let clock = move || {
            let sec = seconds();
            format!("{:02}:{:02}", sec / 60, sec % 60)
        };
        column()
            .named("tick-countdown")
            .role(Role::Timer)
            .aria_label(move || {
                let sec = seconds();
                format!("{} minutes {} seconds left", sec / 60, sec % 60)
            })
            .align_items(Align::Center)
            .child(note(move || p.with(|p| p.label.clone())))
            .child(
                div()
                    .position(Position::Relative)
                    .width(158.0)
                    .height(158.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .child(
                        crate::data::parts::canvas(move || {
                            let tokens = c.get();
                            let sec = seconds();
                            let remaining = if sec > 0 && sec % 60 == 0 { 60 } else { sec % 60 };
                            let previous = from.get();
                            let t = phase();
                            let refill = previous / 60 > sec / 60 && t < 0.66;
                            let shown = if refill {
                                remaining.min(
                                    u64::try_from(crate::generative_ui::parts::whole(f64::from(t / 0.011)))
                                        .unwrap_or(0),
                                )
                            } else {
                                remaining
                            };
                            (0_u16..60)
                                .map(|i| {
                                    let angle =
                                        f32::from(i) / 60.0 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                                    let (a, b) = angle.sin_cos();
                                    let active = u64::from(i) < shown;
                                    let edge = u64::from(i).saturating_add(1) == shown;
                                    let fallen = !refill && t < 1.0 && u64::from(i) == remaining && previous > sec;
                                    let offset = if fallen { 18.0 * t * t } else { 0.0 };
                                    let edge_color = tokens.status.amber.fg;
                                    let color = if fallen {
                                        edge_color.opacity(1.0 - t)
                                    } else if edge {
                                        edge_color
                                    } else if active {
                                        tokens.accent
                                    } else {
                                        tokens.border
                                    };
                                    let path = gui::Path::builder()
                                        .move_to(79.0 + b * 62.0, 79.0 + a * 62.0 + offset)
                                        .line_to(79.0 + b * 71.0, 79.0 + a * 71.0 + offset);
                                    crate::data::parts::stroke(path, color, 2.0, None)
                                })
                                .collect::<Vec<_>>()
                        })
                        .position(Position::Absolute)
                        .top(0.0)
                        .left(0.0)
                        .width(158.0)
                        .height(158.0)
                        .aria_hidden(true),
                    )
                    .child(
                        text_bound(clock)
                            .named("tick-countdown-time")
                            .font_family(c.mono())
                            .font_weight(650)
                            .text_size(30.0)
                            .aria_hidden(true),
                    ),
            )
            .into_element()
    })
    .into_element()
}
