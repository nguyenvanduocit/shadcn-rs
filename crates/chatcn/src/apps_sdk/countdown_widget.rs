//! A settable timer or a countdown to a fixed wall-clock instant.
use super::b31_parts::{AppTimerStatus, AppWidgetStatus, Timer, clock_text, range, shell, unix_seconds};
use super::widget_skeletons::{action, column, heading, line, row, status, toggle};
use gui::prelude::*;
use gui::{Callback, Element, Signal};
use std::time::{Duration, SystemTime};

/// Which clock the widget shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CountdownMode {
    /// Duration the visitor sets.
    #[default]
    Timer,
    /// An absolute target.
    Until,
}

/// Countdown source, controls and callbacks.
#[derive(Clone)]
#[non_exhaustive]
pub struct CountdownWidgetProps {
    /// Title.
    pub title: String,
    /// Meta.
    pub meta: Vec<String>,
    /// Mode.
    pub mode: gui::value::Value<CountdownMode>,
    /// Duration.
    pub duration: gui::Bind<u64>,
    /// Max minutes.
    pub max_minutes: u16,
    /// Default status.
    pub default_status: AppTimerStatus,
    /// Default remaining.
    pub default_remaining: Option<u64>,
    /// Target.
    pub target: gui::value::Value<Option<SystemTime>>,
    /// Remind.
    pub remind: gui::Bind<bool>,
    /// Now.
    pub now: gui::value::Value<Option<SystemTime>>,
    /// Locale.
    pub locale: String,
    /// Time zone.
    pub time_zone: String,
    /// Status.
    pub status: gui::value::Value<AppWidgetStatus>,
    /// Disabled.
    pub disabled: gui::value::Value<bool>,
    /// On start.
    pub on_start: Option<gui::Callback<()>>,
    /// On pause.
    pub on_pause: Option<gui::Callback<()>>,
    /// On reset.
    pub on_reset: Option<gui::Callback<()>>,
    /// On done.
    pub on_done: Option<gui::Callback<()>>,
    /// On join.
    pub on_join: Option<gui::Callback<()>>,
    /// On retry.
    pub on_retry: Option<gui::Callback<()>>,
    /// On expand.
    pub on_expand: Option<gui::Callback<()>>,
    /// Start label.
    pub start_label: String,
    /// Pause label.
    pub pause_label: String,
    /// Resume label.
    pub resume_label: String,
    /// Reset label.
    pub reset_label: String,
    /// Arrived label.
    pub arrived_label: String,
    /// Done label.
    pub done_label: String,
    /// Error.
    pub error: String,
}
impl Default for CountdownWidgetProps {
    fn default() -> Self {
        Self {
            title: "Focus timer".to_owned(),
            meta: Default::default(),
            mode: gui::value::Value::Fixed(CountdownMode::Timer),
            duration: gui::Bind::default_value(1500),
            max_minutes: 60,
            default_status: Default::default(),
            default_remaining: Default::default(),
            target: gui::value::Value::Fixed(None),
            remind: Default::default(),
            now: gui::value::Value::Fixed(None),
            locale: "en-GB".to_owned(),
            time_zone: "UTC".to_owned(),
            status: gui::value::Value::Fixed(AppWidgetStatus::Ready),
            disabled: gui::value::Value::Fixed(false),
            on_start: None,
            on_pause: None,
            on_reset: None,
            on_done: None,
            on_join: None,
            on_retry: None,
            on_expand: None,
            start_label: "Start".to_owned(),
            pause_label: "Pause".to_owned(),
            resume_label: "Resume".to_owned(),
            reset_label: "Reset".to_owned(),
            arrived_label: "Time arrived".to_owned(),
            done_label: "Timer finished".to_owned(),
            error: "The countdown is unavailable.".to_owned(),
        }
    }
}
impl CountdownWidgetProps {
    setters!(title: String, meta: Vec<String>, max_minutes: u16, default_status: AppTimerStatus, default_remaining: Option<u64>, locale: String, time_zone: String, start_label: String, pause_label: String, resume_label: String, reset_label: String, arrived_label: String, done_label: String, error: String);
    /// Set the mode.
    pub fn mode<M>(mut self, v: impl gui::value::IntoValue<CountdownMode, M>) -> Self {
        self.mode = v.into_value();
        self
    }
    /// Set the controlled or default duration.
    pub fn duration(mut self, v: impl Into<gui::Bind<u64>>) -> Self {
        self.duration = v.into();
        self
    }
    /// Set the target.
    pub fn target<M>(mut self, v: impl gui::value::IntoValue<Option<SystemTime>, M>) -> Self {
        self.target = v.into_value();
        self
    }
    /// Set the controlled or default remind.
    pub fn remind(mut self, v: impl Into<gui::Bind<bool>>) -> Self {
        self.remind = v.into();
        self
    }
    /// Set the now.
    pub fn now<M>(mut self, v: impl gui::value::IntoValue<Option<SystemTime>, M>) -> Self {
        self.now = v.into_value();
        self
    }
    /// Set the status.
    pub fn status<M>(mut self, v: impl gui::value::IntoValue<AppWidgetStatus, M>) -> Self {
        self.status = v.into_value();
        self
    }
    /// Set the disabled.
    pub fn disabled<M>(mut self, v: impl gui::value::IntoValue<bool, M>) -> Self {
        self.disabled = v.into_value();
        self
    }
    /// Set the on start callback.
    pub fn on_start(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_start = Some(gui::Callback::new(f));
        self
    }
    /// Set the on pause callback.
    pub fn on_pause(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_pause = Some(gui::Callback::new(f));
        self
    }
    /// Set the on reset callback.
    pub fn on_reset(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_reset = Some(gui::Callback::new(f));
        self
    }
    /// Set the on done callback.
    pub fn on_done(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_done = Some(gui::Callback::new(f));
        self
    }
    /// Set the on join callback.
    pub fn on_join(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_join = Some(gui::Callback::new(f));
        self
    }
    /// Set the on retry callback.
    pub fn on_retry(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(f));
        self
    }
    /// Set the on expand callback.
    pub fn on_expand(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_expand = Some(gui::Callback::new(f));
        self
    }
}

/// Build a countdown with an instance-owned clock.
pub fn countdown_widget(props: CountdownWidgetProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let duration = gui::use_model(p.duration);
        let remind = gui::use_model(p.remind);
        let timer = Timer::new(0);
        let max = u64::from(p.max_minutes.max(1)).saturating_mul(60);
        let configured = move || duration.get().unwrap_or(1500).clamp(60, max);
        let limit = move || configured().min(max);
        let done = p.on_done.clone();
        let title_done = p.title.clone();
        let done_text = p.done_label.clone();
        let timer_done = Callback::new(move |()| {
            let _notice = gui::access::announce(format!("{title_done}: {done_text}"), gui::access::Live::Assertive);
            if let Some(done) = &done {
                done.call(());
            }
        });
        let restore = p.default_status;
        let remaining = p.default_remaining;
        let initial_done = timer_done.clone();
        gui::on_mounted(move || {
            let seconds = remaining.unwrap_or_else(limit).min(max);
            timer.reset(seconds);
            match restore {
                AppTimerStatus::Running => timer.start(seconds, Some(initial_done)),
                AppTimerStatus::Paused | AppTimerStatus::Done => timer.status.set(restore),
                AppTimerStatus::Idle => {}
            }
        });
        let _duration = gui::watch(configured, move |seconds, _| {
            if timer.status.get_untracked() == AppTimerStatus::Idle {
                timer.reset(*seconds);
            }
        });
        let mode = gui::Computed::new(move || crate::read(&p.mode));
        let stage = gui::Computed::new(move || crate::read(&p.status));
        let enabled = gui::Computed::new(move || !crate::read(&p.disabled) && stage.get() == AppWidgetStatus::Ready);
        let source = gui::Computed::new(move || crate::read(&p.target));
        let now = gui::Computed::new(move || crate::read(&p.now));
        let tick = crate::agents::parts::use_now(Duration::from_secs(1), move || {
            mode.get() == CountdownMode::Until && source.get().is_some() && now.get().is_none()
        });
        let remaining_until = move || {
            source.get().map(|target| {
                let current = now.get().unwrap_or_else(|| {
                    let _ = tick.get();
                    gui::clock::wall_time()
                });
                target.duration_since(current).ok().map_or(0, |difference| {
                    difference
                        .as_secs()
                        .saturating_add(u64::from(difference.subsec_nanos() != 0))
                })
            })
        };
        let announced = Signal::new(None::<SystemTime>);
        let at = p.arrived_label.clone();
        let initial_arrival = at.clone();
        gui::on_mounted(move || {
            if mode.get() == CountdownMode::Until
                && remaining_until() == Some(0)
                && source.get() != announced.get_untracked()
            {
                announced.set(source.get());
                let _notice = gui::access::announce(initial_arrival, gui::access::Live::Assertive);
            }
        });
        let _arrival = gui::watch(
            move || (mode.get(), source.get(), remaining_until()),
            move |(mode, target, left), _| {
                if *mode == CountdownMode::Until && *left == Some(0) && *target != announced.get_untracked() {
                    announced.set(*target);
                    let _notice = gui::access::announce(at.clone(), gui::access::Live::Assertive);
                }
            },
        );
        let start = p.start_label;
        let pause_label = p.pause_label;
        let resume = p.resume_label;
        let reset = p.reset_label;
        let run = p.on_start;
        let pause = p.on_pause;
        let reset_cb = p.on_reset;
        let set_minutes = move |minutes: f64| {
            if !enabled.get() || timer.status.get_untracked() == AppTimerStatus::Running {
                return;
            }
            let minutes = u64::try_from(crate::generative_ui::parts::whole(minutes)).unwrap_or(1);
            duration.set(minutes.saturating_mul(60).clamp(60, max));
        };
        let max_minutes = f64::from(p.max_minutes.max(1));
        let timer_panel = column()
            .display(move || {
                if mode.get() == CountdownMode::Timer {
                    Display::Flex
                } else {
                    Display::None
                }
            })
            .child(
                gui::div()
                    .named("countdown-digits")
                    .role(gui::Role::Timer)
                    .child(gui::text_bound(move || clock_text(timer.remaining.get())).text_size(42.0)),
            )
            .child(range(
                "countdown-dial",
                "Duration in minutes".to_owned(),
                (1.0, max_minutes, 1.0),
                move || f64::from(u16::try_from(configured() / 60).unwrap_or(u16::MAX)),
                move || !enabled.get() || timer.status.get() == AppTimerStatus::Running,
                |value| format!("{value:.0} minutes"),
                set_minutes,
            ))
            .child(
                row()
                    .child(
                        action(
                            "countdown-start",
                            move || match timer.status.get() {
                                AppTimerStatus::Running => pause_label.clone(),
                                AppTimerStatus::Paused => resume.clone(),
                                _ => start.clone(),
                            },
                            move || {
                                if !enabled.get_untracked() {
                                    return;
                                }
                                if timer.status.get_untracked() == AppTimerStatus::Running {
                                    timer.pause();
                                    if let Some(pause) = &pause {
                                        pause.call(());
                                    }
                                } else {
                                    let left = if timer.status.get_untracked() == AppTimerStatus::Paused {
                                        timer.remaining.get_untracked()
                                    } else {
                                        configured()
                                    };
                                    timer.start(left, Some(timer_done.clone()));
                                    if let Some(run) = &run {
                                        run.call(());
                                    }
                                }
                            },
                        )
                        .disabled(move || !enabled.get()),
                    )
                    .child(
                        action(
                            "countdown-reset",
                            move || reset.clone(),
                            move || {
                                if enabled.get_untracked() {
                                    timer.reset(configured());
                                    if let Some(reset) = &reset_cb {
                                        reset.call(());
                                    }
                                }
                            },
                        )
                        .disabled(move || !enabled.get()),
                    )
                    .child(
                        action(
                            "countdown-add-minute",
                            || "+1 minute".to_owned(),
                            move || {
                                if !enabled.get_untracked() {
                                    return;
                                }
                                if timer.status.get_untracked() != AppTimerStatus::Running {
                                    let current = u16::try_from(configured() / 60).unwrap_or(u16::MAX);
                                    set_minutes(f64::from(current.saturating_add(1)));
                                }
                            },
                        )
                        .disabled(move || !enabled.get() || timer.status.get() == AppTimerStatus::Running),
                    ),
            )
            .child(status("countdown-done", move || {
                (timer.status.get() == AppTimerStatus::Done).then(|| "Timer finished".to_owned())
            }));
        let zone = crate::composer::ScheduleZone::common()
            .into_iter()
            .find(|zone| zone.name == p.time_zone);
        let hour12 = p.locale.starts_with("en-US");
        let arrive = p.arrived_label;
        let can_join = p.on_join.is_some();
        let until_panel = column()
            .display(move || {
                if mode.get() == CountdownMode::Until {
                    Display::Flex
                } else {
                    Display::None
                }
            })
            .child(
                gui::div()
                    .role(gui::Role::Timer)
                    .aria_label(move || {
                        remaining_until().map(|left| {
                            format!(
                                "{} days, {} hours, {} minutes to go",
                                left / 86400,
                                (left / 3600) % 24,
                                (left / 60) % 60
                            )
                        })
                    })
                    .child(
                        gui::text_bound(move || match remaining_until() {
                            Some(0) => arrive.clone(),
                            Some(left) => format!("{}d {}", left / 86400, clock_text(left % 86400)),
                            None => "No target time".to_owned(),
                        })
                        .text_size(34.0),
                    ),
            )
            .child(line(move || {
                source.get().map_or_else(String::new, |target| {
                    let seconds = unix_seconds(target);
                    let (local, label) = zone.as_ref().map_or((seconds, "UTC"), |zone| {
                        (zone.local_seconds(seconds), zone.name.as_str())
                    });
                    format!(
                        "Ends at {} {label}",
                        super::availability_picker::time_label(local, hour12)
                    )
                })
            }))
            .child(
                toggle(
                    "countdown-remind",
                    || "Remind me".to_owned(),
                    move || remind.get() == Some(true),
                    move || {
                        if enabled.get_untracked() {
                            remind.set(remind.get_untracked() != Some(true));
                        }
                    },
                )
                .disabled(move || !enabled.get() || remaining_until() == Some(0)),
            )
            .child(gui::component::show(
                move || remaining_until() == Some(0) && can_join,
                {
                    let join = p.on_join.clone();
                    move || {
                        super::b31_parts::unit_action("countdown-join", "Join", join.clone())
                            .disabled(move || !enabled.get())
                    }
                },
            ));
        let mut content = column()
            .child(heading(move || p.title.clone()))
            .children(p.meta.into_iter().map(gui::text))
            .child(timer_panel)
            .child(until_panel);
        if let Some(expand) = p.on_expand {
            content = content.child(super::b31_parts::unit_action(
                "countdown-expand",
                "Expand",
                Some(expand),
            ));
        }
        let error = p.error;
        shell(
            "countdown-widget",
            move || stage.get(),
            move || error.clone(),
            p.on_retry,
            content,
        )
    })
    .into_element()
}
