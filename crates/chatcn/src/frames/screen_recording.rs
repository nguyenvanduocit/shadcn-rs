//! Replayable demo timelines with an explicit host input boundary.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{dynamic_view, once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Signal, clock};
use gui::{Computed, Element, Role, div, text, text_bound};
use std::{cell::Cell, rc::Rc, time::Duration};

/// Cursor coordinates in stage fractions.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RecordingPoint {
    /// Horizontal fraction.
    pub x: f32,
    /// Vertical fraction.
    pub y: f32,
}
/// A recorded action's destination.
#[derive(Clone, Debug, PartialEq)]
pub enum RecordingTarget {
    /// A normalized point.
    Point(RecordingPoint),
    /// An application-provided registered target.
    Named(String),
}
/// Effect applied to the real UI by the host adapter.
#[derive(Clone, Debug, PartialEq)]
pub enum RecordingInput {
    /// Click at this point, with a target name when available.
    Click(RecordingPoint, Option<String>),
    /// Insert these characters into the current or named editor.
    Type(String, Option<String>),
    /// Deliver a key chord.
    Press(Vec<String>),
}
#[derive(Clone, PartialEq)]
enum RecordingStep {
    Move(RecordingTarget, Option<Duration>),
    Click(Option<RecordingTarget>),
    Type(String, Duration, Option<String>),
    Press(Vec<String>),
    Wait(Duration),
    Call(Callback<()>),
}
/// Unchanging sequence of actions for a demo.
#[derive(Clone, Default, PartialEq)]
pub struct RecordingScript(Vec<RecordingStep>);
/// Fluent recorder for a demo timeline.
#[derive(Clone, Default)]
pub struct RecordingBuilder(Vec<RecordingStep>);
/// Begin a recording.
pub fn recording() -> RecordingBuilder {
    RecordingBuilder::default()
}
impl RecordingBuilder {
    /// Move to a target, with an optional travel time.
    pub fn move_to(mut self, target: RecordingTarget, duration: Option<Duration>) -> Self {
        self.0.push(RecordingStep::Move(target, duration));
        self
    }
    /// Click the current point or an explicit target.
    pub fn click(mut self, target: Option<RecordingTarget>) -> Self {
        self.0.push(RecordingStep::Click(target));
        self
    }
    /// Type into the focused or named editor.
    pub fn type_text(mut self, text: impl Into<String>, per_char: Option<Duration>, target: Option<String>) -> Self {
        self.0.push(RecordingStep::Type(
            text.into(),
            per_char.unwrap_or(Duration::from_millis(45)),
            target,
        ));
        self
    }
    /// Display and send a chord.
    pub fn press(mut self, keys: impl IntoIterator<Item = String>) -> Self {
        self.0.push(RecordingStep::Press(keys.into_iter().collect()));
        self
    }
    /// Hold the screen.
    pub fn wait(mut self, delay: Duration) -> Self {
        self.0.push(RecordingStep::Wait(delay));
        self
    }
    /// Run an app action.
    pub fn call(mut self, f: impl Fn() + 'static) -> Self {
        self.0.push(RecordingStep::Call(Callback::new(move |()| f())));
        self
    }
    /// Finish recording.
    pub fn build(self) -> RecordingScript {
        RecordingScript(self.0)
    }
}
/// Concrete target resolver evaluated when the timeline reaches a named target.
pub type RecordingResolver = gui::Derive<String, Option<RecordingPoint>>;
/// Configuration for ScreenRecording.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ScreenRecordingProps {
    /// The script.
    pub script: RecordingScript,
    /// The playing.
    pub playing: Option<Bind<bool>>,
    /// The auto play.
    pub auto_play: bool,
    /// The repeat.
    pub repeat: bool,
    /// The loop delay.
    pub loop_delay: Duration,
    /// The on reset.
    pub on_reset: Option<Callback<()>>,
    /// The cursor start.
    pub cursor_start: RecordingPoint,
    /// The controls.
    pub controls: bool,
    /// The interactive.
    pub interactive: bool,
    /// The visible.
    pub visible: bool,
    /// The label.
    pub label: String,
    /// The resolver.
    pub resolver: Option<RecordingResolver>,
    /// The on input.
    pub on_input: Option<Callback<RecordingInput>>,
}
impl Default for ScreenRecordingProps {
    fn default() -> Self {
        Self {
            script: Default::default(),
            playing: Default::default(),
            auto_play: true,
            repeat: true,
            loop_delay: Duration::from_millis(1600),
            on_reset: Default::default(),
            cursor_start: Default::default(),
            controls: true,
            interactive: true,
            visible: true,
            label: "Demo".into(),
            resolver: Default::default(),
            on_input: Default::default(),
        }
    }
}
impl ScreenRecordingProps {
    setters!(script: RecordingScript, playing: Option<Bind<bool>>, auto_play: bool, repeat: bool, loop_delay: Duration, on_reset: Option<Callback<()>>, cursor_start: RecordingPoint, controls: bool, interactive: bool, visible: bool, label: String, resolver: Option<RecordingResolver>, on_input: Option<Callback<RecordingInput>>);
}

fn bounded(p: RecordingPoint) -> RecordingPoint {
    RecordingPoint {
        x: unit(p.x),
        y: unit(p.y),
    }
}
/// Present a controllable recording. The host sends `RecordingInput` to the app's real controls.
pub fn screen_recording<M>(props: impl IntoValue<ScreenRecordingProps, M>, children: impl IntoElement) -> Element {
    let props = props.into_value();
    let children = children.into_element();
    component(move || {
        let initial = gui::untrack(|| read(&props));
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let playing = gui::once::use_model(
            initial
                .playing
                .unwrap_or_else(|| Bind::default_value(initial.auto_play)),
        );
        let cursor = Signal::new(bounded(initial.cursor_start));
        let index = Signal::new(0_usize);
        let char_at = Signal::new(0_usize);
        let ring = Signal::new(0_u64);
        let keys = Signal::new(Vec::<String>::new());
        let travel = Signal::new(0.0_f32);
        let done = Signal::new(false);
        let reduce = crate::motion::reduced();
        let token = Signal::new(0_u64);
        let timer = Rc::new(Cell::new(None));
        let cleanup = timer.clone();
        let restart_timer = timer.clone();
        let deadline = Rc::new(Cell::new(None::<Duration>));
        let remaining = Rc::new(Cell::new(None::<Duration>));
        let entered = Signal::new(None::<usize>);
        gui::on_unmounted(move || {
            if let Some(id) = cleanup.take() {
                clock::cancel(id);
            }
        });
        let reset = move || {
            if let Some(cb) = latest.now(|p| p.on_reset.clone()) {
                cb.call(());
            }
            if !cursor.is_alive() {
                return;
            }
            cursor.set(latest.now(|p| bounded(p.cursor_start)));
            index.set(0);
            char_at.set(0);
            keys.set(Vec::new());
            ring.set(0);
            done.set(false);
            entered.set(None);
            token.set(token.get_untracked().wrapping_add(1));
        };
        let _script = gui::watch(move || data.with(|p| p.script.clone()), move |_, _| reset());
        let replay_reset = reset;
        let send = move |input| {
            if let Some(cb) = latest.now(|p| p.on_input.clone()) {
                cb.call(input);
            }
        };
        let _play = gui::Effect::new(move || {
            let cfg = data.get();
            let at = index.get();
            let letter = char_at.get();
            let generation = token.get();
            let running = playing.get().unwrap_or(false) && cfg.visible;
            if let Some(id) = timer.take() {
                clock::cancel(id);
                remaining.set(deadline.take().map(|end| end.saturating_sub(clock::current_time())));
            }
            if !running || done.get() || cfg.script.0.is_empty() {
                return;
            }
            let step = cfg.script.0.get(at).cloned();
            let from = cursor.get_untracked();
            let aim = |target: &RecordingTarget| match target {
                RecordingTarget::Point(p) => Some(bounded(*p)),
                RecordingTarget::Named(name) => cfg.resolver.as_ref().and_then(|r| r.call(name.clone())).map(bounded),
            };
            let (target, travel_time) = match &step {
                Some(RecordingStep::Move(target, ms)) => (aim(target), *ms),
                Some(RecordingStep::Click(Some(target))) => (aim(target), None),
                _ => (None, None),
            };
            let first = entered.get_untracked() != Some(at);
            if first {
                entered.set(Some(at));
                if let Some(to) = target {
                    let ms = travel_time.map_or_else(
                        || 350.0 + 550.0 * unit((to.x - from.x).hypot(to.y - from.y)),
                        |d| d.as_secs_f32() * 1000.0,
                    );
                    travel.set(if reduce { 0.0 } else { ms.min(60_000.0) });
                    cursor.set(to);
                }
                if let Some(RecordingStep::Press(chord)) = &step {
                    keys.set(chord.clone());
                } else {
                    keys.set(Vec::new());
                }
            }
            let delay = remaining.take().unwrap_or_else(|| match &step {
                Some(RecordingStep::Wait(delay)) => *delay,
                Some(RecordingStep::Move(..)) | Some(RecordingStep::Click(Some(_))) if target.is_some() => {
                    if reduce {
                        Duration::from_millis(400)
                    } else {
                        Duration::from_secs_f32(travel.get_untracked() / 1000.0)
                    }
                }
                Some(RecordingStep::Type(_, per_char, _)) if !reduce => *per_char,
                Some(RecordingStep::Press(_)) => Duration::from_millis(180),
                None => {
                    if cfg.repeat {
                        cfg.loop_delay.max(Duration::from_millis(1))
                    } else {
                        Duration::ZERO
                    }
                }
                _ => Duration::from_millis(1),
            });
            deadline.set(Some(clock::current_time().saturating_add(delay)));
            let clear = timer.clone();
            timer.set(Some(clock::after(delay, move || {
                clear.set(None);
                if !token.is_alive() || token.get_untracked() != generation {
                    return;
                }
                match &step {
                    Some(RecordingStep::Click(dest)) => {
                        if dest.is_none() || target.is_some() {
                            ring.set(ring.get_untracked().wrapping_add(1));
                            let name = dest.as_ref().and_then(|t| {
                                if let RecordingTarget::Named(name) = t {
                                    Some(name.clone())
                                } else {
                                    None
                                }
                            });
                            send(RecordingInput::Click(cursor.get_untracked(), name));
                        }
                    }
                    Some(RecordingStep::Type(text, per_char, target)) => {
                        if reduce || per_char.is_zero() {
                            send(RecordingInput::Type(text.clone(), target.clone()));
                        } else if let Some(ch) = text.chars().nth(letter) {
                            send(RecordingInput::Type(ch.to_string(), target.clone()));
                            if !token.is_alive() || token.get_untracked() != generation {
                                return;
                            }
                            if letter.saturating_add(1) < text.chars().count() {
                                char_at.set(letter.saturating_add(1));
                                return;
                            }
                        }
                    }
                    Some(RecordingStep::Press(chord)) => send(RecordingInput::Press(chord.clone())),
                    Some(RecordingStep::Call(f)) => {
                        f.call(());
                    }
                    None => {
                        if cfg.repeat {
                            reset();
                        } else {
                            done.set(true);
                            playing.set(false);
                        }
                        return;
                    }
                    _ => {}
                }
                if token.is_alive() && token.get_untracked() == generation {
                    char_at.set(0);
                    index.set(at.saturating_add(1));
                }
            })));
        });
        let c = use_chatcn();
        let progress = move || {
            let total = data.with(|p| p.script.0.len()).max(1);
            let numerator = f64::from(u32::try_from(index.get().min(total)).unwrap_or(u32::MAX));
            numerator / f64::from(u32::try_from(total).unwrap_or(u32::MAX))
        };
        col(6.0)
            .named("screen-recording")
            .child(
                div()
                    .named("screen-recording-stage")
                    .position(Position::Relative)
                    .min_height(90.0)
                    .on_mouse_down(move |_| {
                        if data.with(|p| p.interactive) {
                            playing.set(false);
                        }
                    })
                    .child(div().inert(move || !data.with(|p| p.interactive)).child(children))
                    .child(
                        div()
                            .position(Position::Absolute)
                            .inset(0.0)
                            .aria_hidden(true)
                            .pass_through()
                            .translate_x(move || Calc::fraction(cursor.with(|p| p.x)))
                            .translate_y(move || Calc::fraction(cursor.with(|p| p.y)))
                            .transition(Properties::TRANSFORM)
                            .duration_ms(move || travel.get())
                            .ease(crate::motion::EASE_IN_OUT)
                            .child(
                                text("➤")
                                    .position(Position::Absolute)
                                    .top(0.0)
                                    .left(0.0)
                                    .text_size(21.0)
                                    .text_color(move || c.get().accent),
                            )
                            .child(dynamic_view(
                                move || ring.get(),
                                move |n| {
                                    (*n != 0).then(|| {
                                        div()
                                            .named("recording-click-ring")
                                            .position(Position::Absolute)
                                            .left(-13.0)
                                            .top(-13.0)
                                            .size(26.0)
                                            .radius(13.0)
                                            .border(2.0)
                                            .border_color(move || c.get().accent)
                                            .opacity(0.0)
                                            .animation(Animation::new(
                                                vec![gui::motion::Keyframe::new(
                                                    0.0,
                                                    gui::motion::Pose::default().opacity(Some(0.9)),
                                                )],
                                                0.28,
                                                crate::motion::EASE_OUT,
                                            ))
                                    })
                                },
                            )),
                    )
                    .child(show(
                        move || !keys.with(Vec::is_empty),
                        move || {
                            panel(0.0)
                                .named("recording-keys")
                                .position(Position::Absolute)
                                .bottom(12.0)
                                .left(Length::Fraction(0.5))
                                .translate_x(Calc::fraction(-0.5))
                                .pass_through()
                                .aria_hidden(true)
                                .animation(crate::motion::fade_in(0.18))
                                .child(text_bound(move || keys.with(|k| k.join(" + "))))
                        },
                    )),
            )
            .child(show(
                move || data.with(|p| p.controls),
                move || {
                    let timer = restart_timer.clone();
                    row(6.0)
                        .role(Role::Toolbar)
                        .child(button(
                            "recording-play",
                            move || {
                                data.with(|p| {
                                    format!(
                                        "{} {}",
                                        if done.get() {
                                            "Replay"
                                        } else if playing.get().unwrap_or(false) {
                                            "Pause"
                                        } else {
                                            "Play"
                                        },
                                        p.label
                                    )
                                })
                            },
                            || false,
                            move || {
                                if done.get_untracked() {
                                    if let Some(id) = timer.take() {
                                        clock::cancel(id);
                                    }
                                    replay_reset();
                                    playing.set(true);
                                } else {
                                    playing.set(!playing.get_untracked().unwrap_or(false));
                                }
                            },
                        ))
                        .child(
                            div()
                                .named("recording-progress")
                                .role(Role::ProgressIndicator)
                                .aria_label("Recording progress")
                                .aria_value_range(move || {
                                    gui::ValueRange::default().min(0.0).max(1.0).now(Some(progress()))
                                })
                                .flex_grow(1.0)
                                .height(4.0)
                                .radius(2.0)
                                .background(move || c.get().border)
                                .child(
                                    div()
                                        .height(4.0)
                                        .radius(2.0)
                                        .width(move || {
                                            Length::Fraction(unit(
                                                f32::from(
                                                    u16::try_from(
                                                        index.get().saturating_mul(1000)
                                                            / data.with(|p| p.script.0.len()).max(1),
                                                    )
                                                    .unwrap_or(1000),
                                                ) / 1000.0,
                                            ))
                                        })
                                        .background(move || c.get().accent),
                                ),
                        )
                },
            ))
    })
    .into_element()
}
