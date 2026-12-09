//! Count in, record a take, and review it.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, fraction, panel, row, use_chatcn, wave};
use super::song_card::AudioTake;
use gui::component::show;
use gui::{Callback, Live, Role, Signal, clock, div, text_bound};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Idle,
    Count(u8),
    Recording(f32),
    Paused(f32),
    Review,
}

fn delay(seconds: f32) -> Duration {
    Duration::from_nanos(clock::nanos_of(if seconds.is_finite() {
        seconds.max(0.001)
    } else {
        1.0
    }))
}

/// Inputs to [record_button].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct RecordButtonProps {
    /// count in.
    pub count_in: u8,
    /// count seconds.
    pub count_seconds: f32,
    /// max seconds.
    pub max_seconds: f32,
    /// level.
    pub level: f32,
    /// show take.
    pub show_take: bool,
    /// size.
    pub size: f32,
    /// disabled.
    pub disabled: bool,
    /// take.
    pub take: Option<AudioTake>,
    /// error.
    pub error: Option<String>,
    /// on start.
    pub on_start: Option<Callback<()>>,
    /// on pause.
    pub on_pause: Option<Callback<bool>>,
    /// on stop.
    pub on_stop: Option<Callback<()>>,
    /// on tick.
    pub on_tick: Option<Callback<u8>>,
    /// on recorded.
    pub on_recorded: Option<Callback<AudioTake>>,
    /// on discard.
    pub on_discard: Option<Callback<()>>,
    /// on play.
    pub on_play: Option<Callback<AudioTake>>,
}

impl Default for RecordButtonProps {
    fn default() -> Self {
        Self {
            count_in: 3,
            count_seconds: 1.0,
            max_seconds: 60.0,
            level: Default::default(),
            show_take: true,
            size: 44.0,
            disabled: Default::default(),
            take: Default::default(),
            error: Default::default(),
            on_start: Default::default(),
            on_pause: Default::default(),
            on_stop: Default::default(),
            on_tick: Default::default(),
            on_recorded: Default::default(),
            on_discard: Default::default(),
            on_play: Default::default(),
        }
    }
}

impl RecordButtonProps {
    /// Sets count in.
    #[must_use]
    pub fn count_in(mut self, value: u8) -> Self {
        self.count_in = value;
        self
    }

    /// Sets count seconds.
    #[must_use]
    pub fn count_seconds(mut self, value: f32) -> Self {
        self.count_seconds = value;
        self
    }

    /// Sets max seconds.
    #[must_use]
    pub fn max_seconds(mut self, value: f32) -> Self {
        self.max_seconds = value;
        self
    }

    /// Sets level.
    #[must_use]
    pub fn level(mut self, value: f32) -> Self {
        self.level = value;
        self
    }

    /// Sets show take.
    #[must_use]
    pub fn show_take(mut self, value: bool) -> Self {
        self.show_take = value;
        self
    }

    /// Sets size.
    #[must_use]
    pub fn size(mut self, value: f32) -> Self {
        self.size = value;
        self
    }

    /// Sets disabled.
    #[must_use]
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }

    /// Sets take.
    #[must_use]
    pub fn take(mut self, value: Option<AudioTake>) -> Self {
        self.take = value;
        self
    }

    /// Sets error.
    #[must_use]
    pub fn error(mut self, value: Option<String>) -> Self {
        self.error = value;
        self
    }

    /// Installs the on start handler.
    #[must_use]
    pub fn on_start(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_start = Some(Callback::new(handler));
        self
    }

    /// Installs the on pause handler.
    #[must_use]
    pub fn on_pause(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_pause = Some(Callback::new(handler));
        self
    }

    /// Installs the on stop handler.
    #[must_use]
    pub fn on_stop(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_stop = Some(Callback::new(handler));
        self
    }

    /// Installs the on tick handler.
    #[must_use]
    pub fn on_tick(mut self, handler: impl Fn(u8) + 'static) -> Self {
        self.on_tick = Some(Callback::new(handler));
        self
    }

    /// Installs the on recorded handler.
    #[must_use]
    pub fn on_recorded(mut self, handler: impl Fn(AudioTake) + 'static) -> Self {
        self.on_recorded = Some(Callback::new(handler));
        self
    }

    /// Installs the on discard handler.
    #[must_use]
    pub fn on_discard(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_discard = Some(Callback::new(handler));
        self
    }

    /// Installs the on play handler.
    #[must_use]
    pub fn on_play(mut self, handler: impl Fn(AudioTake) + 'static) -> Self {
        self.on_play = Some(Callback::new(handler));
        self
    }
}

/// Count in, record a take, and review it.
pub fn record_button<M>(props: impl IntoValue<RecordButtonProps, M>) -> Element {
    let props: Value<RecordButtonProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let phase = Signal::new(Phase::Idle);
        let timer = Signal::new(None::<clock::TimerId>);
        let start_time = Signal::new(0.0_f32);
        let cancel = move || {
            if let Some(id) = timer.get_untracked() {
                clock::cancel(id);
                timer.set(None);
            }
        };
        let stop = move || {
            cancel();
            let old = phase.get_untracked();
            phase.set(if matches!(old, Phase::Recording(_) | Phase::Paused(_)) {
                Phase::Review
            } else {
                Phase::Idle
            });
            if matches!(old, Phase::Recording(_) | Phase::Paused(_)) {
                source.now(|p| {
                    if let Some(stop) = &p.on_stop {
                        stop.call(());
                    }
                });
            }
        };
        let record = move |elapsed| {
            cancel();
            start_time.set(clock::current_seconds());
            phase.set(Phase::Recording(elapsed));
            let left = source.now(|p| (p.max_seconds - elapsed).max(0.0));
            timer.set(Some(clock::after(delay(left), stop)));
        };
        let start = move || {
            record(0.0);
            source.now(|p| {
                if let Some(start) = &p.on_start {
                    start.call(());
                }
            });
        };
        gui::watch(
            move || phase.get(),
            move |next, _| {
                if let Phase::Count(n) = *next {
                    source.now(|p| {
                        timer.set(Some(clock::after(delay(p.count_seconds), move || {
                            if n <= 1 {
                                start();
                            } else {
                                phase.set(Phase::Count(n.saturating_sub(1)));
                            }
                        })));
                        if let Some(tick) = &p.on_tick {
                            tick.call(n);
                        }
                    });
                }
            },
        );
        gui::watch(
            move || data.with(|p| p.disabled || p.error.is_some()),
            move |off, _| {
                if *off && !matches!(phase.get_untracked(), Phase::Idle | Phase::Review) {
                    stop();
                }
            },
        );
        gui::watch(
            move || data.with(|p| p.take.clone()),
            move |take, _| {
                if phase.get_untracked() == Phase::Review
                    && let Some(take) = take
                {
                    source.now(|p| {
                        if let Some(done) = &p.on_recorded {
                            done.call(take.clone());
                        }
                    });
                }
            },
        );
        let off = move || data.with(|p| p.disabled || p.error.is_some() || p.on_start.is_none());
        panel(c, "record-button")
            .padding(12.0)
            .gap(8.0)
            .child(
                row(6.0)
                    .child(
                        action(
                            "record-button-main",
                            move || match phase.get() {
                                Phase::Idle => "Start recording".into(),
                                Phase::Count(n) => format!("Cancel count-in ({n})"),
                                Phase::Recording(_) => "Stop recording".into(),
                                Phase::Paused(_) => "Resume recording".into(),
                                Phase::Review => "Record again".into(),
                            },
                            off,
                            move || {
                                if gui::untrack(off) {
                                    return;
                                }
                                match phase.get_untracked() {
                                    Phase::Idle | Phase::Review => {
                                        let count = source.now(|p| p.count_in);
                                        if count == 0 {
                                            start();
                                        } else {
                                            phase.set(Phase::Count(count));
                                        }
                                    }
                                    Phase::Count(_) | Phase::Recording(_) => stop(),
                                    Phase::Paused(elapsed) => {
                                        record(elapsed);
                                        source.now(|p| {
                                            if let Some(pause) = &p.on_pause {
                                                pause.call(false);
                                            }
                                        });
                                    }
                                }
                            },
                        )
                        .min_height(move || data.with(|p| p.size.max(32.0))),
                    )
                    .child(show(
                        move || matches!(phase.get(), Phase::Recording(_)),
                        move || {
                            action(
                                "record-button-pause",
                                || "Pause".into(),
                                off,
                                move || {
                                    if let Phase::Recording(elapsed) = phase.get_untracked() {
                                        cancel();
                                        phase.set(Phase::Paused(
                                            elapsed + (clock::current_seconds() - start_time.get_untracked()).max(0.0),
                                        ));
                                        source.now(|p| {
                                            if let Some(pause) = &p.on_pause {
                                                pause.call(true);
                                            }
                                        });
                                    }
                                },
                            )
                        },
                    )),
            )
            .child(
                div()
                    .aria_live(Live::Polite)
                    .child(text_bound(move || match phase.get() {
                        Phase::Idle => "Ready to record".into(),
                        Phase::Count(n) => format!("Starting in {n}"),
                        Phase::Recording(_) => "Recording".into(),
                        Phase::Paused(_) => "Paused".into(),
                        Phase::Review => "Review take".into(),
                    })),
            )
            .child(
                div()
                    .height(3.0)
                    .width(move || pct(data.with(|p| fraction(p.level, 1.0) * 100.0)))
                    .background(move || c.get().status.red.fg),
            )
            .child(show(
                move || data.with(|p| p.error.is_some()),
                move || {
                    div()
                        .role(Role::Alert)
                        .child(text_bound(move || data.with(|p| p.error.clone().unwrap_or_default())))
                },
            ))
            .child(show(
                move || {
                    matches!(phase.get(), Phase::Idle | Phase::Review) && data.with(|p| p.show_take && p.take.is_some())
                },
                move || {
                    row(6.0)
                        .child(wave(
                            move || data.with(|p| p.take.as_ref().map(|t| t.peaks.clone()).unwrap_or_default()),
                            || 0.0,
                        ))
                        .child(action(
                            "record-button-play",
                            || "Play take".into(),
                            move || data.with(|p| p.disabled || p.on_play.is_none()),
                            move || {
                                source.now(|p| {
                                    if !p.disabled
                                        && let (Some(play), Some(take)) = (&p.on_play, &p.take)
                                    {
                                        play.call(take.clone());
                                    }
                                })
                            },
                        ))
                        .child(action(
                            "record-button-discard",
                            || "Discard".into(),
                            move || data.with(|p| p.disabled || p.on_discard.is_none()),
                            move || {
                                source.now(|p| {
                                    if !p.disabled
                                        && let Some(discard) = &p.on_discard
                                    {
                                        phase.set(Phase::Idle);
                                        discard.call(());
                                    }
                                })
                            },
                        ))
                },
            ))
    })
    .into_element()
}
