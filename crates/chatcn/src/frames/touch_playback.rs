//! A timed, pointer-transparent playback overlay for normalized gestures.
use super::plain_screen::{positive, unit};
use crate::{read, use_chatcn};
use gui::component::{once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Element, Signal, clock, div};
use std::{cell::Cell, rc::Rc, time::Duration};
/// The gesture controls travel, dwell and ring.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TouchPlaybackKind {
    /// Tap, click or select.
    Tap,
    /// Hold down before release.
    LongPress,
    /// Swipe, drag or scroll.
    Swipe,
    /// Movement with no contact gesture.
    #[default]
    Move,
}
/// A uniquely identified gesture.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TouchPlaybackAction {
    /// Change this to repeat an identical gesture.
    pub id: Option<String>,
    /// Contact kind.
    pub kind: TouchPlaybackKind,
    /// Description for assistive technology.
    pub label: String,
    /// Hold duration for a long press.
    pub hold: Option<Duration>,
}
/// Visibility of the finger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TouchPlaybackState {
    /// Track the gesture.
    #[default]
    Active,
    /// Show a dim finger.
    Idle,
    /// Hide the finger.
    Hidden,
}
/// Configuration for TouchPlayback.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct TouchPlaybackProps {
    /// The x.
    pub x: f32,
    /// The y.
    pub y: f32,
    /// The action.
    pub action: TouchPlaybackAction,
    /// The state.
    pub state: TouchPlaybackState,
    /// The name.
    pub name: String,
    /// The speed.
    pub speed: f32,
    /// The idle after.
    pub idle_after: Duration,
    /// The announce.
    pub announce: bool,
    /// The on arrive.
    pub on_arrive: Option<Callback<()>>,
}
impl Default for TouchPlaybackProps {
    fn default() -> Self {
        Self {
            x: Default::default(),
            y: Default::default(),
            action: Default::default(),
            state: Default::default(),
            name: "Agent".into(),
            speed: 1.0,
            idle_after: Duration::from_millis(900),
            announce: true,
            on_arrive: Default::default(),
        }
    }
}
impl TouchPlaybackProps {
    setters!(x: f32, y: f32, action: TouchPlaybackAction, state: TouchPlaybackState, name: String, speed: f32, idle_after: Duration, announce: bool, on_arrive: Option<Callback<()>>);
}

/// Duration in milliseconds of a swipe over the given logical pixel distance.
pub fn swipe_duration(distance: f32) -> f32 {
    (240.0 + positive(distance) * 0.55).min(720.0)
}
/// Place a playback finger over a positioned surface.
pub fn touch_playback<M>(props: impl IntoValue<TouchPlaybackProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let size = Signal::new((0.0_f32, 0.0_f32));
        let hidden = Signal::new(false);
        let contact = Signal::new(false);
        let serial = Signal::new(0_u64);
        let previous = Rc::new(Cell::new(None::<(f32, f32)>));
        let timers = Rc::new(Cell::new([None, None, None]));
        let cleanup = timers.clone();
        gui::on_unmounted(move || {
            for id in cleanup.take().into_iter().flatten() {
                clock::cancel(id);
            }
        });
        let travel = Signal::new(0.0_f32);
        let reduced = crate::motion::reduced();
        let _gesture = gui::Effect::new(move || {
            let props = data.get();
            let now = (unit(props.x), unit(props.y));
            let old = previous.replace(Some(now));
            for id in timers.take().into_iter().flatten() {
                clock::cancel(id);
            }
            if props.state == TouchPlaybackState::Hidden {
                hidden.set(true);
                contact.set(false);
                return;
            }
            let snap = reduced || hidden.get_untracked() || old.is_none();
            hidden.set(false);
            let (w, h) = size.get_untracked();
            let distance = old.map_or(0.0, |(x, y)| ((now.0 - x) * w).hypot((now.1 - y) * h));
            let duration = if snap {
                0.0
            } else if props.action.kind == TouchPlaybackKind::Swipe {
                swipe_duration(distance) / positive(props.speed).max(0.1)
            } else {
                180.0 / positive(props.speed).max(0.1)
            };
            travel.set(duration);
            let token = serial.get_untracked().wrapping_add(1);
            serial.set(token);
            contact.set(props.action.kind == TouchPlaybackKind::Swipe);
            let arrive = Duration::from_secs_f32(duration / 1000.0);
            let pulse = match props.action.kind {
                TouchPlaybackKind::LongPress => props.action.hold.unwrap_or(Duration::from_millis(500)),
                TouchPlaybackKind::Tap | TouchPlaybackKind::Swipe => {
                    Duration::from_millis(if reduced { 120 } else { 220 })
                }
                TouchPlaybackKind::Move => Duration::ZERO,
            };
            let kind = props.action.kind;
            timers.set([
                Some(clock::after(arrive, move || {
                    if serial.get_untracked() != token {
                        return;
                    }
                    contact.set(kind != TouchPlaybackKind::Move);
                    if let Some(cb) = latest.now(|p| p.on_arrive.clone()) {
                        cb.call(());
                    }
                })),
                Some(clock::after(arrive.saturating_add(pulse), move || {
                    if serial.get_untracked() == token {
                        contact.set(false);
                    }
                })),
                Some(clock::after(
                    arrive.saturating_add(pulse).saturating_add(props.idle_after),
                    move || {
                        if serial.get_untracked() == token {
                            hidden.set(true);
                        }
                    },
                )),
            ]);
        });
        div()
            .named("touch-playback")
            .position(Position::Absolute)
            .inset(0.0)
            .pass_through()
            .on_measured(move |gui::Placed { bounds: b, .. }| size.set((b.width, b.height)))
            .child(
                div()
                    .position(Position::Absolute)
                    .inset(0.0)
                    .pass_through()
                    .aria_hidden(true)
                    .translate_x(move || Calc::fraction(data.with(|p| unit(p.x))))
                    .translate_y(move || Calc::fraction(data.with(|p| unit(p.y))))
                    .transition(Properties::TRANSFORM)
                    .duration_ms(move || travel.get())
                    .ease(crate::motion::EASE_IN_OUT)
                    .child(show(
                        move || !hidden.get(),
                        move || {
                            div()
                                .named("touch-playback-finger")
                                .position(Position::Absolute)
                                .left(-14.0)
                                .top(-14.0)
                                .size(28.0)
                                .radius(14.0)
                                .border(2.0)
                                .border_color(move || c.get().card)
                                .pass_through()
                                .background(move || c.get().accent)
                                .opacity(move || {
                                    if data.with(|p| p.state == TouchPlaybackState::Idle) {
                                        0.4
                                    } else {
                                        0.85
                                    }
                                })
                                .scale(move || if contact.get() && !reduced { 0.85 } else { 1.0 })
                                .child(show(
                                    move || contact.get(),
                                    move || {
                                        div()
                                            .named("touch-playback-ring")
                                            .position(Position::Absolute)
                                            .inset(-4.0)
                                            .border(2.0)
                                            .border_color(move || c.get().accent)
                                            .radius(24.0)
                                            .pass_through()
                                            .animation(crate::motion::fade_in(0.08))
                                    },
                                ))
                        },
                    )),
            )
            .child(crate::agents::parts::announcer("touch-playback-status", move || {
                data.with(|p| {
                    (p.announce && !p.action.label.is_empty() && p.state != TouchPlaybackState::Hidden)
                        .then(|| format!("{}: {}", p.name, p.action.label))
                })
            }))
    })
    .into_element()
}
