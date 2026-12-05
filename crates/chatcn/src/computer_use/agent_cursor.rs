//! The agent's pointer drawn over a screen: it glides to each new point, names the action beside it and rings
//! each click once it lands.

use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{once::component, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Animation, Callback, Computed, Element, Scope, Signal, div, icon, text_bound};

use super::glyphs;
use super::parts::{ActionKind, announcer, glyph, row};
use crate::theme::use_chatcn;
use crate::{motion, read};

/// The action the cursor is doing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CursorAction {
    /// Its id: a new click id rings once when the cursor lands.
    pub id: Option<String>,
    /// What kind of action.
    pub kind: ActionKind,
    /// What the label says (`Click Add to cart`).
    pub label: String,
}

impl CursorAction {
    /// An action of `kind` labelled `label`, with no id.
    #[must_use]
    pub fn new(kind: ActionKind, label: impl Into<String>) -> Self {
        Self {
            id: None,
            kind,
            label: label.into(),
        }
    }

    /// With the id `id`.
    #[must_use]
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }
}

/// Whether the cursor is working.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorState {
    /// Working: full ink, the label shown.
    #[default]
    Active,
    /// Waiting: dimmed, the label folded to the idle label.
    Idle,
    /// Not drawn.
    Hidden,
}

/// The cursor's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AgentCursorProps {
    /// The pointer tip across the screen, 0 to 1 from the left.
    pub x: f32,
    /// The pointer tip down the screen, 0 to 1 from the top.
    pub y: f32,
    /// What it is doing.
    pub action: Option<CursorAction>,
    /// Active, idle or hidden.
    pub state: CursorState,
    /// Who the cursor is, set before the action in the label.
    pub name: Option<String>,
    /// The label while idle (none folds it away).
    pub idle_label: Option<String>,
    /// A fading tail behind each glide.
    pub trail: bool,
    /// The glide's speed multiplier.
    pub speed: f32,
    /// Announce each new action politely.
    pub announce: bool,
    /// Called each time the cursor lands.
    pub on_arrive: Option<Callback<()>>,
}

impl Default for AgentCursorProps {
    fn default() -> Self {
        Self {
            x: 0.5,
            y: 0.5,
            action: None,
            state: CursorState::Active,
            name: None,
            idle_label: None,
            trail: true,
            speed: 1.0,
            announce: true,
            on_arrive: None,
        }
    }
}

impl AgentCursorProps {
    setters!(
        x: f32,
        y: f32,
        action: Option<CursorAction>,
        state: CursorState,
        name: Option<String>,
        idle_label: Option<String>,
        trail: bool,
        speed: f32,
        announce: bool
    );

    /// The tip at `(x, y)`, fractions of the screen.
    #[must_use]
    pub fn at(mut self, x: f32, y: f32) -> Self {
        self.x = x;
        self.y = y;
        self
    }

    /// Hear each landing.
    #[must_use]
    pub fn on_arrive(mut self, f: impl Fn() + 'static) -> Self {
        self.on_arrive = Some(Callback::new(move |()| f()));
        self
    }
}

/// The ring's time, milliseconds.
pub const RING_MS: u64 = 520;
/// The jump's fade under reduced motion, milliseconds.
pub const REDUCED_MS: u64 = 160;

/// How long a glide of `distance` (in screen fractions) takes at `speed`: 280 to 720 ms by distance, divided by
/// the speed (a speed at or below zero counts as one).
#[must_use]
pub fn glide_ms(distance: f32, speed: f32) -> u64 {
    let speed = if speed.is_finite() && speed > 0.0 { speed } else { 1.0 };
    let reach = (distance / 0.8).clamp(0.0, 1.0);
    let ms = (280.0 + 440.0 * reach) / speed;
    let ms = ms.clamp(1.0, 7_200.0);
    Duration::from_secs_f32(ms / 1000.0)
        .as_millis()
        .try_into()
        .unwrap_or(720)
}

fn clamp01(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

/// A builder for the cursor.
#[must_use]
pub struct AgentCursor {
    props: Value<AgentCursorProps>,
}

/// The agent's pointer over the screen it fills: place it in a positioned box that holds the screen. It lets the
/// pointer through and is hidden from the reader; each new action is announced once.
pub fn agent_cursor<M>(props: impl IntoValue<AgentCursorProps, M>) -> AgentCursor {
    AgentCursor {
        props: props.into_value(),
    }
}

impl IntoElement for AgentCursor {
    fn into_element(self) -> Element {
        let props = self.props;
        component(move || {
            let c = use_chatcn();
            let live = props.clone();
            let data = Computed::new(move || read(&props));
            let point = Computed::new(move || data.with(|p| (clamp01(p.x), clamp01(p.y))));
            let click_id = Computed::new(move || {
                data.with(|p| {
                    p.action
                        .as_ref()
                        .filter(|a| a.kind == ActionKind::Click)
                        .and_then(|a| a.id.clone())
                })
            });
            let scope = Scope::new();
            // Where the last glide started, how long it takes, and whether it is under way.
            let from = Signal::new(point.get_untracked());
            let glide = Signal::new(0_u64);
            let moving = Signal::new(false);
            let ring = Signal::new(None::<String>);
            let rung = Signal::new(None::<String>);
            let land_timer = Signal::new(None::<TimerId>);
            let ring_timer = Signal::new(None::<TimerId>);

            let play_ring = move || {
                let id = click_id.get_untracked();
                if id.is_none() || id == rung.get_untracked() || !scope.is_alive() {
                    return;
                }
                rung.set(id.clone());
                ring.set(id);
                if let Some(t) = ring_timer.get_untracked() {
                    clock::cancel(t);
                }
                let t = scope.run(|| clock::after(Duration::from_millis(RING_MS), move || ring.set(None)));
                ring_timer.set(Some(t));
            };
            let land = move || {
                moving.set(false);
                land_timer.set(None);
                play_ring();
                let arrive = gui::untrack(|| read(&live).on_arrive);
                if let Some(f) = arrive {
                    f.call(());
                }
            };
            // A new point glides from wherever the cursor is drawn now: the transition retargets from there.
            let _glide = gui::watch(
                move || point.get(),
                move |to, was| {
                    if let Some(t) = land_timer.get_untracked() {
                        clock::cancel(t);
                    }
                    let distance = (to.0 - was.0).hypot(to.1 - was.1);
                    let ms = if gui::environment::reduced_motion() {
                        REDUCED_MS
                    } else {
                        glide_ms(distance, data.with_untracked(|p| p.speed))
                    };
                    from.set(*was);
                    glide.set(ms);
                    moving.set(true);
                    let land = land.clone();
                    let t = scope.run(move || clock::after(Duration::from_millis(ms), land));
                    land_timer.set(Some(t));
                },
            );
            // A new click where the cursor already rests rings at once; one that comes with a glide rings on landing.
            let _click = gui::watch(
                move || click_id.get(),
                move |_, _| {
                    if !moving.get_untracked() {
                        play_ring();
                    }
                },
            );
            play_ring();

            let left = move || pct(point.get().0 * 100.0);
            let top = move || pct(point.get().1 * 100.0);
            let state = Computed::new(move || data.with(|p| p.state));
            let flip_x = Computed::new(move || point.get().0 > 0.72);
            let flip_y = Computed::new(move || point.get().1 > 0.86);
            let label_words = Computed::new(move || {
                data.with(|p| match p.state {
                    CursorState::Active => p.action.as_ref().map(|a| a.label.clone()),
                    CursorState::Idle => p.idle_label.clone(),
                    CursorState::Hidden => None,
                })
            });
            let reduced = || gui::environment::reduced_motion();
            let glide_time = move || {
                if reduced() {
                    0.0
                } else {
                    f32::from(u16::try_from(glide.get()).unwrap_or(u16::MAX))
                }
            };

            div()
                .named("agent-cursor")
                .position(Position::Absolute)
                .inset(Edges::all(Length::Px(0.0)))
                .pass_through_all(true)
                .child(
                    div()
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .inset(Edges::all(Length::Px(0.0)))
                        .opacity(move || match state.get() {
                            CursorState::Active => 1.0,
                            CursorState::Idle => 0.55,
                            CursorState::Hidden => 0.0,
                        })
                        .transition(Properties::OPACITY)
                        .duration_ms(motion::FAST * 1000.0)
                        // The tail: a dot where the glide began, fading out over the glide.
                        .child(show(
                            move || moving.get() && data.with(|p| p.trail) && !gui::environment::reduced_motion(),
                            move || {
                                let (fx, fy) = from.get_untracked();
                                let secs = f32::from(u16::try_from(glide.get_untracked()).unwrap_or(720)) / 1000.0;
                                div()
                                    .named("agent-cursor-trail")
                                    .position(Position::Absolute)
                                    .left(pct(fx * 100.0))
                                    .top(pct(fy * 100.0))
                                    .size(6.0)
                                    .margin_left(Length::Px(-3.0))
                                    .margin_top(Length::Px(-3.0))
                                    .radius(3.0)
                                    .opacity(0.0)
                                    .background(move || Some(c.get().fg))
                                    .animation(Animation::new(
                                        vec![Keyframe::new(0.0, Pose::default().opacity(Some(0.5)))],
                                        secs,
                                        motion::EASE_OUT,
                                    ))
                            },
                        ))
                        // The pointer and its ring move together on one anchor.
                        .child(
                            div()
                                .named("agent-cursor-pointer")
                                .position(Position::Absolute)
                                .left(left)
                                .top(top)
                                .width(0.0)
                                .height(0.0)
                                .transition(Properties::INSET)
                                .duration_ms(glide_time)
                                .ease(motion::EASE_IN_OUT)
                                .child(show(
                                    move || ring.get().is_some(),
                                    move || {
                                        let to = Pose::default().opacity(Some(0.0));
                                        let to = if gui::environment::reduced_motion() {
                                            to
                                        } else {
                                            to.scale(Some(1.8))
                                        };
                                        div()
                                            .named("agent-cursor-ring")
                                            .position(Position::Absolute)
                                            .left(Length::Px(-11.0))
                                            .top(Length::Px(-11.0))
                                            .size(22.0)
                                            .radius(11.0)
                                            .border(2.0)
                                            .opacity(0.0)
                                            .border_color(move || Some(c.get().fg))
                                            .animation(Animation::new(
                                                vec![
                                                    Keyframe::new(
                                                        0.0,
                                                        Pose::default().opacity(Some(0.9)).scale(Some(0.6)),
                                                    ),
                                                    Keyframe::new(1.0, to),
                                                ],
                                                f32::from(u16::try_from(RING_MS).unwrap_or(520)) / 1000.0,
                                                motion::EASE_OUT,
                                            ))
                                    },
                                ))
                                .child(
                                    div()
                                        .position(Position::Absolute)
                                        .left(Length::Px(-3.0))
                                        .top(Length::Px(-3.0))
                                        .icon_size(20.0)
                                        .text_color(move || c.get().fg)
                                        .child(icon(glyphs::mouse_pointer())),
                                ),
                        )
                        // The label trails the pointer on a slower, settling transition and flips near the edges.
                        .child(show(
                            move || label_words.with(Option::is_some),
                            move || {
                                div()
                                    .position(Position::Absolute)
                                    .left(left)
                                    .top(top)
                                    .width(0.0)
                                    .height(0.0)
                                    .transition(Properties::INSET)
                                    .duration_ms(move || glide_time() * 1.15)
                                    .ease(motion::EASE_OUT)
                                    .child(
                                        row(6.0)
                                            .named("agent-cursor-label")
                                            .position(Position::Absolute)
                                            .left(move || Length::Px(if flip_x.get() { -10.0 } else { 14.0 }))
                                            .top(move || Length::Px(if flip_y.get() { -36.0 } else { 16.0 }))
                                            .translate_x(move || Calc {
                                                fraction: if flip_x.get() { -1.0 } else { 0.0 },
                                                px: 0.0,
                                                ch: 0.0,
                                            })
                                            .padding_x(10.0)
                                            .padding_y(4.0)
                                            .radius(999.0)
                                            .nowrap(true)
                                            .background(move || {
                                                Some(if state.get() == CursorState::Idle {
                                                    c.get().surface
                                                } else {
                                                    c.get().fg
                                                })
                                            })
                                            .text_color(move || {
                                                if state.get() == CursorState::Idle {
                                                    c.get().fg
                                                } else {
                                                    c.get().bg
                                                }
                                            })
                                            .border(1.0)
                                            .border_color(move || Some(c.get().border))
                                            .text_size(12.0)
                                            .font_weight(600)
                                            .child(show(
                                                move || {
                                                    state.get() == CursorState::Active
                                                        && data.with(|p| p.action.is_some())
                                                },
                                                move || {
                                                    gui::component::dynamic_view(
                                                        move || {
                                                            data.with(|p| p.action.as_ref().map(|a| a.kind))
                                                                .unwrap_or_default()
                                                        },
                                                        |kind| glyph(kind.glyph(), 12.0),
                                                    )
                                                },
                                            ))
                                            .child(show(
                                                move || {
                                                    state.get() == CursorState::Active
                                                        && data.with(|p| p.name.is_some())
                                                },
                                                move || {
                                                    text_bound(move || {
                                                        data.with(|p| p.name.clone()).unwrap_or_default()
                                                    })
                                                    .font_weight(500)
                                                    .opacity(0.6)
                                                },
                                            ))
                                            .child(text_bound(move || label_words.get().unwrap_or_default())),
                                    )
                            },
                        )),
                )
                .child(announcer("agent-cursor-status", move || {
                    data.with(|p| {
                        if !p.announce || p.state == CursorState::Hidden {
                            return String::new();
                        }
                        let words = match p.state {
                            CursorState::Idle => p.idle_label.clone().unwrap_or_default(),
                            _ => p.action.as_ref().map(|a| a.label.clone()).unwrap_or_default(),
                        };
                        match (&p.name, words.is_empty()) {
                            (_, true) => String::new(),
                            (Some(name), false) => format!("{name}: {words}"),
                            (None, false) => words,
                        }
                    })
                }))
        })
        .into_element()
    }
}
