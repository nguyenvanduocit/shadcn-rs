//! Mini chat: a picture in picture chat over the app. Its bar drags it, and on release it travels to the nearest
//! corner, or to the corner a flick heads for (the release point projected along the pointer's velocity); arrow
//! keys on the bar move it from the keyboard. Escape shrinks it to a pill that follows the answer (Answering
//! before the first words, then the answer's last line); Enter on the pill opens it again with focus in the input.
//!
//! The window is a non modal dialog named by its title; the bar is a button that says how to move it. While
//! dragging it follows the pointer exactly; between corners it glides on the kit's ease out with no overshoot, and
//! it jumps under reduced motion.

use std::time::Duration;

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, DragPhase, Element, FocusHandle, Icon, KeyEvent, Live, Model, NamedKey, Role, Signal, TextField,
    div, icon, text_bound,
};

use super::core::{Chat, ComposerParts, Sender, ThreadParts, call, chat_setters, composer, quiet_button, thread};
use super::glyphs;
use crate::composer::PromptInputVariant;
use crate::contract::{ChatcnMessage, Role as From};
use crate::motion;
use crate::theme::use_chatcn;

/// The room between the window and its parent's edges, in px.
const MARGIN: f32 = 16.0;
/// How far ahead a flick is projected, in seconds of its velocity.
const FLICK: f32 = 0.2;
/// The window's size, in px.
const WINDOW: (f32, f32) = (340.0, 420.0);

/// Which corner the window sits in. Start and end follow the reading direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MiniChatCorner {
    /// Top, inline start.
    TopStart,
    /// Top, inline end.
    TopEnd,
    /// Bottom, inline start.
    BottomStart,
    /// Bottom, inline end.
    #[default]
    BottomEnd,
}

impl MiniChatCorner {
    /// The corner on `top` and `end`.
    #[must_use]
    pub const fn of(top: bool, end: bool) -> Self {
        match (top, end) {
            (true, false) => Self::TopStart,
            (true, true) => Self::TopEnd,
            (false, false) => Self::BottomStart,
            (false, true) => Self::BottomEnd,
        }
    }

    /// Whether it is a top corner.
    #[must_use]
    pub const fn is_top(self) -> bool {
        matches!(self, Self::TopStart | Self::TopEnd)
    }

    /// Whether it is on the inline end.
    #[must_use]
    pub const fn is_end(self) -> bool {
        matches!(self, Self::TopEnd | Self::BottomEnd)
    }

    /// The corner an arrow key moves to from here, if it moves.
    #[must_use]
    pub fn moved(self, key: NamedKey) -> Option<Self> {
        let (top, end) = (self.is_top(), self.is_end());
        let next = match key {
            NamedKey::ArrowUp => Self::of(true, end),
            NamedKey::ArrowDown => Self::of(false, end),
            NamedKey::ArrowLeft => Self::of(top, false),
            NamedKey::ArrowRight => Self::of(top, true),
            _ => return None,
        };
        (next != self).then_some(next)
    }
}

/// Whether the layout follows the viewport or its immediate parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum LayoutPlacement {
    /// Over the whole window.
    #[default]
    Fixed,
    /// Inside its parent (dashboards, previews).
    Contained,
}

impl LayoutPlacement {
    pub(super) fn host(self, body: gui::Div) -> Element {
        let body = body.pass_through();
        match self {
            Self::Fixed => {
                gui::deferred(gui::Positioning::Fill, body.width(pct(100.0)).height(pct(100.0))).into_element()
            }
            Self::Contained => body.position(Position::Absolute).inset(0.0).into_element(),
        }
    }
}

/// Every string a mini chat says.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MiniChatLabels {
    /// The input's placeholder.
    pub placeholder: String,
    /// The empty thread.
    pub empty: String,
    /// The bar's name.
    pub move_window: String,
    /// Shrink.
    pub shrink: String,
    /// Close.
    pub close: String,
    /// The pill before the first words.
    pub answering: String,
    /// The pill with nothing to show.
    pub ready: String,
    /// The pill's name: `{title}` is replaced.
    pub open: String,
    /// Try again.
    pub try_again: String,
}

impl Default for MiniChatLabels {
    fn default() -> Self {
        Self {
            placeholder: "Ask while you work\u{2026}".to_owned(),
            empty: "Ask anything; it stays here while you use the app.".to_owned(),
            move_window: "Move the window. Arrow keys move it to another corner".to_owned(),
            shrink: "Shrink".to_owned(),
            close: "Close".to_owned(),
            answering: "Answering".to_owned(),
            ready: "Ask a question".to_owned(),
            open: "Open {title}".to_owned(),
            try_again: "Try again".to_owned(),
        }
    }
}

/// A mini chat being built.
#[must_use]
pub struct MiniChat {
    chat: Chat,
    on_send: Option<Callback<String>>,
    title: Value<String>,
    corner: Bind<MiniChatCorner>,
    collapsed: Bind<bool>,
    on_close: Option<Callback<()>>,
    placement: LayoutPlacement,
    labels: MiniChatLabels,
}

/// A mini chat.
pub fn mini_chat() -> MiniChat {
    MiniChat {
        chat: Chat::default(),
        on_send: None,
        title: Value::Fixed("Assistant".to_owned()),
        corner: Bind::default(),
        collapsed: Bind::default(),
        on_close: None,
        placement: LayoutPlacement::default(),
        labels: MiniChatLabels::default(),
    }
}

impl MiniChat {
    chat_setters!();

    /// Hears what is sent.
    pub fn on_send(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_send = Some(Callback::new(f));
        self
    }

    /// On the bar and in the window's name (a value or a closure).
    pub fn title<M>(mut self, title: impl IntoValue<String, M>) -> Self {
        self.title = title.into_value();
        self
    }

    /// The corner is the caller's, both ways.
    pub fn corner(mut self, corner: impl Into<Model<MiniChatCorner>>) -> Self {
        self.corner = self.corner.with_model(corner);
        self
    }

    /// The corner it starts in, kept by the mini chat.
    pub fn default_corner(mut self, corner: MiniChatCorner) -> Self {
        self.corner = self.corner.with_default(corner);
        self
    }

    /// Hears every move to another corner.
    pub fn on_corner_change(mut self, f: impl Fn(MiniChatCorner) + 'static) -> Self {
        self.corner = self.corner.on_change(Callback::new(f));
        self
    }

    /// Whether it is the pill is the caller's, both ways.
    pub fn collapsed(mut self, collapsed: impl Into<Model<bool>>) -> Self {
        self.collapsed = self.collapsed.with_model(collapsed);
        self
    }

    /// It starts as the pill (or not), kept by the mini chat.
    pub fn default_collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = self.collapsed.with_default(collapsed);
        self
    }

    /// Hears every shrink and open.
    pub fn on_collapsed_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.collapsed = self.collapsed.on_change(Callback::new(f));
        self
    }

    /// Shows a close button that calls `f`.
    pub fn on_close(mut self, f: impl Fn() + 'static) -> Self {
        self.on_close = Some(Callback::new(move |()| f()));
        self
    }

    /// Over the viewport, or inside the parent.
    pub fn placement(mut self, placement: LayoutPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: MiniChatLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// The pill's words: Answering before the first words of a reply on its way, then the last line of the answer.
#[must_use]
pub fn pill_line(messages: &[ChatcnMessage], busy: bool) -> Option<String> {
    let last = messages.last();
    let answer = last.filter(|m| m.role == From::Assistant).map(ChatcnMessage::text);
    match answer {
        Some(text) if !text.trim().is_empty() => text
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_owned()),
        _ if busy => None,
        _ => Some(String::new()),
    }
}

/// Where the window's top-left sits in a box `outer` for `corner`.
fn place(corner: MiniChatCorner, outer: (f32, f32), size: (f32, f32)) -> (f32, f32) {
    let x = if corner.is_end() {
        (outer.0 - size.0 - MARGIN).max(MARGIN)
    } else {
        MARGIN
    };
    let y = if corner.is_top() {
        MARGIN
    } else {
        (outer.1 - size.1 - MARGIN).max(MARGIN)
    };
    (x, y)
}

/// The corner nearest the window's centre at `at`, in a box `outer`.
fn nearest(at: (f32, f32), outer: (f32, f32), size: (f32, f32)) -> MiniChatCorner {
    let centre = (at.0 + size.0 / 2.0, at.1 + size.1 / 2.0);
    MiniChatCorner::of(centre.1 < outer.1 / 2.0, centre.0 >= outer.0 / 2.0)
}

/// A drag in progress: where the window started, where the pointer went down, and the last two samples.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Drag {
    from: (f32, f32),
    down: (f32, f32),
    at: (f32, f32),
    last: (f32, f32, Duration),
    velocity: (f32, f32),
}

impl IntoElement for MiniChat {
    fn into_element(self) -> Element {
        let Self {
            chat,
            on_send,
            title,
            corner,
            collapsed,
            on_close,
            placement,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let corner = once::use_model(corner);
            let collapsed = once::use_model(collapsed);
            let is_collapsed = move || collapsed.get().unwrap_or(false);
            let field = TextField::new("");
            let pill_focus = FocusHandle::new();
            // Shrinking and opening move focus, whoever changes the state (a key, a click, the caller's model).
            let _focus = gui::watch(is_collapsed, move |now, _| {
                if *now {
                    pill_focus.focus();
                } else {
                    field.focus.focus();
                }
            });
            let outer = Signal::new((0.0_f32, 0.0_f32));
            let origin = Signal::new((0.0_f32, 0.0_f32));
            let drag: Signal<Option<Drag>> = Signal::new(None);
            let placed = Signal::new(false);
            let size = move || {
                let (width, height) = if is_collapsed() { (240.0, 40.0) } else { WINDOW };
                let (available_width, available_height) = outer.get();
                (
                    width.min((available_width - 2.0 * MARGIN).max(0.0)),
                    height.min((available_height - 2.0 * MARGIN).max(0.0)),
                )
            };
            let at = move || {
                drag.get().map_or_else(
                    || place(corner.get().unwrap_or_default(), outer.get(), size()),
                    |d| d.at,
                )
            };
            let busy = chat.busy();
            let messages = chat.messages.clone();
            let line = {
                let busy = busy.clone();
                move || pill_line(&crate::read(&messages), busy())
            };
            let title_now = {
                let title = title.clone();
                move || crate::read(&title)
            };
            let open_label = {
                let (open, title_now) = (labels.open.clone(), title_now.clone());
                move || open.replace("{title}", &title_now())
            };
            let pill = {
                let (answering, ready) = (labels.answering.clone(), labels.ready.clone());
                move || {
                    let (answering, ready, line, busy) = (answering.clone(), ready.clone(), line.clone(), busy.clone());
                    let busy_dot = busy;
                    let open_label = open_label.clone();
                    let i = Interaction::new();
                    div()
                        .named("mini-chat-pill")
                        .interaction(i)
                        .track_focus(pill_focus)
                        .role(Role::Button)
                        .focusable()
                        .aria_label(move || Some(open_label()))
                        .cursor(Cursor::Pointer)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .width(pct(100.0))
                        .height(pct(100.0))
                        .padding_x(14.0)
                        .radius(20.0)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .background(move || c.get().card)
                        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Lg))
                        .text_size(13.0)
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .animation(motion::fade_in(motion::FAST))
                        .on_click(move |_| collapsed.set(false))
                        .on_key_down(move |e: &KeyEvent| {
                            if e.is(NamedKey::Enter) || e.is(NamedKey::Space) {
                                collapsed.set(false);
                                return true;
                            }
                            false
                        })
                        .child(
                            div()
                                .named("mini-chat-pill-dot")
                                .size(8.0)
                                .flex_shrink(0.0)
                                .radius(2.0)
                                .background(move || {
                                    Some(if busy_dot() {
                                        c.get().status.blue.fg
                                    } else {
                                        c.get().fg_subtle
                                    })
                                }),
                        )
                        .child(
                            text_bound(move || match line() {
                                None => answering.clone(),
                                Some(l) if l.is_empty() => ready.clone(),
                                Some(l) => l,
                            })
                            .named("mini-chat-pill-text")
                            .aria_live(Live::Polite)
                            .min_width(0.0)
                            .flex_grow(1.0)
                            .line_clamp(1)
                            .text_color(move || c.get().fg),
                        )
                }
            };
            let bar = {
                let (move_window, shrink, close) =
                    (labels.move_window.clone(), labels.shrink.clone(), labels.close.clone());
                let title_now = title_now.clone();
                let on_close = on_close.clone();
                move || {
                    let i = Interaction::new();
                    let title_now = title_now.clone();
                    let on_close = on_close.clone();
                    let has_close = on_close.is_some();
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .height(36.0)
                        .padding_left(4.0)
                        .padding_right(6.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .child(
                            div()
                                .named("mini-chat-bar")
                                .interaction(i)
                                .role(Role::Button)
                                .focusable()
                                .aria_label(Some(move_window.clone()))
                                .cursor(Cursor::Grab)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .flex_grow(1.0)
                                .min_width(0.0)
                                .height(pct(100.0))
                                .padding_x(6.0)
                                .radius(move || c.get().radius.sm)
                                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                .on_key_down(move |e: &KeyEvent| {
                                    let now = corner.get_untracked().unwrap_or_default();
                                    for k in [
                                        NamedKey::ArrowUp,
                                        NamedKey::ArrowDown,
                                        NamedKey::ArrowLeft,
                                        NamedKey::ArrowRight,
                                    ] {
                                        if e.is(k) {
                                            if let Some(next) = now.moved(k) {
                                                corner.set(next);
                                            }
                                            return true;
                                        }
                                    }
                                    false
                                })
                                .on_drag(move |e| {
                                    let now = gui::clock::current_time();
                                    match e.phase {
                                        DragPhase::Start => {
                                            let o = origin.get_untracked();
                                            let from = gui::untrack(at);
                                            let _ = o;
                                            drag.set(Some(Drag {
                                                from,
                                                down: (e.x, e.y),
                                                at: from,
                                                last: (e.x, e.y, now),
                                                velocity: (0.0, 0.0),
                                            }));
                                        }
                                        DragPhase::Move => drag.update(|d| {
                                            if let Some(d) = d {
                                                d.at = (d.from.0 + e.x - d.down.0, d.from.1 + e.y - d.down.1);
                                                let dt = now.saturating_sub(d.last.2).as_secs_f32();
                                                if dt > 0.0 {
                                                    d.velocity = ((e.x - d.last.0) / dt, (e.y - d.last.1) / dt);
                                                }
                                                d.last = (e.x, e.y, now);
                                            }
                                        }),
                                        DragPhase::End | DragPhase::Cancel => {
                                            if let Some(d) = drag.get_untracked() {
                                                let ahead =
                                                    (d.at.0 + d.velocity.0 * FLICK, d.at.1 + d.velocity.1 * FLICK);
                                                let to = nearest(ahead, outer.get_untracked(), gui::untrack(size));
                                                if corner.get_untracked() != Some(to) {
                                                    corner.set(to);
                                                }
                                            }
                                            drag.set(None);
                                        }
                                    }
                                })
                                .child(
                                    icon(Icon::GripVertical)
                                        .size(12.0)
                                        .text_color(move || c.get().fg_subtle),
                                )
                                .child(
                                    text_bound(title_now)
                                        .named("mini-chat-title")
                                        .text_size(13.0)
                                        .font_weight(600)
                                        .line_clamp(1)
                                        .min_width(0.0),
                                ),
                        )
                        .child(quiet_button(
                            c,
                            "mini-chat-shrink",
                            shrink.clone(),
                            glyphs::minimize(),
                            move || {
                                collapsed.set(true);
                            },
                        ))
                        .when(has_close, |d| {
                            d.child(quiet_button(c, "mini-chat-close", close.clone(), Icon::X, move || {
                                call(on_close.as_ref(), ());
                            }))
                        })
                }
            };
            let window = {
                let chat = chat.clone();
                let labels = labels.clone();
                move || {
                    let empty_text = labels.empty.clone();
                    let send = on_send.clone();
                    let sender = Sender::new(&chat, move |t| call(send.as_ref(), t));
                    let stop = chat.clone();
                    let title_now = title_now.clone();
                    div()
                        .named("mini-chat")
                        .role(Role::Dialog)
                        .aria_label(move || Some(title_now()))
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .width(pct(100.0))
                        .height(pct(100.0))
                        .radius(move || c.get().radius.xl)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .background(move || c.get().bg)
                        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Lg))
                        .overflow(Overflow::Hidden)
                        .animation(if motion::reduced() {
                            motion::fade_in(motion::FAST)
                        } else {
                            motion::enter(0.26)
                        })
                        .on_key_down(move |e: &KeyEvent| {
                            if e.is(NamedKey::Escape) {
                                if !stop.stop() {
                                    collapsed.set(true);
                                }
                                return true;
                            }
                            false
                        })
                        .child(bar())
                        .child(thread(
                            c,
                            &chat,
                            ThreadParts {
                                names: ["mini-chat-thread", "mini-chat-error", "mini-chat-retry"],
                                label: labels.placeholder.clone(),
                                try_again: labels.try_again.clone(),
                                max_width: 720.0,
                                gap: 16.0,
                                empty: Some(std::rc::Rc::new(move || {
                                    div()
                                        .named("mini-chat-empty")
                                        .margin_y(Length::Auto)
                                        .padding_x(24.0)
                                        .text_align(TextAlign::Center)
                                        .text_size(13.0)
                                        .text_color(move || c.get().fg_muted)
                                        .child(empty_text.clone())
                                        .into_element()
                                })),
                                dim: None,
                                below: None,
                                overlay: None,
                                parts: None,
                            },
                        ))
                        .child(div().padding(8.0).child(composer(
                            &chat,
                            ComposerParts {
                                label: labels.placeholder.clone(),
                                placeholder: Value::Fixed(labels.placeholder.clone()),
                                variant: PromptInputVariant::Minimal,
                                field,
                            },
                            &sender,
                        )))
                }
            };
            let dragging = move || drag.get().is_some();
            let glide = move || placed.get() && !dragging() && !motion::reduced();
            let _placed = gui::clock::after(Duration::from_millis(1), move || placed.set(true));
            placement.host(
                div()
                    .named("mini-chat-host")
                    .on_measured(move |gui::Placed { bounds: b, .. }| {
                        if outer.get_untracked() != (b.width, b.height) {
                            outer.set((b.width, b.height));
                        }
                        if origin.get_untracked() != (b.x, b.y) {
                            origin.set((b.x, b.y));
                        }
                    })
                    .child(
                        div()
                            .named("mini-chat-frame")
                            .position(Position::Absolute)
                            .left(move || at().0)
                            .top(move || at().1)
                            .width(move || size().0)
                            .height(move || size().1)
                            .transition(Properties::INSET | Properties::WIDTH | Properties::HEIGHT)
                            .duration_ms(move || if glide() { 260.0 } else { 0.0 })
                            .ease(motion::EASE_OUT)
                            .child(show(move || !is_collapsed(), window))
                            .child(show(is_collapsed, pill)),
                    ),
            )
        })
        .into_element()
    }
}
