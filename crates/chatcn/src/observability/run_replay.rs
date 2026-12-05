//! Replay a recorded run against gui's monotonic clock.

use std::collections::HashSet;
use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{
    each,
    once::{UseModel, component, use_model},
    show,
};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{AriaCurrent, Bind, Computed, Element, Key, Live, Role, Scope, Signal, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{RunStep, RunStepKind, col, format_span_ms, keyframes_from_steps, panel, row, segmented, step_at};
use super::run_scrubber::{RunScrubberProps, clamp_time, duration_of, run_scrubber};
use crate::read;
use crate::theme::use_chatcn;

/// Available playback speeds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReplaySpeed {
    /// Normal speed.
    One,
    /// Double speed.
    #[default]
    Two,
    /// Quadruple speed.
    Four,
    /// Eight times the recorded speed.
    Eight,
}

impl ReplaySpeed {
    fn rate(self) -> f64 {
        match self {
            Self::One => 1.0,
            Self::Two => 2.0,
            Self::Four => 4.0,
            Self::Eight => 8.0,
        }
    }
}

/// The recorded run and the replay surface.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RunReplayProps {
    /// Recorded steps.
    pub steps: Vec<RunStep>,
    /// Override the end derived from the recording.
    pub duration_ms: Option<f64>,
    /// Run metadata shown above the timeline.
    pub meta: String,
    /// The host can suspend playback while the view is hidden.
    pub visible: bool,
    /// Panel caption.
    pub title: String,
    /// Locale for readouts.
    pub locale: String,
}

impl Default for RunReplayProps {
    fn default() -> Self {
        Self {
            steps: Vec::new(),
            duration_ms: None,
            meta: String::new(),
            visible: true,
            title: "Run replay".to_owned(),
            locale: "en".to_owned(),
        }
    }
}

impl RunReplayProps {
    setters!(steps: Vec<RunStep>, duration_ms: Option<f64>, meta: String, visible: bool,
        title: String, locale: String);
}

/// A replay builder.
#[must_use]
pub struct RunReplay {
    props: Value<RunReplayProps>,
    time: Bind<f64>,
    speed: Bind<ReplaySpeed>,
    playing: Bind<bool>,
}

/// Display a replay of recorded steps.
pub fn run_replay<M>(props: impl IntoValue<RunReplayProps, M>) -> RunReplay {
    RunReplay {
        props: props.into_value(),
        time: Bind::default(),
        speed: Bind::default(),
        playing: Bind::default(),
    }
}

impl RunReplay {
    bind_setters!(time: f64, model, value, default_value, on_value_change);
    bind_setters!(speed: ReplaySpeed, speed_model, speed, default_speed, on_speed_change);
    bind_setters!(playing: bool, playing_model, playing, default_playing, on_playing_change);
}

#[derive(Clone, Copy)]
struct Playback {
    scope: Scope,
    time: UseModel<f64>,
    playing: UseModel<bool>,
    speed: UseModel<ReplaySpeed>,
    duration: Computed<f64>,
    timer: Signal<Option<TimerId>>,
    last: Signal<Duration>,
}

impl Playback {
    fn cancel(self) {
        if let Some(timer) = self.timer.get_untracked() {
            clock::cancel(timer);
            self.timer.set(None);
        }
    }

    fn start(self) {
        self.cancel();
        self.last.set(clock::current_time());
        self.arm();
    }

    fn arm(self) {
        let timer = self
            .scope
            .run(|| clock::after(Duration::from_millis(32), move || self.tick()));
        self.timer.set(Some(timer));
    }

    fn tick(self) {
        if !self.scope.is_alive() || self.playing.get_untracked() != Some(true) {
            return;
        }
        self.timer.set(None);
        let now = clock::current_time();
        let delta = now.saturating_sub(self.last.get_untracked()).as_secs_f64() * 1_000.0;
        self.last.set(now);
        let total = self.duration.get_untracked();
        let rate = self.speed.get_untracked().unwrap_or_default().rate();
        let next = clamp_time(self.time.get_untracked().unwrap_or_default() + delta * rate, total);
        self.time.set(next);
        if !self.scope.is_alive() {
            return;
        }
        if next >= total {
            self.playing.set(false);
        } else if self.playing.get_untracked() == Some(true) && self.timer.get_untracked().is_none() {
            self.arm();
        }
    }
}

fn output_at(step: &RunStep, at: f64) -> String {
    let content = step.output.as_deref().or(step.detail.as_deref()).unwrap_or_default();
    if at >= step.end_ms() {
        return content.to_owned();
    }
    if matches!(step.kind, RunStepKind::Reasoning | RunStepKind::Answer) {
        let share = ((at - step.at_ms) / step.duration_ms.max(1.0)).clamp(0.0, 1.0);
        let total = content.split_whitespace().count();
        let visible = super::parts::floor_count(share * super::parts::fd(total));
        return content.split_whitespace().take(visible).collect::<Vec<_>>().join(" ");
    }
    if step.kind == RunStepKind::Approval {
        "Waiting for approval".to_owned()
    } else {
        String::new()
    }
}

impl IntoElement for RunReplay {
    fn into_element(self) -> Element {
        let Self {
            props,
            time,
            speed,
            playing,
        } = self;
        component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || read(&props));
            let time = use_model(time);
            let speed = use_model(speed);
            let playing = use_model(playing);
            let steps = Computed::new(move || {
                data.with(|p| {
                    let mut ids = HashSet::new();
                    let mut result = p
                        .steps
                        .iter()
                        .rev()
                        .filter(|step| ids.insert(step.id.as_str()))
                        .cloned()
                        .collect::<Vec<_>>();
                    result.reverse();
                    result.sort_by(|a, b| a.at_ms.total_cmp(&b.at_ms));
                    result
                })
            });
            let duration = Computed::new(move || {
                data.with(|p| {
                    p.duration_ms
                        .filter(|duration| duration.is_finite())
                        .map_or_else(|| steps.with(|s| duration_of(s)), |duration| duration.max(0.0))
                })
            });
            let _clamp = gui::watch(
                move || duration.get(),
                move |duration, _| {
                    if !time.is_controlled() {
                        time.set(clamp_time(time.get_untracked().unwrap_or_default(), *duration));
                    }
                },
            );
            let playback = Playback {
                scope: Scope::new(),
                time,
                playing,
                speed,
                duration,
                timer: Signal::new(None),
                last: Signal::new(Duration::ZERO),
            };
            let clock_running = move || {
                playing.get() == Some(true)
                    && data.with(|p| p.visible)
                    && gui::environment::window_visible()
                    && duration.get() > 0.0
            };
            if gui::untrack(clock_running) {
                playback.start();
            }
            let _watch = gui::watch(clock_running, move |running, _| {
                if *running {
                    playback.start();
                } else {
                    playback.cancel();
                }
            });
            let current = move || clamp_time(time.get().unwrap_or_default(), duration.get());
            let seek = move |value| time.set(clamp_time(value, gui::untrack(|| duration.get())));
            let toggle = move || {
                let running = playing.get_untracked() == Some(true);
                let total = gui::untrack(|| duration.get());
                if total <= 0.0 {
                    return;
                }
                if !running && gui::untrack(current) >= total {
                    seek(0.0);
                }
                playing.set(!running);
            };
            let current_step = Computed::new(move || {
                steps.with(|steps| step_at(steps, current()).and_then(|index| steps.get(index)).cloned())
            });
            let ticks = Computed::new(move || steps.with(|steps| keyframes_from_steps(steps)));
            let timeline = run_scrubber(move || {
                RunScrubberProps::default()
                    .duration_ms(duration.get())
                    .steps(steps.get())
                    .keyframes(ticks.get())
                    .compact(true)
                    .on_toggle_play(toggle)
            })
            .value(current)
            .on_value_change(seek);
            let advance = move |key: &Key| {
                let Key::Character(key) = key else { return false };
                let previous = key.eq_ignore_ascii_case("p");
                let tool = key.eq_ignore_ascii_case("t");
                if !previous && !tool && !key.eq_ignore_ascii_case("n") {
                    return false;
                }
                let at = gui::untrack(current);
                let next = gui::untrack(|| {
                    steps.with(|steps| {
                        let matches = |step: &&RunStep| !tool || step.kind == RunStepKind::Tool;
                        if previous {
                            steps.iter().rev().filter(matches).find(|step| step.at_ms < at)
                        } else {
                            steps.iter().filter(matches).find(|step| step.at_ms > at)
                        }
                        .map(|step| step.at_ms)
                    })
                });
                if let Some(next) = next {
                    seek(next);
                }
                true
            };
            panel(c, "run-replay")
                .padding(14.0)
                .gap(10.0)
                .on_key_down(move |event| advance(&event.key))
                .child(
                    row(6.0)
                        .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(600))
                        .child(text_bound(move || data.with(|p| p.meta.clone()))),
                )
                .child(show(
                    move || steps.with(Vec::is_empty),
                    || gui::text("No recorded steps"),
                ))
                .child(
                    row(8.0)
                        .child(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .child(text_bound(move || {
                                    if playing.get() == Some(true) {
                                        "Pause".to_owned()
                                    } else {
                                        "Play".to_owned()
                                    }
                                }))
                                .into_div()
                                .named("run-replay-toggle")
                                .disabled(move || duration.get() <= 0.0)
                                .on_click(move |_| toggle()),
                        )
                        .child(segmented(
                            c,
                            "run-replay-speed",
                            "Playback speed",
                            vec![
                                ("1×", ReplaySpeed::One),
                                ("2×", ReplaySpeed::Two),
                                ("4×", ReplaySpeed::Four),
                                ("8×", ReplaySpeed::Eight),
                            ],
                            move || speed.get().unwrap_or_default(),
                            move |rate| speed.set(rate),
                        )),
                )
                .child(timeline)
                .child(
                    row(12.0)
                        .align_items(Align::Start)
                        .child(
                            col(4.0)
                                .role(Role::List)
                                .width(pct(36.0))
                                .max_height(300.0)
                                .overflow_y(Overflow::Scroll)
                                .child(each(
                                    move || {
                                        steps.with(|steps| {
                                            steps
                                                .iter()
                                                .filter(|step| step.at_ms <= current())
                                                .map(|step| step.id.clone())
                                                .collect::<Vec<_>>()
                                        })
                                    },
                                    |id: &String| id.clone(),
                                    move |item| {
                                        let selected_id = item.key();
                                        let id = selected_id.clone();
                                        let entry = move || {
                                            steps.with(|steps| {
                                                steps.iter().find(|step| step.id == id).cloned().unwrap_or_default()
                                            })
                                        };
                                        let label = entry.clone();
                                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                                            .child(text_bound(move || {
                                                let step = label();
                                                format!("{} · {}", format_span_ms(step.at_ms), step.title)
                                            }))
                                            .into_div()
                                            .named("run-replay-step")
                                            .aria_current(move || {
                                                current_step.with(|step| {
                                                    step.as_ref()
                                                        .filter(|step| step.id == selected_id)
                                                        .map(|_| AriaCurrent::Step)
                                                })
                                            })
                                            .on_click(move |_| seek(gui::untrack(&entry).at_ms))
                                    },
                                )),
                        )
                        .child(
                            col(6.0)
                                .flex_grow(1.0)
                                .min_width(0.0)
                                .child(
                                    div()
                                        .role(Role::Status)
                                        .aria_live(move || {
                                            if playing.get() == Some(true) {
                                                Live::Off
                                            } else {
                                                Live::Polite
                                            }
                                        })
                                        .child(
                                            text_bound(move || {
                                                current_step.with(|step| {
                                                    step.as_ref().map(|step| step.title.clone()).unwrap_or_default()
                                                })
                                            })
                                            .named("run-replay-current")
                                            .font_weight(600),
                                        ),
                                )
                                .child(text_bound(move || {
                                    current_step.with(|step| {
                                        step.as_ref().and_then(|step| step.input.clone()).unwrap_or_default()
                                    })
                                }))
                                .child(
                                    text_bound(move || {
                                        current_step.with(|step| {
                                            step.as_ref().map(|step| output_at(step, current())).unwrap_or_default()
                                        })
                                    })
                                    .named("run-replay-output"),
                                ),
                        ),
                )
        })
        .into_element()
    }
}
