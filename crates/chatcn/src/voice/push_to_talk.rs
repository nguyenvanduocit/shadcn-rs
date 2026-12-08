//! Push to talk.

use super::live_captions::{panel, status_text};
use gui::Element;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
/// Reason a push-to-talk recording was cancelled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TalkCancel {
    /// The recording was shorter than the minimum duration.
    #[default]
    Short,
    /// The user slid the control to cancel.
    Slide,
    /// The user pressed Escape.
    Escape,
    /// The recording was interrupted before release.
    Interrupted,
}
/// Application status of the push-to-talk control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TalkStatus {
    /// The control is ready to record.
    #[default]
    Ready,
    /// A recording is being sent.
    Sending,
    /// An error occurred.
    Error,
}
/// Arrangement of the push-to-talk control and its feedback.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TalkLayout {
    /// Arrange the elements vertically.
    #[default]
    Stacked,
    /// Arrange the elements inline.
    Inline,
}
/// Size of the push-to-talk control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TalkSize {
    /// Use the medium control size.
    #[default]
    Md,
    /// Use the large control size.
    Lg,
}
/// Current interaction phase of push-to-talk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TalkPhase {
    /// No recording is active.
    #[default]
    Idle,
    /// A recording is in progress.
    Recording,
    /// The held control has been dragged into the cancellation area.
    SlideToCancel,
}

#[derive(Clone, Copy, PartialEq)]
enum HoldInput {
    Pointer { x: f32, y: f32 },
    Hotkey,
    Toggle,
}

#[derive(Clone, Copy, PartialEq)]
struct Hold {
    input: HoldInput,
    started: std::time::Duration,
}

fn millis(duration: std::time::Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

fn distance(x: f32, y: f32, start_x: f32, start_y: f32) -> f32 {
    (x - start_x).hypot(y - start_y)
}

/// Inputs and callbacks for push to talk.
#[derive(Clone)]
#[non_exhaustive]
pub struct PushToTalkProps {
    level: Value<f32>,
    on_start: Option<gui::Callback<()>>,
    on_send: Option<gui::Callback<u64>>,
    on_cancel: Option<gui::Callback<TalkCancel>>,
    status: Value<TalkStatus>,
    error: Value<String>,
    hotkey: Value<Option<String>>,
    min_duration: Value<u64>,
    max_duration: Value<u64>,
    layout: Value<TalkLayout>,
    size: Value<TalkSize>,
    preview_phase: Value<Option<TalkPhase>>,
    preview_elapsed: Value<u64>,
}

impl Default for PushToTalkProps {
    fn default() -> Self {
        Self {
            level: Value::Fixed(0.0),
            on_start: None,
            on_send: None,
            on_cancel: None,
            status: Value::Fixed(TalkStatus::Ready),
            error: Value::Fixed("Recording failed. Try again.".to_owned()),
            hotkey: Value::Fixed(Some(" ".to_owned())),
            min_duration: Value::Fixed(400),
            max_duration: Value::Fixed(60000),
            layout: Value::Fixed(TalkLayout::Stacked),
            size: Value::Fixed(TalkSize::Md),
            preview_phase: Value::Fixed(None),
            preview_elapsed: Value::Fixed(0),
        }
    }
}

impl PushToTalkProps {
    /// Sets level.
    #[must_use]
    pub fn level<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.level = value.into_value();
        self
    }

    /// Sets on start.
    #[must_use]
    pub fn on_start(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_start = Some(value.into());
        self
    }

    /// Sets on send.
    #[must_use]
    pub fn on_send(mut self, value: impl Into<gui::Callback<u64>>) -> Self {
        self.on_send = Some(value.into());
        self
    }

    /// Sets on cancel.
    #[must_use]
    pub fn on_cancel(mut self, value: impl Into<gui::Callback<TalkCancel>>) -> Self {
        self.on_cancel = Some(value.into());
        self
    }

    /// Sets status.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<TalkStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Sets error.
    #[must_use]
    pub fn error<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.error = value.into_value();
        self
    }

    /// Sets hotkey.
    #[must_use]
    pub fn hotkey<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.hotkey = value.into_value();
        self
    }

    /// Sets min duration.
    #[must_use]
    pub fn min_duration<M>(mut self, value: impl IntoValue<u64, M>) -> Self {
        self.min_duration = value.into_value();
        self
    }

    /// Sets max duration.
    #[must_use]
    pub fn max_duration<M>(mut self, value: impl IntoValue<u64, M>) -> Self {
        self.max_duration = value.into_value();
        self
    }

    /// Sets layout.
    #[must_use]
    pub fn layout<M>(mut self, value: impl IntoValue<TalkLayout, M>) -> Self {
        self.layout = value.into_value();
        self
    }

    /// Sets size.
    #[must_use]
    pub fn size<M>(mut self, value: impl IntoValue<TalkSize, M>) -> Self {
        self.size = value.into_value();
        self
    }

    /// Sets preview phase.
    #[must_use]
    pub fn preview_phase<M>(mut self, value: impl IntoValue<Option<TalkPhase>, M>) -> Self {
        self.preview_phase = value.into_value();
        self
    }

    /// Sets preview elapsed.
    #[must_use]
    pub fn preview_elapsed<M>(mut self, value: impl IntoValue<u64, M>) -> Self {
        self.preview_elapsed = value.into_value();
        self
    }
}

/// Mounts push to talk.
#[must_use]
pub fn push_to_talk(props: PushToTalkProps) -> Element {
    gui::once::component(move || {
        let level = gui::Computed::new(super::parts::live(&props.level));
        let on_start = props.on_start;
        let on_send = props.on_send;
        let on_cancel = props.on_cancel;
        let status = gui::Computed::new(super::parts::live(&props.status));
        let error = gui::Computed::new(super::parts::live(&props.error));
        let hotkey = gui::Computed::new(super::parts::live(&props.hotkey));
        let min_duration = gui::Computed::new(super::parts::live(&props.min_duration));
        let max_duration = gui::Computed::new(super::parts::live(&props.max_duration));
        let layout = gui::Computed::new(super::parts::live(&props.layout));
        let size = gui::Computed::new(super::parts::live(&props.size));
        let preview_phase = gui::Computed::new(super::parts::live(&props.preview_phase));
        let preview_elapsed = gui::Computed::new(super::parts::live(&props.preview_elapsed));
        let held = gui::Signal::new(None::<Hold>);
        let time_limit = gui::Signal::new(None::<gui::clock::TimerId>);
        let slid = gui::Signal::new(false);
        let busy = crate::evals::scores_parts::OnePress::new(move || status.get());
        let focus = gui::FocusHandle::new();
        let finish = {
            std::rc::Rc::new(move |reason: Option<TalkCancel>| {
                let Some(recording) = held.get_untracked() else {
                    return;
                };
                held.set(None);
                slid.set(false);
                if let Some(timer) = time_limit.get_untracked() {
                    gui::clock::cancel(timer);
                    time_limit.set(None);
                }
                let elapsed = millis(gui::clock::current_time().saturating_sub(recording.started));
                let reason = reason.or((elapsed < min_duration.get()).then_some(TalkCancel::Short));
                if let Some(reason) = reason {
                    let _announcement = gui::access::announce(
                        if reason == TalkCancel::Short {
                            "Recording too short"
                        } else {
                            "Recording cancelled"
                        },
                        gui::access::Live::Polite,
                    );
                    if let Some(callback) = &on_cancel {
                        callback.call(reason);
                    }
                } else if let Some(callback) = &on_send
                    && busy.take()
                {
                    let _announcement = gui::access::announce(
                        format!("Recording sent · {}", super::transcript::timestamp(elapsed)),
                        gui::access::Live::Polite,
                    );
                    callback.call(elapsed.min(max_duration.get().max(min_duration.get())));
                }
            })
        };
        let begin = {
            let finish = finish.clone();
            std::rc::Rc::new(move |input| {
                if status.get() != TalkStatus::Ready
                    || busy.held()
                    || held.get_untracked().is_some()
                    || preview_phase.get().is_some()
                {
                    return;
                }
                held.set(Some(Hold {
                    input,
                    started: gui::clock::current_time(),
                }));
                slid.set(false);
                let stop = finish.clone();
                time_limit.set(Some(gui::clock::after(
                    std::time::Duration::from_millis(max_duration.get().max(min_duration.get())),
                    move || stop(slid.get_untracked().then_some(TalkCancel::Slide)),
                )));
                if let Some(callback) = &on_start {
                    callback.call(());
                }
            })
        };
        let interrupt = finish.clone();
        let _status = gui::watch(
            move || status.get(),
            move |status, _| {
                if *status != TalkStatus::Ready {
                    interrupt(Some(TalkCancel::Interrupted));
                }
            },
        );
        let lost = finish.clone();
        let _focus = gui::watch(
            move || focus.is_focused(),
            move |focused, _| {
                if !*focused
                    && held
                        .get_untracked()
                        .is_some_and(|hold| !matches!(hold.input, HoldInput::Pointer { .. }))
                {
                    lost(Some(TalkCancel::Interrupted));
                }
            },
        );
        let cleanup = finish.clone();
        let hidden = finish.clone();
        let _visibility = gui::watch(gui::environment::window_visible, move |visible, _| {
            if !*visible {
                hidden(Some(TalkCancel::Interrupted));
            }
        });
        gui::on_unmounted(move || {
            if held.is_alive() {
                cleanup(Some(TalkCancel::Interrupted));
            }
        });
        let tick = crate::agents::parts::use_now(std::time::Duration::from_millis(100), move || held.get().is_some());
        let phase = move || {
            preview_phase.get().unwrap_or_else(|| {
                if held.get().is_none() {
                    TalkPhase::Idle
                } else if slid.get() {
                    TalkPhase::SlideToCancel
                } else {
                    TalkPhase::Recording
                }
            })
        };
        let elapsed = move || {
            let _sample = tick.get();
            held.get().map_or_else(
                || preview_elapsed.get(),
                |h| millis(gui::clock::current_time().saturating_sub(h.started)),
            )
        };
        let move_start = begin.clone();
        let move_end = finish.clone();
        let window_start = begin.clone();
        let key_start = begin;
        let key_end = finish.clone();
        let release = finish;
        let matches_hotkey = move |e: &gui::KeyEvent| {
            hotkey.get().map_or_else(
                || e.is(gui::NamedKey::Space),
                |key| {
                    (key == " " && e.is(gui::NamedKey::Space))
                        || matches!(&e.key, gui::Key::Character(ch) if ch.eq_ignore_ascii_case(&key))
                },
            )
        };
        let theme = crate::theme::use_chatcn();
        panel("push-to-talk")
            .flex_direction(move || {
                if layout.get() == TalkLayout::Inline {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                }
            })
            .align_items(Align::Center)
            .child(status_text(move || match (status.get(), phase()) {
                (TalkStatus::Sending, _) => "Sending recording".to_owned(),
                (TalkStatus::Error, _) => error.get(),
                (_, TalkPhase::Recording) => format!("Recording · {}", super::transcript::timestamp(elapsed())),
                (_, TalkPhase::SlideToCancel) => "Release to cancel".to_owned(),
                _ => "Hold to talk".to_owned(),
            }))
            .child(
                shadcn::button(shadcn::ButtonVariant::Default, shadcn::ButtonSize::IconLg)
                    .into_div()
                    .named("push-to-talk-control")
                    .track_focus(focus)
                    .aria_pressed(move || super::voice_controls::toggle(phase() != TalkPhase::Idle))
                    .aria_keyshortcuts(move || {
                        hotkey
                            .get()
                            .map(|key| if key == " " { "Space".to_owned() } else { key })
                    })
                    .on_window_key(move |event| {
                        if hotkey.get().is_none()
                            || gui::focus::focused().is_some()
                            || status.get() != TalkStatus::Ready
                            || busy.held()
                            || event.repeat
                            || event.modifiers.alt
                            || event.modifiers.control
                            || event.modifiers.command
                            || !matches_hotkey(event)
                        {
                            return false;
                        }
                        focus.focus();
                        window_start(HoldInput::Hotkey);
                        true
                    })
                    .aria_label(move || {
                        Some(
                            if phase() == TalkPhase::Idle {
                                "Hold to talk"
                            } else {
                                "Recording"
                            }
                            .to_owned(),
                        )
                    })
                    .size(move || if size.get() == TalkSize::Lg { 72.0 } else { 56.0 })
                    .radius(999.0)
                    .opacity(move || {
                        if phase() == TalkPhase::Recording && !crate::motion::reduced() {
                            super::waveform::unit(level.get()).mul_add(0.24, 0.76)
                        } else {
                            1.0
                        }
                    })
                    .background(move || {
                        if phase() == TalkPhase::SlideToCancel {
                            theme.get().status.red.fg
                        } else {
                            theme.get().primary
                        }
                    })
                    .disabled(move || status.get() == TalkStatus::Sending || busy.held())
                    .on_drag(move |event| match event.phase {
                        gui::DragPhase::Start => move_start(HoldInput::Pointer { x: event.x, y: event.y }),
                        gui::DragPhase::Move => {
                            if let Some(Hold {
                                input: HoldInput::Pointer { x, y },
                                ..
                            }) = held.get_untracked()
                            {
                                let moved = distance(event.x, event.y, x, y);
                                if moved > primitives::carousel::CLICK_SLOP {
                                    gui::interact::claim_press();
                                }
                                slid.set(moved >= 72.0);
                            }
                        }
                        gui::DragPhase::End => {
                            if held
                                .get_untracked()
                                .is_some_and(|h| matches!(h.input, HoldInput::Pointer { .. }))
                            {
                                move_end(slid.get_untracked().then_some(TalkCancel::Slide));
                            }
                        }
                        gui::DragPhase::Cancel => move_end(Some(TalkCancel::Interrupted)),
                    })
                    .on_key_down(move |e| {
                        if e.is(gui::NamedKey::Escape) && held.get_untracked().is_some() {
                            key_end(Some(TalkCancel::Escape));
                            return true;
                        }
                        if e.modifiers.alt || e.modifiers.command || e.modifiers.control {
                            return false;
                        }
                        if e.is(gui::NamedKey::Enter) {
                            if !e.repeat {
                                match held.get_untracked() {
                                    Some(h) if h.input == HoldInput::Toggle => key_end(None),
                                    None => key_start(HoldInput::Toggle),
                                    _ => {}
                                }
                            }
                            true
                        } else if matches_hotkey(e) {
                            if !e.repeat {
                                key_start(HoldInput::Hotkey);
                            }
                            true
                        } else {
                            false
                        }
                    })
                    .on_key_up(move |e| {
                        if matches_hotkey(e) && held.get_untracked().is_some_and(|h| h.input == HoldInput::Hotkey) {
                            release(None);
                            true
                        } else {
                            false
                        }
                    })
                    .child(gui::icon(gui::Icon::AudioLines).size(22.0).aria_hidden(true)),
            )
    })
    .into_element()
}
