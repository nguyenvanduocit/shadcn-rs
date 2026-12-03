//! Message skeleton: the placeholder for thread history while it loads. User bubbles and assistant paragraphs
//! alternate with varied line lengths, drawn through the real [`message`](crate::conversation::message) layout, so
//! the messages that replace it land where it was.
//!
//! Nothing shows for the first 200 ms (the room is held from the first frame, so a fast load never flashes and
//! the fade moves nothing), then it fades in over 150 ms and pulses its opacity from 1 to 0.6 and back every 2 s.
//! Reduced motion stops the pulse and keeps the fade. It is one `status` region with a hidden label; the shapes are
//! hidden from assistive technology. Use it only for history: a reply that has not started is the thinking label.

use std::time::Duration;

use gui::clock;
use gui::component::once;
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::{Animation, Div, Element, Live, Role as AriaRole, Signal, div};

use crate::contract::Role;
use crate::conversation::message::{MessageAvatar, MessageLayout, MessageProps, message};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// One sketched message: who wrote it and how long it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MessageSkeletonItem {
    /// Its author.
    pub from: Role,
    /// Its lines; derived from [`Self::chars`] or the seed when `None`.
    pub lines: Option<u8>,
    /// Its text's length: the lines and the bubble's width follow it.
    pub chars: Option<usize>,
}

impl MessageSkeletonItem {
    setters!(lines: Option<u8>, chars: Option<usize>);

    /// A message from `from`.
    #[must_use]
    pub const fn new(from: Role) -> Self {
        Self {
            from,
            lines: None,
            chars: None,
        }
    }
}

/// What a skeleton sketches.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MessageSkeletonProps {
    /// Messages to sketch, when [`Self::items`] is empty.
    pub count: usize,
    /// The first author; turns alternate.
    pub start_with: Role,
    /// Hold the avatar gutter.
    pub avatar: bool,
    /// Match the messages' layout ([`MessageLayout::Auto`] or [`MessageLayout::Compact`]).
    pub layout: MessageLayout,
    /// Changes the line lengths; the same seed draws the same lines.
    pub seed: u64,
    /// The slow opacity pulse (off under reduced motion either way).
    pub pulse: bool,
    /// How long nothing shows.
    pub delay: Duration,
    /// The thread's shape, message by message; overrides `count` and `start_with`.
    pub items: Vec<MessageSkeletonItem>,
    /// What the reader hears.
    pub label: String,
}

impl Default for MessageSkeletonProps {
    fn default() -> Self {
        Self {
            count: 4,
            start_with: Role::User,
            avatar: false,
            layout: MessageLayout::Auto,
            seed: 0,
            pulse: true,
            delay: Duration::from_millis(200),
            items: Vec::new(),
            label: "Loading earlier messages".to_owned(),
        }
    }
}

impl MessageSkeletonProps {
    setters!(
        count: usize,
        start_with: Role,
        avatar: bool,
        layout: MessageLayout,
        seed: u64,
        pulse: bool,
        delay: Duration,
        items: Vec<MessageSkeletonItem>,
        label: String,
    );

    /// The messages it sketches, in order, each with its lines and its widths as fractions of the column (the last
    /// line shorter).
    #[must_use]
    pub fn shape(&self) -> Vec<(Role, Vec<f32>)> {
        let items: Vec<MessageSkeletonItem> = if self.items.is_empty() {
            (0..self.count)
                .map(|i| {
                    let other = if self.start_with == Role::User {
                        Role::Assistant
                    } else {
                        Role::User
                    };
                    MessageSkeletonItem::new(if i % 2 == 0 { self.start_with } else { other })
                })
                .collect()
        } else {
            self.items.clone()
        };
        let mut state = self.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0x2545_F491);
        let mut next = move || {
            // A fixed xorshift: the same seed always draws the same lengths (not randomness, a pattern).
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            f32::from(u8::try_from(state % 100).unwrap_or(0)) / 100.0
        };
        items
            .into_iter()
            .map(|item| {
                let user = item.from == Role::User;
                // About 75 characters fill a 68ch line in the prose face; a bubble wraps at 80 % of it.
                let per_line: usize = if user { 60 } else { 75 };
                let small = |n: usize| f32::from(u16::try_from(n).unwrap_or(u16::MAX));
                let (lines, last) = match (item.lines, item.chars) {
                    (Some(l), _) => (usize::from(l.max(1)), 0.4 + next() * 0.5),
                    (None, Some(chars)) => {
                        let full = chars.max(1).div_ceil(per_line);
                        let rest = chars
                            .max(1)
                            .saturating_sub(full.saturating_sub(1).saturating_mul(per_line));
                        (full, (small(rest) / small(per_line)).clamp(0.15, 1.0))
                    }
                    (None, None) if user => (if next() > 0.7 { 2 } else { 1 }, 0.3 + next() * 0.6),
                    (None, None) => {
                        let lines = match (next() > 0.4, next() > 0.7) {
                            (true, true) => 4,
                            (true, false) | (false, true) => 3,
                            (false, false) => 2,
                        };
                        (lines, 0.35 + next() * 0.45)
                    }
                };
                let mut widths: Vec<f32> = (1..lines).map(|_| 0.88 + next() * 0.12).collect();
                widths.push(last);
                (item.from, widths)
            })
            .collect()
    }
}

/// A bar standing for a line of text.
fn bar(c: ChatcnHandle, width: f32, line: f32, ink: bool) -> Div {
    div()
        .named("message-skeleton-line")
        .height(line)
        .width(pct(width * 100.0))
        .display(Display::Flex)
        .align_items(Align::Center)
        .child(
            div()
                .width(pct(100.0))
                .height(line / 2.0)
                .radius(line / 4.0)
                .background(move || if ink { c.get().fill_active } else { c.get().fill }),
        )
}

/// The pulse: opacity to 0.6 and back every 2 s on the in-out curve.
fn pulse() -> Animation {
    Animation::new(
        vec![Keyframe::new(0.5, Pose::default().opacity(Some(0.6)))],
        2.0,
        motion::EASE_IN_OUT,
    )
    .infinite()
}

/// A skeleton of the thread history.
#[must_use]
pub fn message_skeleton(props: MessageSkeletonProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let shown = Signal::new(props.delay.is_zero());
        if !props.delay.is_zero() {
            // The instance owns the timer: unmounting before it fires drops it with the scope.
            let _timer = clock::after(props.delay, move || {
                if shown.is_alive() {
                    shown.set(true);
                }
            });
        }
        let compact = props.layout == MessageLayout::Compact;
        let line = if compact { 22.0 } else { 24.0 };
        let wants_pulse = props.pulse;
        let messages = props.shape().into_iter().map(move |(from, widths)| {
            let user = from == Role::User;
            let count = widths.len();
            let longest = widths.iter().copied().fold(0.0_f32, f32::max);
            let bars = div()
                .named("message-skeleton-bars")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(if user {
                    // A bubble as wide as its longest line, out of the 80 % a bubble may take.
                    if count > 1 { 360.0 } else { 120.0 + longest * 240.0 }
                } else {
                    560.0
                })
                .max_width(pct(100.0))
                .children(widths.into_iter().map(move |w| bar(c, w, line, user)));
            let m = message(
                MessageProps::new(from)
                    .layout(if compact {
                        MessageLayout::Compact
                    } else {
                        MessageLayout::Auto
                    })
                    .animate(Some(false))
                    .announce(false),
            )
            .content(bars);
            if props.avatar {
                m.avatar(if user {
                    MessageAvatar::Name(String::new())
                } else {
                    MessageAvatar::Mark
                })
            } else {
                m
            }
        });
        div()
            .named("message-skeleton")
            .role(AriaRole::Status)
            .aria_live(Live::Polite)
            .aria_label(props.label)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(if compact { 16.0 } else { 24.0 })
            .width(pct(100.0))
            .opacity(move || if shown.get() { 1.0 } else { 0.0 })
            .transition(Properties::OPACITY)
            .duration_ms(motion::FAST * 1000.0)
            .child(
                div()
                    .named("message-skeleton-shapes")
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(if compact { 16.0 } else { 24.0 })
                    .animation(move || (wants_pulse && shown.get() && !motion::reduced()).then(pulse))
                    .children(messages),
            )
    })
    .into_element()
}
