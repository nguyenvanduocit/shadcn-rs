//! Session state badge: the six states an agent session is in (pending, working, needs you, error, done, stale),
//! each with its own glyph and word so it reads without the hue. Four forms share them:
//!
//! - [`session_state_badge`]: a pill (filled, outlined, plain for rows, or the glyph alone for dense tables); its
//!   word is a polite live region, heard once per change.
//! - [`session_state_ring`]: a ring around an avatar, named for the agent and its state; working turns an arc, and
//!   the states that need a look add a mark at the corner.
//! - [`session_state_summary`]: a fleet split into one bar with counts, busiest first, described in words.
//! - [`session_state_timeline`]: one session as blocks as long as each state lasted, with the time spent waiting
//!   for a person called out.
//!
//! The glyph and the ring's mark crossfade for 150 ms on a real change, never on first paint; the arc turns once
//! every 1.2 s and holds still under reduced motion.

use std::time::Duration;

use gui::component::{dynamic_view, each, once, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Animation, Color, ComponentElement, Computed, Element, Figure, Icon, Live, Path, Role, Signal, div, figures, icon,
    text_bound,
};

use crate::agents::glyphs;
use crate::agents::parts::{arc, glyph_layer, use_now};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where an agent session is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SessionState {
    /// Not started.
    #[default]
    Pending,
    /// Working.
    Active,
    /// Waiting on a person: an approval, an answer.
    AwaitingInput,
    /// Failed.
    Error,
    /// Finished.
    Complete,
    /// Still running, but gone quiet.
    Stale,
}

impl SessionState {
    /// Every state, in the docs' order.
    pub const ALL: [Self; 6] = [
        Self::Pending,
        Self::Active,
        Self::AwaitingInput,
        Self::Error,
        Self::Complete,
        Self::Stale,
    ];

    /// Its word: "Needs you".
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Active => "Working",
            Self::AwaitingInput => "Needs you",
            Self::Error => "Error",
            Self::Complete => "Done",
            Self::Stale => "Stale",
        }
    }

    /// The contract's name: `awaiting-input`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Active => "active",
            Self::AwaitingInput => "awaiting-input",
            Self::Error => "error",
            Self::Complete => "complete",
            Self::Stale => "stale",
        }
    }

    /// The state a contract name gives.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }

    /// Whether a person should look: needs you or error.
    #[must_use]
    pub const fn needs_attention(self) -> bool {
        matches!(self, Self::AwaitingInput | Self::Error)
    }

    /// Its colour: blue working, amber needs you, green done, red error, gray waits or went quiet.
    #[must_use]
    pub fn tint(self, c: ChatcnHandle) -> Color {
        let t = c.get();
        match self {
            Self::Active => t.status.blue.fg,
            Self::AwaitingInput => t.status.amber.fg,
            Self::Error => t.status.red.fg,
            Self::Complete => t.status.green.fg,
            Self::Pending | Self::Stale => t.fg_subtle,
        }
    }

    /// The glyph, decorative.
    pub(crate) fn glyph(self, size: f32) -> Element {
        match self {
            Self::Pending => icon(Icon::CircleDashed).into_element(),
            Self::Active => shadcn::spinner().size(size).into_element(),
            Self::AwaitingInput => icon(crate::icons::hand()).into_element(),
            Self::Error => icon(Icon::CircleX).into_element(),
            Self::Complete => icon(Icon::Check).into_element(),
            Self::Stale => icon(glyphs::hourglass()).into_element(),
        }
    }
}

/// The glyph of `state` in a box `size` wide that crossfades on a real change.
pub(crate) fn state_glyph(
    c: ChatcnHandle,
    name: &'static str,
    state: impl Fn() -> SessionState + Copy + 'static,
    size: f32,
) -> gui::Div {
    let changed = Signal::new(false);
    let _seen = gui::watch(state, move |_, _| changed.set(true));
    div()
        .named(name)
        .aria_hidden(true)
        .size(size)
        .flex_shrink(0.0)
        .position(Position::Relative)
        .icon_size(size)
        .text_color(move || state().tint(c))
        .child(dynamic_view(state, move |s: &SessionState| {
            glyph_layer("session-state-glyph-layer", gui::untrack(|| changed.get())).child(s.glyph(size - 2.0))
        }))
}

/// How a badge looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SessionStateVariant {
    /// A pill on a fill.
    #[default]
    Badge,
    /// A pill with a hairline and no fill.
    Outline,
    /// The glyph and the word, for rows that have a surface.
    Plain,
    /// The glyph alone; the word stays for readers.
    Icon,
}

/// How big.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SessionStateSize {
    /// Small.
    Sm,
    /// Medium.
    #[default]
    Md,
    /// Large (the ring only).
    Lg,
}

/// What a session state badge shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SessionStateBadgeProps {
    /// The state.
    pub state: SessionState,
    /// Replaces the word: "Needs approval".
    pub label: Option<String>,
    /// Badge, outline, plain or the glyph alone.
    pub variant: SessionStateVariant,
    /// Small or medium.
    pub size: SessionStateSize,
    /// Its word is a polite live region. On by default; off in lists where many change together.
    pub announce: bool,
}

impl Default for SessionStateBadgeProps {
    fn default() -> Self {
        Self {
            state: SessionState::Pending,
            label: None,
            variant: SessionStateVariant::Badge,
            size: SessionStateSize::Md,
            announce: true,
        }
    }
}

impl SessionStateBadgeProps {
    setters!(
        state: SessionState,
        label: Option<String>,
        variant: SessionStateVariant,
        size: SessionStateSize,
        announce: bool,
    );

    /// A badge for `state`.
    #[must_use]
    pub fn new(state: SessionState) -> Self {
        Self {
            state,
            ..Self::default()
        }
    }
}

/// A session state badge showing `props` (a value, or a closure that reads the session).
#[must_use]
pub fn session_state_badge<M>(props: impl IntoValue<SessionStateBadgeProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&props));
        let state = Computed::new(move || data.with(|p| p.state));
        let variant = Computed::new(move || data.with(|p| p.variant));
        let small = Computed::new(move || data.with(|p| p.size == SessionStateSize::Sm));
        let pill = move || matches!(variant.get(), SessionStateVariant::Badge | SessionStateVariant::Outline);
        let word = move || data.with(|p| p.label.clone().unwrap_or_else(|| p.state.label().to_owned()));
        let glyph_size = 14.0;
        div()
            .named("session-state-badge")
            .display(Display::Flex)
            .align_items(Align::Center)
            .flex_shrink(0.0)
            .gap(6.0)
            .height(move || if !pill() || small.get() { 20.0 } else { 26.0 })
            .padding_x(move || {
                if !pill() {
                    0.0
                } else if small.get() {
                    6.0
                } else {
                    9.0
                }
            })
            .radius(999.0)
            .background(move || (variant.get() == SessionStateVariant::Badge).then(|| c.get().fill))
            .border(move || {
                if variant.get() == SessionStateVariant::Outline {
                    1.0
                } else {
                    0.0
                }
            })
            .border_color(move || c.get().border)
            .text_size(move || if small.get() { 12.0 } else { 13.0 })
            .font_weight(500)
            .nowrap(true)
            .child(state_glyph(
                c,
                "session-state-badge-glyph",
                move || state.get(),
                glyph_size,
            ))
            .child(
                text_bound(word)
                    .named("session-state-badge-label")
                    .role(move || {
                        if data.with(|p| p.announce) {
                            Role::Status
                        } else {
                            Role::Label
                        }
                    })
                    .aria_live(move || {
                        if data.with(|p| p.announce) {
                            Live::Polite
                        } else {
                            Live::Off
                        }
                    })
                    .text_color(move || {
                        if state.get() == SessionState::Error {
                            c.get().status.red.fg
                        } else {
                            c.get().fg
                        }
                    })
                    // The glyph alone: the word stays for readers, drawn nowhere.
                    .position(move || {
                        if variant.get() == SessionStateVariant::Icon {
                            Position::Absolute
                        } else {
                            Position::Relative
                        }
                    })
                    .width(move || {
                        if variant.get() == SessionStateVariant::Icon {
                            Length::Px(1.0)
                        } else {
                            Length::Auto
                        }
                    })
                    .overflow(Overflow::Hidden)
                    .opacity(move || {
                        if variant.get() == SessionStateVariant::Icon {
                            0.0
                        } else {
                            1.0
                        }
                    }),
            )
    })
}

/// What a session state ring shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct SessionStateRingProps {
    /// The state.
    pub state: SessionState,
    /// Who the avatar is, for the name: "Release agent".
    pub name: Option<String>,
    /// The avatar's initials: "RN".
    pub initials: String,
    /// Small, medium or large.
    pub size: SessionStateSize,
}

impl SessionStateRingProps {
    setters!(state: SessionState, name: Option<String>, initials: String, size: SessionStateSize);

    /// A ring for `state` around `initials`.
    #[must_use]
    pub fn new(state: SessionState, initials: impl Into<String>) -> Self {
        Self {
            state,
            initials: initials.into(),
            ..Self::default()
        }
    }
}

/// The ring's diameter for `size`.
const fn ring_size(size: SessionStateSize) -> f32 {
    match size {
        SessionStateSize::Sm => 28.0,
        SessionStateSize::Md => 36.0,
        SessionStateSize::Lg => 48.0,
    }
}

/// The ring's stroke: a circle, dashed for the gray states, a quarter arc while working.
fn ring_figures(state: SessionState, color: Color, d: f32) -> Vec<Figure> {
    let w = 1.5;
    let rad = (d - w) / 2.0;
    let mid = d / 2.0;
    match state {
        SessionState::Active => {
            // A quarter turn from the top.
            vec![arc(mid, mid, rad, 0.0, 0.25).stroke(color, w)]
        }
        SessionState::Pending | SessionState::Stale => {
            let dashed = Path::circle(mid, mid, rad)
                .build()
                .dashed(&gui::Dash::default().array(vec![3.0, 3.0]));
            let mut ring = Path::circle(mid, mid, rad).stroke(color, w);
            ring.path = dashed;
            vec![ring]
        }
        SessionState::AwaitingInput | SessionState::Error | SessionState::Complete => {
            vec![Path::circle(mid, mid, rad).stroke(color, w)]
        }
    }
}

/// A ring around an avatar: one image named for the agent and its state.
#[must_use]
pub fn session_state_ring<M>(props: impl IntoValue<SessionStateRingProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&props));
        let state = Computed::new(move || data.with(|p| p.state));
        let d = Computed::new(move || ring_size(data.with(|p| p.size)));
        let changed = Signal::new(false);
        let _seen = gui::watch(move || state.get(), move |_, _| changed.set(true));
        let spin = Animation::new(
            vec![Keyframe::new(1.0, Pose::default().rotate(Some(360.0)))],
            1.2,
            gui::Easing::Linear,
        )
        .infinite();
        div()
            .named("session-state-ring")
            .role(Role::Image)
            .aria_label(move || {
                Some(data.with(|p| match &p.name {
                    Some(n) => format!("{n}, {}", p.state.label()),
                    None => p.state.label().to_owned(),
                }))
            })
            .position(Position::Relative)
            .flex_shrink(0.0)
            .size(move || d.get())
            .child(
                div()
                    .aria_hidden(true)
                    .position(Position::Absolute)
                    .inset(3.0)
                    .radius(999.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .background(move || c.get().fill)
                    .text_color(move || c.get().fg_muted)
                    .text_size(move || if d.get() < 32.0 { 10.0 } else { 12.0 })
                    .font_weight(600)
                    .child(text_bound(move || data.with(|p| p.initials.clone()))),
            )
            .child(dynamic_view(
                move || (state.get(), state.get().tint(c).to_rgba8(), d.get().to_bits()),
                move |(s, _, bits): &(SessionState, [u8; 4], u32)| {
                    let size = f32::from_bits(*bits);
                    let color = gui::untrack(|| s.tint(c));
                    let ring = div()
                        .named("session-state-ring-stroke")
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .inset(0.0)
                        .child(figures(ring_figures(*s, color, size)).size(size));
                    if *s == SessionState::Active && !motion::reduced() {
                        ring.animation(spin.clone()).into_element()
                    } else {
                        ring.into_element()
                    }
                },
            ))
            .child(dynamic_view(
                move || state.get(),
                move |s: &SessionState| {
                    let mark = match s {
                        SessionState::AwaitingInput
                        | SessionState::Error
                        | SessionState::Complete
                        | SessionState::Stale => Some(*s),
                        SessionState::Pending | SessionState::Active => None,
                    };
                    match mark {
                        Some(s) => {
                            let animate = gui::untrack(|| changed.get());
                            let layer = div()
                                .named("session-state-ring-mark")
                                .aria_hidden(true)
                                .position(Position::Absolute)
                                .right(-2.0)
                                .bottom(-2.0)
                                .size(14.0)
                                .radius(999.0)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .justify_content(Justify::Center)
                                .background(move || c.get().card)
                                .icon_size(10.0)
                                .text_color(move || s.tint(c))
                                .child(s.glyph(9.0));
                            if animate {
                                layer.animation(motion::swap_in(0.9)).into_element()
                            } else {
                                layer.into_element()
                            }
                        }
                        None => div().into_element(),
                    }
                },
            ))
    })
}

/// What a fleet summary shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct SessionStateSummaryProps {
    /// The heading: "Agents".
    pub title: Option<String>,
    /// A line under the heading: "billing-api, this morning".
    pub description: Option<String>,
    /// Sessions per state; a state not listed counts none.
    pub counts: Vec<(SessionState, u32)>,
    /// Hides the legend.
    pub compact: bool,
}

impl SessionStateSummaryProps {
    setters!(title: Option<String>, description: Option<String>, counts: Vec<(SessionState, u32)>, compact: bool);

    /// A summary of `counts`.
    #[must_use]
    pub fn new(counts: Vec<(SessionState, u32)>) -> Self {
        Self {
            counts,
            ..Self::default()
        }
    }

    /// The states with sessions, busiest first (ties in the docs' order).
    #[must_use]
    pub fn ranked(&self) -> Vec<(SessionState, u32)> {
        let mut v: Vec<(SessionState, u32)> = SessionState::ALL
            .into_iter()
            .map(|s| {
                let n = self
                    .counts
                    .iter()
                    .filter(|(k, _)| *k == s)
                    .map(|(_, n)| *n)
                    .sum::<u32>();
                (s, n)
            })
            .filter(|(_, n)| *n > 0)
            .collect();
        v.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        v
    }

    /// The split in words: "3 working, 1 error, 1 done".
    #[must_use]
    pub fn words(&self) -> String {
        let parts: Vec<String> = self
            .ranked()
            .iter()
            .map(|(s, n)| format!("{n} {}", s.label().to_lowercase()))
            .collect();
        if parts.is_empty() {
            "No sessions".to_owned()
        } else {
            parts.join(", ")
        }
    }
}

/// A fleet split into one bar with counts, busiest first.
#[must_use]
pub fn session_state_summary<M>(props: impl IntoValue<SessionStateSummaryProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&props));
        let ranked = move || data.with(SessionStateSummaryProps::ranked);
        let total = move || data.with(|p| p.ranked().iter().map(|(_, n)| *n).sum::<u32>());
        div()
            .named("session-state-summary")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(10.0)
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Start)
                    .gap(8.0)
                    .child(
                        div()
                            .flex_grow(1.0)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(2.0)
                            .child(
                                text_bound(move || data.with(|p| p.title.clone().unwrap_or_default()))
                                    .font_weight(600)
                                    .text_size(14.0),
                            )
                            .child(show(
                                move || data.with(|p| p.description.is_some()),
                                move || {
                                    text_bound(move || data.with(|p| p.description.clone().unwrap_or_default()))
                                        .text_size(12.0)
                                        .text_color(move || c.get().fg_subtle)
                                },
                            )),
                    )
                    .child(
                        text_bound(move || total().to_string())
                            .named("session-state-summary-total")
                            .tabular_nums(true)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle),
                    ),
            )
            .child(
                div()
                    .named("session-state-summary-bar")
                    .role(Role::Image)
                    .aria_label(move || {
                        Some(data.with(|p| {
                            format!(
                                "{}: {}",
                                p.title.clone().unwrap_or_else(|| "Sessions".to_owned()),
                                p.words()
                            )
                        }))
                    })
                    .display(Display::Flex)
                    .gap(2.0)
                    .height(4.0)
                    .radius(999.0)
                    .overflow(Overflow::Hidden)
                    .background(move || c.get().fill)
                    .child(each(
                        ranked,
                        |(s, _)| *s,
                        move |row| {
                            div()
                                .named("session-state-summary-segment")
                                .flex_basis(0.0)
                                .flex_grow(move || {
                                    row.with_item(|(_, n)| f32::from(u16::try_from(*n).unwrap_or(u16::MAX)))
                                })
                                .background(move || row.with_item(|(s, _)| s.tint(c)))
                        },
                    )),
            )
            .child(show(
                move || !data.with(|p| p.compact),
                move || {
                    div()
                        .named("session-state-summary-legend")
                        .aria_hidden(true)
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .column_gap(16.0)
                        .row_gap(6.0)
                        .text_size(12.0)
                        .child(each(
                            ranked,
                            |(s, _)| *s,
                            move |row| {
                                let state = move || row.with_item(|(s, _)| *s);
                                div()
                                    .named("session-state-summary-item")
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(6.0)
                                    .child(state_glyph(c, "session-state-summary-glyph", state, 12.0))
                                    .child(
                                        text_bound(move || row.with_item(|(_, n)| n.to_string()))
                                            .font_weight(600)
                                            .tabular_nums(true),
                                    )
                                    .child(
                                        text_bound(move || state().label().to_lowercase())
                                            .text_color(move || c.get().fg_muted),
                                    )
                            },
                        ))
                },
            ))
    })
}

/// One stretch of a session in one state, on `gui::clock`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SessionSpan {
    /// The state it was in.
    pub state: SessionState,
    /// When it began.
    pub start: Duration,
    /// When it ended; `None` runs to now.
    pub end: Option<Duration>,
}

impl SessionSpan {
    /// A span of `state` from `start` to `end`.
    #[must_use]
    pub const fn new(state: SessionState, start: Duration, end: Option<Duration>) -> Self {
        Self { state, start, end }
    }
}

/// What a session timeline shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct SessionStateTimelineProps {
    /// The spans, oldest first.
    pub spans: Vec<SessionSpan>,
    /// Where an open span runs to; the clock's time, ticking, when `None`.
    pub now: Option<Duration>,
    /// What the session is: "Release notes, this session".
    pub title: Option<String>,
}

impl SessionStateTimelineProps {
    setters!(spans: Vec<SessionSpan>, now: Option<Duration>, title: Option<String>);

    /// A timeline of `spans`.
    #[must_use]
    pub fn new(spans: Vec<SessionSpan>) -> Self {
        Self {
            spans,
            ..Self::default()
        }
    }
}

/// Minutes as the timeline writes them: "6 min", "1 h 4 min", "12 s" under a minute.
#[must_use]
pub fn format_span(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        format!("{s} s")
    } else if s < 3_600 {
        format!("{} min", s / 60)
    } else if s % 3_600 < 60 {
        format!("{} h", s / 3_600)
    } else {
        format!("{} h {} min", s / 3_600, (s % 3_600) / 60)
    }
}

/// One session laid out as blocks as long as each state lasted.
#[must_use]
pub fn session_state_timeline<M>(props: impl IntoValue<SessionStateTimelineProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&props));
        let open = move || data.with(|p| p.now.is_none() && p.spans.last().is_some_and(|s| s.end.is_none()));
        let ticking = use_now(Duration::from_secs(1), open);
        let now = move || data.with(|p| p.now).unwrap_or_else(|| ticking.get());
        let blocks = move || {
            let at = now();
            data.with(|p| {
                p.spans
                    .iter()
                    .enumerate()
                    .map(|(i, s)| (i, s.state, s.end.unwrap_or(at).saturating_sub(s.start).as_millis()))
                    .collect::<Vec<_>>()
            })
        };
        let total = move || {
            let at = now();
            data.with(|p| match (p.spans.first(), p.spans.last()) {
                (Some(a), Some(b)) => b.end.unwrap_or(at).saturating_sub(a.start),
                _ => Duration::ZERO,
            })
        };
        let waited = move || {
            let at = now();
            data.with(|p| {
                p.spans
                    .iter()
                    .filter(|s| s.state == SessionState::AwaitingInput)
                    .map(|s| s.end.unwrap_or(at).saturating_sub(s.start))
                    .sum::<Duration>()
            })
        };
        let words = move || {
            let mut w = format!("{} long", format_span(total()));
            let wait = waited();
            if !wait.is_zero() {
                w.push_str(&format!(", waited for you {}", format_span(wait)));
            }
            w.push_str(if open() { ", running now" } else { ", ended" });
            w
        };
        div()
            .named("session-state-timeline")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .child(show(
                move || data.with(|p| p.title.is_some()),
                move || {
                    text_bound(move || data.with(|p| p.title.clone().unwrap_or_default()))
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                },
            ))
            .child(
                div()
                    .named("session-state-timeline-bar")
                    .role(Role::Image)
                    .aria_label(move || Some(words()))
                    .display(Display::Flex)
                    .gap(3.0)
                    .height(6.0)
                    .child(each(
                        blocks,
                        |(i, _, _)| *i,
                        move |row| {
                            div()
                                .named("session-state-timeline-block")
                                .flex_basis(0.0)
                                .min_width(6.0)
                                .flex_grow(move || row.with_item(|(_, _, ms)| ms_weight(*ms)))
                                .radius(999.0)
                                .background(move || {
                                    row.with_item(|(_, s, _)| match s {
                                        SessionState::Pending | SessionState::Stale => c.get().fill_active,
                                        s => s.tint(c),
                                    })
                                })
                        },
                    )),
            )
            .child(
                div()
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle)
                    .child(text_bound(move || format_span(total())).named("session-state-timeline-total"))
                    .child(
                        div()
                            .flex_grow(1.0)
                            .display(Display::Flex)
                            .justify_content(Justify::Center)
                            .child(
                                text_bound(move || {
                                    let w = waited();
                                    if w.is_zero() {
                                        String::new()
                                    } else {
                                        format!("Waited for you {}", format_span(w))
                                    }
                                })
                                .named("session-state-timeline-waited")
                                .text_color(move || c.get().fg_muted),
                            ),
                    )
                    .child(text_bound(move || if open() { "Now" } else { "Done" }.to_owned())),
            )
    })
}

/// A block's grow weight from its milliseconds, in whole seconds (at least a sliver).
fn ms_weight(ms: u128) -> f32 {
    let secs = u16::try_from(ms / 1000).unwrap_or(u16::MAX);
    f32::from(secs).max(0.5)
}
