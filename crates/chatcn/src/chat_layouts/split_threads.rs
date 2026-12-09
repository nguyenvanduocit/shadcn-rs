//! Split threads: two threads side by side, for comparing models or prompts. Each side keeps its own status, so one
//! can still answer while the other is done or failed. One composer sends to both or to one side (Send to, arrow
//! keys choose), so a comparison asks the same question once. Scroll together keeps the two answers level by
//! proportion; Swap sides reorders them (`on_reorder`), Close hands one side to `on_close`. On a host narrower than
//! [`SPLIT_STACK_BELOW`] the sides stack behind a switch, and the hidden side leaves the accessibility tree.
//!
//! Each side is a labelled region with its own polite announcements; Send to is a group of pressed buttons and the
//! placeholder says where a message goes. Escape stops both answers while they stream. Sides rise in when they
//! appear or swap; under reduced motion they appear in place.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Element, Icon, KeyEvent, NamedKey, Role, Signal, TextField, Toggled, div, text_bound};

use super::core::{Chat, ComposerParts, Sender, ThreadParts, call, chat_setters, composer, quiet_button, thread};
use super::glyphs;
use crate::composer::PromptInputVariant;
use crate::contract::ChatcnMessage;
use crate::conversation::use_conversation;
use crate::stream::StreamStatus;
use crate::theme::use_chatcn;

/// Below this host width, in px, the sides stack behind a switch.
pub const SPLIT_STACK_BELOW: f32 = 720.0;

/// One side: its own thread and state.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct SplitPane {
    /// Its id, given back to `on_send`, `on_reorder` and `on_close`.
    pub id: String,
    /// Its title (the model or the prompt).
    pub title: String,
    /// A line under the title.
    pub subtitle: Option<String>,
    /// Its thread.
    pub messages: Vec<ChatcnMessage>,
    /// Its status.
    pub status: StreamStatus,
    /// What failed, while the status is `Error`.
    pub error: Option<String>,
    /// Try again on this side.
    pub on_retry: Option<Callback<()>>,
    /// Stop this side's answer.
    pub on_stop: Option<Callback<()>>,
}

impl SplitPane {
    /// A side `id` titled `title`, empty and ready.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            messages: Vec::new(),
            status: StreamStatus::Ready,
            error: None,
            on_retry: None,
            on_stop: None,
        }
    }

    setters!(subtitle: Option<String>, messages: Vec<ChatcnMessage>, status: StreamStatus, error: Option<String>);

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_stop`](Self::on_stop).
    #[must_use]
    pub fn on_stop(mut self, f: impl Fn() + 'static) -> Self {
        self.on_stop = Some(Callback::new(move |()| f()));
        self
    }
}

/// Where the composer sends.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum SendTo {
    /// Both sides.
    #[default]
    Both,
    /// One side, by id.
    One(String),
}

/// Every string split threads say.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SplitThreadsLabels {
    /// The Send to group's name.
    pub send_to: String,
    /// Both.
    pub both: String,
    /// The placeholder sending to both.
    pub placeholder_both: String,
    /// The placeholder sending to one side: `{title}` is replaced.
    pub placeholder_one: String,
    /// Scroll together, with its state.
    pub linked_on: String,
    /// Scroll apart.
    pub linked_off: String,
    /// Swap sides.
    pub swap: String,
    /// Close a side: `{title}` is replaced.
    pub close: String,
    /// Try again.
    pub try_again: String,
    /// The switch between sides on a narrow host.
    pub switch: String,
}

impl Default for SplitThreadsLabels {
    fn default() -> Self {
        Self {
            send_to: "Send to".to_owned(),
            both: "Both".to_owned(),
            placeholder_both: "Ask both sides\u{2026}".to_owned(),
            placeholder_one: "Ask {title}\u{2026}".to_owned(),
            linked_on: "Scroll together: on".to_owned(),
            linked_off: "Scroll together: off".to_owned(),
            swap: "Swap sides".to_owned(),
            close: "Close {title}".to_owned(),
            try_again: "Try again".to_owned(),
            switch: "Side".to_owned(),
        }
    }
}

/// Split threads being built.
#[must_use]
pub struct SplitThreads {
    chat: Chat,
    panes: Value<Vec<SplitPane>>,
    on_send: Option<Callback<(Vec<String>, String)>>,
    on_reorder: Option<Callback<[String; 2]>>,
    on_close: Option<Callback<String>>,
    default_linked: bool,
    labels: SplitThreadsLabels,
}

/// Split threads over two `panes` (a value or a closure; the first two are shown).
pub fn split_threads<M>(panes: impl IntoValue<Vec<SplitPane>, M>) -> SplitThreads {
    SplitThreads {
        chat: Chat::default(),
        panes: panes.into_value(),
        on_send: None,
        on_reorder: None,
        on_close: None,
        default_linked: true,
        labels: SplitThreadsLabels::default(),
    }
}

impl SplitThreads {
    chat_setters!();

    /// Hears a message: the ids it goes to (one side or both) and the text.
    pub fn on_send(mut self, f: impl Fn(Vec<String>, String) + 'static) -> Self {
        self.on_send = Some(Callback::new(move |(ids, t)| f(ids, t)));
        self
    }

    /// Shows Swap sides, which hands on the new order.
    pub fn on_reorder(mut self, f: impl Fn([String; 2]) + 'static) -> Self {
        self.on_reorder = Some(Callback::new(f));
        self
    }

    /// Shows a close button on each side.
    pub fn on_close(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_close = Some(Callback::new(f));
        self
    }

    /// Scroll together at mount. Default on.
    pub fn default_linked(mut self, on: bool) -> Self {
        self.default_linked = on;
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: SplitThreadsLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// The ids a message to `to` goes to, of the sides `panes` shows now (a side that left is never a target).
#[must_use]
pub fn send_targets(panes: &[SplitPane], to: &SendTo) -> Vec<String> {
    let shown = panes.iter().take(2);
    match to {
        SendTo::Both => shown.map(|p| p.id.clone()).collect(),
        SendTo::One(id) => shown.filter(|p| &p.id == id).map(|p| p.id.clone()).collect(),
    }
}

/// How far down a scroller is, from 0 to 1.
fn fraction_of(s: &shadcn::MessageScroller) -> f64 {
    let _moved = s.visibility();
    let list = s.list();
    let room = list.extent() - f64::from(list.viewport_height());
    if room <= 1.0 {
        0.0
    } else {
        (list.view_top() / room).clamp(0.0, 1.0)
    }
}

impl IntoElement for SplitThreads {
    fn into_element(self) -> Element {
        let Self {
            chat,
            panes,
            on_send,
            on_reorder,
            on_close,
            default_linked,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let labels = Rc::new(labels);
            let linked = Signal::new(default_linked);
            let to = Signal::new(SendTo::Both);
            let narrow = Signal::new(false);
            let active: Signal<Option<String>> = Signal::new(None);
            // The lead side's place: the other side follows it while linked.
            let lead: Signal<Option<(String, f64)>> = Signal::new(None);
            let shown = {
                let panes = panes.clone();
                move || crate::read(&panes).into_iter().take(2).collect::<Vec<_>>()
            };
            let find = {
                let shown = shown.clone();
                move |id: &str| shown().into_iter().find(|p| p.id == id)
            };
            // A side that leaves the data is no longer a target: the choice falls back to both.
            let _gone = gui::watch(
                {
                    let shown = shown.clone();
                    move || shown().into_iter().map(|p| p.id).collect::<Vec<_>>()
                },
                move |ids, _| {
                    if let SendTo::One(id) = to.get_untracked()
                        && !ids.contains(&id)
                    {
                        to.set(SendTo::Both);
                    }
                    if active.get_untracked().is_some_and(|a| !ids.contains(&a)) {
                        active.set(None);
                    }
                },
            );
            let active_id = {
                let shown = shown.clone();
                move || active.get().or_else(|| shown().first().map(|p| p.id.clone()))
            };
            let targets = {
                let shown = shown.clone();
                move || send_targets(&shown(), &to.get())
            };
            // The composer's chat: busy while a side it sends to is answering; Stop stops those.
            let composer_chat = {
                let targets = targets.clone();
                let find = find.clone();
                let (t2, f2) = (targets.clone(), find.clone());
                let both = shown.clone();
                Chat {
                    // Both sides' turns: a send is answered once either side's thread moves.
                    messages: Value::Bound(Rc::new(move || both().into_iter().flat_map(|p| p.messages).collect())),
                    status: Value::Bound(Rc::new(move || {
                        if targets().iter().any(|id| find(id).is_some_and(|p| p.status.is_busy())) {
                            StreamStatus::Streaming
                        } else {
                            StreamStatus::Ready
                        }
                    })),
                    on_stop: Some(Callback::new(move |()| {
                        for id in gui::untrack(&t2) {
                            if let Some(p) = gui::untrack(|| f2(&id)).filter(|p| p.status.is_busy()) {
                                call(p.on_stop.as_ref(), ());
                            }
                        }
                    })),
                    ..chat.clone()
                }
            };
            let sender = {
                let send = on_send.clone();
                Sender::new(&composer_chat, move |text| {
                    let ids = gui::untrack(&targets);
                    if !ids.is_empty() {
                        call(send.as_ref(), (ids, text));
                    }
                })
            };
            let stop_all = {
                let shown = shown.clone();
                move || {
                    let busy: Vec<_> = gui::untrack(&shown)
                        .into_iter()
                        .filter(|p| p.status.is_busy())
                        .collect();
                    for p in &busy {
                        call(p.on_stop.as_ref(), ());
                    }
                    !busy.is_empty()
                }
            };
            let pane = {
                let labels = labels.clone();
                let find = find.clone();
                let on_close = on_close.clone();
                let active_id = active_id.clone();
                move |row: gui::component::Row<String, String>| {
                    let id = row.key();
                    let labels = labels.clone();
                    let find = find.clone();
                    let active_id = active_id.clone();
                    let (f_msgs, f_status, f_error, f_title, f_sub, f_retry) = (
                        find.clone(),
                        find.clone(),
                        find.clone(),
                        find.clone(),
                        find.clone(),
                        find.clone(),
                    );
                    let (i1, i2, i3, i4, i5, i6) =
                        (id.clone(), id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
                    let pane_chat = Chat {
                        messages: Value::Bound(Rc::new(move || f_msgs(&i1).map(|p| p.messages).unwrap_or_default())),
                        status: Value::Bound(Rc::new(move || f_status(&i2).map_or(StreamStatus::Ready, |p| p.status))),
                        error: Value::Bound(Rc::new(move || f_error(&i3).and_then(|p| p.error))),
                        on_retry: Some(Callback::new(move |()| {
                            // Read the side's handler as it is now, not as it was at mount.
                            if let Some(p) = gui::untrack(|| f_retry(&i6)) {
                                call(p.on_retry.as_ref(), ());
                            }
                        })),
                        ..Chat::default()
                    };
                    let title = move || f_title(&i4).map(|p| p.title).unwrap_or_default();
                    let title_label = title.clone();
                    let subtitle = move || f_sub(&i5).and_then(|p| p.subtitle).unwrap_or_default();
                    let close_label = labels.close.clone();
                    let close = on_close.clone();
                    let has_close = close.is_some();
                    let me = id.clone();
                    let follow = id.clone();
                    let hidden = {
                        let me = id;
                        move || narrow.get() && active_id().as_deref() != Some(me.as_str())
                    };
                    show(
                        move || !hidden(),
                        move || {
                            let (close, close_label, me, follow) =
                                (close.clone(), close_label.clone(), me.clone(), follow.clone());
                            let title = title.clone();
                            let title_label = title_label.clone();
                            let subtitle = subtitle.clone();
                            let close_title = title.clone();
                            div()
                                .named("split-threads-pane")
                                .role(Role::Region)
                                .aria_label(move || Some(title_label()))
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .flex_grow(1.0)
                                .flex_basis(Length::Px(0.0))
                                .min_width(0.0)
                                .border(1.0)
                                .border_color(move || c.get().border)
                                .radius(move || c.get().radius.xl)
                                .overflow(Overflow::Hidden)
                                .animation(crate::conversation::parts::rise(8.0, crate::motion::DISCLOSE))
                                .child(
                                    div()
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .gap(8.0)
                                        .height(44.0)
                                        .padding_x(12.0)
                                        .border_bottom(1.0)
                                        .border_color(move || c.get().border)
                                        .child(
                                            text_bound(title)
                                                .named("split-threads-title")
                                                .text_size(13.0)
                                                .font_weight(600),
                                        )
                                        .child(
                                            text_bound(subtitle)
                                                .flex_grow(1.0)
                                                .min_width(0.0)
                                                .line_clamp(1)
                                                .text_size(12.0)
                                                .text_color(move || c.get().fg_muted),
                                        )
                                        .when(has_close, |d| {
                                            let me = me.clone();
                                            d.child(
                                                super::core::icon_button_bound(
                                                    c,
                                                    "split-threads-close",
                                                    move || close_label.replace("{title}", &close_title()),
                                                    Icon::X,
                                                )
                                                .on_click(move |_| call(close.as_ref(), me.clone())),
                                            )
                                        }),
                                )
                                .child(thread(
                                    c,
                                    &pane_chat,
                                    ThreadParts::new(
                                        ["split-threads-thread", "split-threads-error", "split-threads-retry"],
                                        String::new(),
                                        labels.try_again.clone(),
                                    )
                                    .overlay(move || {
                                        let follow = follow.clone();
                                        if let Some(h) = use_conversation() {
                                            let mine = h.scroller().clone();
                                            let theirs = mine.clone();
                                            let me = follow.clone();
                                            // My place leads while I move; the other side's lead moves me.
                                            let _lead = gui::watch(
                                                move || fraction_of(&mine),
                                                move |f, _| {
                                                    let near = lead
                                                        .get_untracked()
                                                        .is_some_and(|(_, g)| (g - f).abs() < 0.005);
                                                    if linked.get_untracked() && !near {
                                                        lead.set(Some((me.clone(), *f)));
                                                    }
                                                },
                                            );
                                            let _follow = gui::watch(
                                                move || lead.get(),
                                                move |l, _| {
                                                    if let Some((who, f)) = l
                                                        && *who != follow
                                                        && linked.get_untracked()
                                                    {
                                                        theirs.list().scroll_to_fraction(*f);
                                                    }
                                                },
                                            );
                                        }
                                        div()
                                    }),
                                ))
                        },
                    )
                }
            };
            let target_button = {
                let labels = labels.clone();
                move |name: &'static str, value: SendTo, words: Rc<dyn Fn() -> String>| {
                    let i = Interaction::new();
                    let v2 = value.clone();
                    let _ = &labels;
                    div()
                        .named(name)
                        .interaction(i)
                        .role(Role::Button)
                        .focusable()
                        .aria_pressed(move || Some(if to.get() == v2 { Toggled::True } else { Toggled::False }))
                        .padding_x(10.0)
                        .height(26.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .radius(move || c.get().radius.md)
                        .text_size(12.0)
                        .cursor(Cursor::Pointer)
                        .background({
                            let v = value.clone();
                            move || (to.get() == v).then(|| c.get().fill_active)
                        })
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click(move |_| to.set(value.clone()))
                        .child(text_bound(move || words()))
                }
            };
            let send_to = {
                let shown = shown.clone();
                let target_button = target_button.clone();
                let ids = shown.clone();
                div()
                    .named("split-threads-send-to")
                    .role(Role::Group)
                    .aria_label(labels.send_to.clone())
                    .display(Display::Flex)
                    .gap(2.0)
                    .padding(2.0)
                    .radius(move || c.get().radius.lg)
                    .background(move || Some(c.get().inset))
                    .on_key_down(move |e: &KeyEvent| {
                        let forward = e.is(NamedKey::ArrowRight) || e.is(NamedKey::ArrowDown);
                        let back = e.is(NamedKey::ArrowLeft) || e.is(NamedKey::ArrowUp);
                        if !forward && !back {
                            return false;
                        }
                        let mut order = vec![SendTo::Both];
                        order.extend(gui::untrack(&ids).into_iter().map(|p| SendTo::One(p.id)));
                        let at = order.iter().position(|o| *o == to.get_untracked()).unwrap_or(0);
                        let n = order.len();
                        let next = if forward {
                            at.saturating_add(1).checked_rem(n).unwrap_or(0)
                        } else {
                            at.checked_sub(1).unwrap_or(n.saturating_sub(1))
                        };
                        if let Some(v) = order.get(next) {
                            to.set(v.clone());
                        }
                        true
                    })
                    .child(target_button("split-threads-to-both", SendTo::Both, {
                        let both = labels.both.clone();
                        Rc::new(move || both.clone())
                    }))
                    .child(each(
                        move || shown().into_iter().map(|p| p.id).collect::<Vec<_>>(),
                        String::clone,
                        {
                            let find = find.clone();
                            move |row| {
                                let id = row.key();
                                let find = find.clone();
                                let i2 = id.clone();
                                target_button(
                                    "split-threads-to-one",
                                    SendTo::One(id),
                                    Rc::new(move || find(&i2).map(|p| p.title).unwrap_or_default()),
                                )
                            }
                        },
                    ))
            };
            let swap = {
                let labels = labels.clone();
                let shown = shown.clone();
                let reorder = on_reorder;
                show(
                    {
                        let has = reorder.is_some();
                        move || has
                    },
                    move || {
                        let shown = shown.clone();
                        let reorder = reorder.clone();
                        quiet_button(
                            c,
                            "split-threads-swap",
                            labels.swap.clone(),
                            glyphs::swap(),
                            move || {
                                if let [a, b] = gui::untrack(&shown).as_slice() {
                                    call(reorder.as_ref(), [b.id.clone(), a.id.clone()]);
                                }
                            },
                        )
                    },
                )
            };
            let link = {
                let labels = labels.clone();
                let i = Interaction::new();
                div()
                    .named("split-threads-link")
                    .interaction(i)
                    .role(Role::Button)
                    .focusable()
                    .aria_pressed(move || Some(if linked.get() { Toggled::True } else { Toggled::False }))
                    .aria_label(move || {
                        Some(if linked.get() {
                            labels.linked_on.clone()
                        } else {
                            labels.linked_off.clone()
                        })
                    })
                    .size(28.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .radius(move || c.get().radius.sm)
                    .cursor(Cursor::Pointer)
                    .background(move || linked.get().then(|| c.get().fill_active))
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| linked.set(!linked.get_untracked()))
                    .child(gui::icon(Icon::Link2).size(14.0))
            };
            let switch = {
                let shown = shown.clone();
                let labels = labels.clone();
                show(
                    move || narrow.get(),
                    move || {
                        let shown = shown.clone();
                        let active_id = active_id.clone();
                        let find = find.clone();
                        div()
                            .named("split-threads-switch")
                            .role(Role::Group)
                            .aria_label(labels.switch.clone())
                            .display(Display::Flex)
                            .gap(4.0)
                            .child(each(
                                move || shown().into_iter().map(|p| p.id).collect::<Vec<_>>(),
                                String::clone,
                                move |row| {
                                    let id = row.key();
                                    let (find, active_id) = (find.clone(), active_id.clone());
                                    let (i2, i3) = (id.clone(), id.clone());
                                    div()
                                        .named("split-threads-switch-side")
                                        .role(Role::Button)
                                        .focusable()
                                        .aria_pressed(move || {
                                            Some(if active_id().as_deref() == Some(i3.as_str()) {
                                                Toggled::True
                                            } else {
                                                Toggled::False
                                            })
                                        })
                                        .padding_x(10.0)
                                        .height(26.0)
                                        .text_size(12.0)
                                        .cursor(Cursor::Pointer)
                                        .on_click(move |_| active.set(Some(id.clone())))
                                        .child(text_bound(move || find(&i2).map(|p| p.title).unwrap_or_default()))
                                },
                            ))
                    },
                )
            };
            let placeholder = {
                let labels = labels.clone();
                let shown = shown.clone();
                move || match to.get() {
                    SendTo::Both => labels.placeholder_both.clone(),
                    SendTo::One(id) => {
                        let title = shown()
                            .into_iter()
                            .find(|p| p.id == id)
                            .map(|p| p.title)
                            .unwrap_or_default();
                        labels.placeholder_one.replace("{title}", &title)
                    }
                }
            };
            div()
                .named("split-threads")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(12.0)
                .width(pct(100.0))
                .height(pct(100.0))
                .text_color(move || c.get().fg)
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    let now = b.width < SPLIT_STACK_BELOW;
                    if narrow.get_untracked() != now {
                        narrow.set(now);
                    }
                })
                .on_key_down(move |e: &KeyEvent| e.is(NamedKey::Escape) && stop_all())
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .child(switch)
                        .child(div().flex_grow(1.0))
                        .child(link)
                        .child(swap),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .gap(12.0)
                        .flex_grow(1.0)
                        .min_height(0.0)
                        .child(each(
                            move || shown().into_iter().map(|p| p.id).collect::<Vec<_>>(),
                            String::clone,
                            pane,
                        )),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(8.0)
                        .child(send_to)
                        .child(composer(
                            &composer_chat,
                            ComposerParts {
                                label: labels.send_to.clone(),
                                placeholder: Value::Bound(Rc::new(placeholder)),
                                variant: PromptInputVariant::Default,
                                field: TextField::new(""),
                            },
                            &sender,
                        )),
                )
        })
        .into_element()
    }
}
