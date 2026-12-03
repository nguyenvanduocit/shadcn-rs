//! Conversation: the thread's scroller. It follows the bottom only while the reader is there, lets go the moment
//! they scroll up, and scrolls each new user turn near the top so the reply has room; history loaded above keeps
//! the reader where they were.
//!
//! The engine is shadcn's message scroller (a virtual list, so a thread of a million messages builds only what is
//! in view): following the tail, anchoring a new turn, keeping the place on prepend and re-following content that
//! grows after it is drawn. This element sets chatcn's measure (a 720 px column, 24 px between turns), names the
//! viewport as a `log` that is not live (a reader is never fed tokens one by one), counts the turns that land
//! below while the reader is away, and tells the parts inside it what it knows ([`ConversationHandle`], read with
//! [`use_conversation`]): at the bottom, far from it, unread, jump to the bottom, announce.
//!
//! Turns there when it mounts never animate and never count as unread; a new user turn rises in over 200 ms and a
//! reply fades in over 150 ms (`message` reads that from here).

use std::time::Duration;

use gui::prelude::*;
use gui::{Computed, Div, Element, Live, Role, Signal, div};
use shadcn::{
    MessageScroller, MessageScrollerDefaultScrollPosition, MessageScrollerProps, message_scroller,
    message_scroller_provider,
};

use crate::contract::{ChatcnMessage, Role as From};
use crate::conversation::message::ThreadMounted;
use crate::theme::use_chatcn;

/// The room above the first turn and below the last, inside the viewport.
const VIEW_PAD: f32 = 24.0;

/// How the conversation scrolls.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ConversationProps {
    /// How close to the bottom counts as at it, in px.
    pub threshold: f32,
    /// Scroll a new user turn near the top.
    pub anchor: bool,
    /// The room above an anchored turn, in px.
    pub anchor_offset: f32,
    /// Open at the bottom (or at the top when false).
    pub initial: bool,
    /// The log's accessible name.
    pub label: String,
    /// The column's widest, in px.
    pub max_width: f32,
    /// The room between turns, in px.
    pub gap: f32,
}

impl Default for ConversationProps {
    fn default() -> Self {
        Self {
            threshold: 64.0,
            anchor: true,
            anchor_offset: 24.0,
            initial: true,
            label: "Conversation".to_owned(),
            max_width: 720.0,
            gap: 24.0,
        }
    }
}

impl ConversationProps {
    setters!(
        threshold: f32,
        anchor: bool,
        anchor_offset: f32,
        initial: bool,
        label: String,
        max_width: f32,
        gap: f32,
    );
}

/// What a conversation tells the parts inside it. `Clone`; read its state in bindings.
#[derive(Clone)]
pub struct ConversationHandle {
    scroller: MessageScroller,
    unread: Signal<usize>,
    said: Signal<String>,
}

impl ConversationHandle {
    /// Whether the reader is at the bottom (tracked).
    #[must_use]
    pub fn is_at_bottom(&self) -> bool {
        !self.scroller.scrollable().end
    }

    /// Whether it follows the bottom as content grows (tracked): the same as being there.
    #[must_use]
    pub fn is_sticky(&self) -> bool {
        self.is_at_bottom()
    }

    /// Whether the reader is more than a viewport above the bottom (tracked as the view moves).
    #[must_use]
    pub fn is_far(&self) -> bool {
        if !self.scroller.scrollable().end {
            return false;
        }
        let _moved = self.scroller.visibility();
        let list = self.scroller.list();
        let below = list.extent() - list.view_top() - f64::from(list.viewport_height());
        below > f64::from(list.viewport_height())
    }

    /// Turns that landed below while the reader was away (tracked).
    #[must_use]
    pub fn unread(&self) -> usize {
        if self.unread.is_alive() { self.unread.get() } else { 0 }
    }

    /// Jump to the bottom and follow it again.
    pub fn scroll_to_bottom(&self) {
        self.scroller.scroll_to_end();
        if self.unread.is_alive() {
            self.unread.set(0);
        }
    }

    /// Bring turn `index` near the top.
    pub fn scroll_to_turn(&self, index: usize) {
        let _ = self
            .scroller
            .scroll_to_message(index, shadcn::MessageScrollerScrollOptions::default());
    }

    /// Say `text` once through the conversation's polite region.
    pub fn announce(&self, text: impl Into<String>) {
        if self.said.is_alive() {
            self.said.set(text.into());
        }
    }

    /// The scroller underneath, for what this handle does not offer.
    #[must_use]
    pub fn scroller(&self) -> &MessageScroller {
        &self.scroller
    }
}

/// The conversation around, from inside it.
#[must_use]
pub fn use_conversation() -> Option<ConversationHandle> {
    gui::use_context::<ConversationHandle>()
}

/// A conversation being built.
#[must_use]
pub struct Conversation {
    props: ConversationProps,
    messages: gui::value::Value<Vec<ChatcnMessage>>,
    row: std::rc::Rc<dyn Fn(Computed<ChatcnMessage>) -> Element>,
    overlay: Vec<std::rc::Rc<dyn Fn() -> Element>>,
}

/// A conversation over `messages` (a value or a closure, keyed by message id); `row` draws one turn from its
/// message, which follows later versions of the same id.
pub fn conversation<M, E: IntoElement>(
    props: ConversationProps,
    messages: impl gui::value::IntoValue<Vec<ChatcnMessage>, M>,
    row: impl Fn(Computed<ChatcnMessage>) -> E + 'static,
) -> Conversation {
    Conversation {
        props,
        messages: messages.into_value(),
        row: std::rc::Rc::new(move |m| row(m).into_element()),
        overlay: Vec::new(),
    }
}

impl Conversation {
    /// Something floating over the thread, built inside it (`scroll_to_bottom`).
    pub fn overlay<E: IntoElement>(mut self, build: impl Fn() -> E + 'static) -> Self {
        self.overlay.push(std::rc::Rc::new(move || build().into_element()));
        self
    }
}

impl IntoElement for Conversation {
    fn into_element(self) -> Element {
        let Self {
            props,
            messages,
            row,
            overlay,
        } = self;
        let scroll = MessageScrollerProps::default()
            .auto_scroll(true)
            .default_scroll_position(if props.initial {
                MessageScrollerDefaultScrollPosition::End
            } else {
                MessageScrollerDefaultScrollPosition::Start
            })
            .scroll_edge_threshold(props.threshold)
            // The scroller measures its margin inside the viewport's padding; the offset is from the thread's top.
            .scroll_margin((props.anchor_offset - VIEW_PAD).max(0.0))
            // A new turn lands `anchor_offset` from the top, as chatcn places it: no peek of the turn before.
            .scroll_previous_item_peek(0.0);
        message_scroller_provider(scroll, move |scroller| {
            let c = use_chatcn();
            let unread = Signal::labeled("conversation unread", 0_usize);
            let said = Signal::labeled("conversation said", String::new());
            let handle = ConversationHandle {
                scroller: scroller.clone(),
                unread,
                said,
            };
            gui::provide(handle);
            // Turns there at mount never animate: the thread counts as mounted from the next turn on.
            let mounted = Signal::new(false);
            gui::provide(ThreadMounted(mounted));
            let _mounted = gui::clock::after(Duration::ZERO, move || mounted.set(true));
            let count_of = messages.clone();
            let landed_in = messages.clone();
            let watcher = scroller.clone();
            // Unread counts the turns that land after the last one the reader had, by id: older history put in
            // above, or a list replaced, is not new.
            let _unread = gui::watch(
                move || {
                    let all = crate::read(&count_of);
                    (all.len(), all.last().map(|m| m.id.clone()))
                },
                move |now: &(usize, Option<String>), before: &(usize, Option<String>)| {
                    let (_, Some(last)) = before else { return };
                    if now.1 == before.1 || !gui::untrack(|| watcher.scrollable().end) {
                        return;
                    }
                    let landed = gui::untrack(|| {
                        crate::read(&landed_in)
                            .iter()
                            .rposition(|m| m.id == *last)
                            .map_or(0, |at| now.0.saturating_sub(at.saturating_add(1)))
                    });
                    if landed > 0 {
                        unread.update(|u| *u = u.saturating_add(landed));
                    }
                },
            );
            let back = scroller.clone();
            let _back = gui::watch(
                move || back.scrollable().end,
                move |away, _| {
                    if !*away {
                        unread.set(0);
                    }
                },
            );
            let anchor = props.anchor;
            let (max_width, gap, label) = (props.max_width, props.gap, props.label.clone());
            let viewport = scroller
                .viewport(
                    move || crate::read(&messages),
                    move |m: &ChatcnMessage| (m.id.as_str(), anchor && m.role == From::User),
                    move |_row, m| {
                        div()
                            .named("conversation-turn")
                            .width(pct(100.0))
                            .max_width(max_width)
                            .margin_x(Length::Auto)
                            .padding_x(16.0)
                            .child((row)(m))
                    },
                )
                .gap(gap)
                .viewport(move |v| {
                    v.named("conversation-viewport")
                        .role(Role::Log)
                        .aria_live(Live::Off)
                        .aria_label(label.clone())
                        .focusable()
                        .padding_y(VIEW_PAD)
                });
            let frame: Div = message_scroller()
                .named("conversation")
                .text_color(move || c.get().fg)
                .child(viewport)
                .children(overlay.iter().map(|o| o()))
                .child(crate::conversation::parts::announcer(
                    "conversation-announce",
                    move || said.get(),
                ));
            frame
        })
        .into_element()
    }
}
