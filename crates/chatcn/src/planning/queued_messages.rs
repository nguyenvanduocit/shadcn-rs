//! Queued messages: what the user typed while the agent works, in a visible queue. Each message either waits for
//! the run to end or steers the agent at its next step; its bullet says which and switches it. Messages are edited
//! in place, moved with their handle, removed with an undo window.
//!
//! The queue is the caller's: every edit, move, mode change, removal and undo comes through `on_items_change` (or
//! the bound model). The caller's runtime delivers: steer messages at the next tool boundary, the rest when the run
//! ends, with `status` sending while it does. The queue hides itself when empty.
//!
//! Keyboard: Enter on a message edits it (Enter saves, Shift+Enter adds a line, Escape cancels, Enter is ignored
//! while an input method composes); Delete or Backspace removes it and moves focus to Undo; Enter or Space on a
//! bullet switches its mode (instantly; a click trades the glyphs over 150 ms); the arrow keys, Home and End on a
//! handle move it. Removals, restores, moves and mode changes are said politely.

use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::{
    Bind, Callback, Div, Element, FocusHandle, Icon, KeyEvent, Live, Model, NamedKey, Role, Scope, Signal, TextField,
    Toggled, div, icon, text, text_bound, text_input,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::motion;
use crate::planning::plan::landing;
use crate::theme::{ChatcnHandle, use_chatcn};

/// The undo window when none is given.
pub const UNDO: Duration = Duration::from_secs(5);

/// When a queued message goes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum QueueMode {
    /// When the agent finishes this run (a clock).
    #[default]
    AfterRun,
    /// At the agent's next step (an arrow).
    Steer,
}

impl QueueMode {
    /// The other mode.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::AfterRun => Self::Steer,
            Self::Steer => Self::AfterRun,
        }
    }
}

/// Where a queued message's delivery is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum QueueStatus {
    /// Waiting.
    #[default]
    Queued,
    /// Being delivered: a spinner for a bullet, no actions.
    Sending,
    /// Not delivered: the error under it and Retry.
    Failed,
}

/// One queued message.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct QueuedMessage {
    /// Its id, stable across edits and moves.
    pub id: String,
    /// What it says.
    pub text: String,
    /// When it goes in.
    pub mode: QueueMode,
    /// Its delivery.
    pub status: QueueStatus,
    /// Why it failed, when it did.
    pub error: Option<String>,
}

impl QueuedMessage {
    setters!(mode: QueueMode, status: QueueStatus, error: Option<String>);

    /// `text`, waiting for the run, as `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            ..Self::default()
        }
    }
}

/// A removed message while it can still come back.
#[derive(Clone, Debug, PartialEq)]
struct Removed {
    message: QueuedMessage,
    at: usize,
    /// What is left of the window.
    left: Duration,
    /// When the window last resumed, while it runs.
    since: Option<Duration>,
}

/// A queue being built.
#[must_use]
pub struct QueuedMessages {
    items: Bind<Vec<QueuedMessage>>,
    on_retry: Option<Callback<String>>,
    undo: Duration,
    modes: bool,
}

/// A queue of messages, its own until [`items`](QueuedMessages::items) binds it to the caller's.
pub fn queued_messages() -> QueuedMessages {
    QueuedMessages {
        items: Bind::default_value(Vec::new()),
        on_retry: None,
        undo: UNDO,
        modes: true,
    }
}

impl QueuedMessages {
    /// The queue is the caller's, both ways.
    pub fn items(mut self, items: impl Into<Model<Vec<QueuedMessage>>>) -> Self {
        self.items = self.items.with_model(items);
        self
    }

    /// The queue starts as `items`, kept by the element.
    pub fn default_items(mut self, items: Vec<QueuedMessage>) -> Self {
        self.items = self.items.with_default(items);
        self
    }

    /// Hears the whole queue after every change.
    pub fn on_items_change(mut self, f: impl Into<Callback<Vec<QueuedMessage>>>) -> Self {
        self.items = self.items.on_change(f);
        self
    }

    /// Shows Retry on failed deliveries; hears the message's id.
    pub fn on_retry(mut self, f: impl Into<Callback<String>>) -> Self {
        self.on_retry = Some(f.into());
        self
    }

    /// Whether each message's bullet switches it between steering and waiting for the run (on by default). Off,
    /// the bullet only shows the message's state: for a runtime that delivers everything after the run.
    pub const fn modes(mut self, on: bool) -> Self {
        self.modes = on;
        self
    }

    /// How long Undo stays, paused while it is hovered or focused.
    pub const fn undo_ms(mut self, ms: u64) -> Self {
        self.undo = Duration::from_millis(ms);
        self
    }
}

/// What a row of the list shows.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Entry {
    Message(QueuedMessage),
    Undo,
}

/// A handle being dragged: the message, where the pointer pressed, how far it has moved.
#[derive(Clone, Debug, PartialEq)]
struct Drag {
    id: String,
    from_y: f32,
    dy: f32,
}

/// The queue's state behind its rows. `Copy`.
#[derive(Clone, Copy)]
struct Queue {
    items: once::UseModel<Vec<QueuedMessage>>,
    removed: Signal<Option<Removed>>,
    /// The undo window's timer. A cancelled timer leaves nothing in the scope, so pausing and resuming does not pile
    /// up (`queued_messages_edit_sessions_and_undo_windows_release_what_they_made`).
    timer: Signal<Option<TimerId>>,
    /// The message being edited; its field belongs to the editor's own branch.
    editing: Signal<Option<String>>,
    drag: Signal<Option<Drag>>,
    /// Each message row's top and height as last laid out: where a dragged one lands.
    slots: Signal<Vec<(String, f32, f32)>>,
    /// The message to focus: its row focuses itself once mounted, from an effect.
    want_focus: Signal<Option<String>>,
    undo_focus: FocusHandle,
    said: Signal<String>,
    /// The last mode switch came from the keyboard: the glyphs swap without motion.
    by_key: Signal<bool>,
    undo: Signal<Duration>,
    /// Whether the bullets switch modes.
    modes: bool,
    scope: Scope,
}

impl Queue {
    fn list(self) -> Vec<QueuedMessage> {
        self.items.get_untracked().unwrap_or_default()
    }

    fn write(self, items: Vec<QueuedMessage>) {
        self.items.set(items);
    }

    fn index(self, id: &str) -> Option<usize> {
        self.list().iter().position(|m| m.id == id)
    }

    fn update(self, id: &str, f: impl FnOnce(&mut QueuedMessage)) {
        let mut items = self.list();
        if let Some(m) = items.iter_mut().find(|m| m.id == id) {
            f(m);
            self.write(items);
        }
    }

    fn toggle(self, id: &str, by_key: bool) {
        let at = self.index(id).unwrap_or(0).saturating_add(1);
        let mut now = QueueMode::AfterRun;
        self.by_key.set(by_key);
        self.update(id, |m| {
            m.mode = m.mode.toggled();
            now = m.mode;
        });
        self.said.set(match now {
            QueueMode::Steer => format!("Message {at} steers at the next step"),
            QueueMode::AfterRun => format!("Message {at} sends after this run"),
        });
    }

    fn move_to(self, id: &str, to: usize) {
        let mut items = self.list();
        let Some(from) = items.iter().position(|m| m.id == id) else {
            return;
        };
        let to = to.min(items.len().saturating_sub(1));
        if from == to {
            return;
        }
        let m = items.remove(from);
        items.insert(to, m);
        let len = items.len();
        self.write(items);
        self.said.set(format!(
            "Moved message {} to position {} of {len}",
            from.saturating_add(1),
            to.saturating_add(1)
        ));
    }

    /// Remove `id`, keeping it for the undo window; a removal still in its window is let go.
    fn remove(self, id: &str) {
        let mut items = self.list();
        let Some(at) = items.iter().position(|m| m.id == id) else {
            return;
        };
        let message = items.remove(at);
        self.cancel_timer();
        gui::batch(|| {
            self.removed.set(Some(Removed {
                message,
                at,
                left: self.undo.get_untracked(),
                since: None,
            }));
            self.write(items);
            self.said.set("Message removed. Undo is available.".to_owned());
        });
        self.resume();
        self.undo_focus.focus();
    }

    /// Put the removed message back where it was, unless the queue holds its id again already (the owner brought
    /// it back): then Undo only closes.
    fn restore(self) {
        self.cancel_timer();
        let Some(r) = self.removed.get_untracked() else { return };
        let mut items = self.list();
        let id = r.message.id.clone();
        if items.iter().any(|m| m.id == id) {
            self.removed.set(None);
            self.want_focus.set(Some(id));
            return;
        }
        let at = r.at.min(items.len());
        items.insert(at, r.message);
        gui::batch(|| {
            self.removed.set(None);
            self.write(items);
            self.said.set("Message restored.".to_owned());
        });
        self.want_focus.set(Some(id));
    }

    fn cancel_timer(self) {
        if let Some(t) = self.timer.get_untracked() {
            clock::cancel(t);
        }
        self.timer.set(None);
    }

    /// The window runs again with what was left of it.
    fn resume(self) {
        if !self.scope.is_alive() || self.timer.get_untracked().is_some() {
            return;
        }
        let Some(left) = self.removed.with_untracked(|r| r.as_ref().map(|r| r.left)) else {
            return;
        };
        let now = clock::current_time();
        self.removed.update(|r| {
            if let Some(r) = r {
                r.since = Some(now);
            }
        });
        let timer = self.scope.run(|| {
            clock::after(left, move || {
                self.timer.set(None);
                self.removed.set(None);
            })
        });
        self.timer.set(Some(timer));
    }

    /// The window stops while Undo is hovered or focused.
    fn pause(self) {
        if self.timer.get_untracked().is_none() {
            return;
        }
        self.cancel_timer();
        let now = clock::current_time();
        self.removed.update(|r| {
            if let Some(r) = r
                && let Some(since) = r.since.take()
            {
                r.left = r.left.saturating_sub(now.saturating_sub(since));
            }
        });
    }

    /// Edit `id` in place: its row shows the editor, which makes its field in its own setup.
    fn start_edit(self, id: &str) {
        if self.index(id).is_some() {
            self.editing.set(Some(id.to_owned()));
        }
    }

    /// End the edit of `id`, keeping `text` when given (an empty one removes the message).
    fn finish_edit(self, id: &str, text: Option<String>) {
        if self.editing.with_untracked(|e| e.as_deref() != Some(id)) {
            return;
        }
        self.editing.set(None);
        if let Some(text) = text {
            if text.trim().is_empty() {
                self.remove(id);
                return;
            }
            self.update(id, |m| m.text = text);
        }
        self.want_focus.set(Some(id.to_owned()));
    }

    /// Record where `id`'s row was laid out (a layout hook: written only when it changed).
    fn measured(self, id: &str, top: f32, height: f32) {
        let same = self
            .slots
            .with_untracked(|s| s.iter().any(|(k, t, h)| k == id && *t == top && *h == height));
        if !same {
            self.slots.update(|s| {
                s.retain(|(k, _, _)| k != id);
                s.push((id.to_owned(), top, height));
            });
        }
    }

    /// The handle of `id` dragged: the row follows the pointer, and on release takes the slot under its middle.
    fn dragged(self, id: &str, ev: &gui::DragEvent) {
        match ev.phase {
            gui::DragPhase::Start => self.drag.set(Some(Drag {
                id: id.to_owned(),
                from_y: ev.y,
                dy: 0.0,
            })),
            gui::DragPhase::Move => {
                if let Some(d) = self.drag.get_untracked().filter(|d| d.id == id) {
                    self.drag.set(Some(Drag {
                        dy: ev.y - d.from_y,
                        ..d
                    }));
                }
            }
            gui::DragPhase::End => {
                let d = self.drag.get_untracked().filter(|d| d.id == id);
                self.drag.set(None);
                let order: Vec<String> = self.list().into_iter().map(|m| m.id).collect();
                let id = id.to_owned();
                let to = d.and_then(|d| landing(&self.slots.get_untracked(), &order, &id, d.dy));
                if let Some(to) = to {
                    self.move_to(&id, to);
                }
            }
            _ => self.drag.set(None),
        }
    }

    /// How far `id`'s row is dragged now (tracked).
    fn offset(self, id: &str) -> f32 {
        self.drag
            .with(|d| d.as_ref().filter(|d| d.id == id).map_or(0.0, |d| d.dy))
    }

    fn clear(self) {
        self.cancel_timer();
        gui::batch(|| {
            self.removed.set(None);
            self.write(Vec::new());
            self.said.set("Queue cleared.".to_owned());
        });
    }
}

impl IntoElement for QueuedMessages {
    fn into_element(self) -> Element {
        let Self {
            items,
            on_retry,
            undo,
            modes,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let scope = Scope::new();
            let q = Queue {
                items: once::use_model(items),
                removed: Signal::new(None),
                timer: Signal::new(None),
                editing: Signal::new(None),
                drag: Signal::new(None),
                slots: Signal::new(Vec::new()),
                want_focus: Signal::new(None),
                undo_focus: FocusHandle::new(),
                said: Signal::new(String::new()),
                by_key: Signal::new(false),
                undo: Signal::new(undo),
                modes,
                scope,
            };
            let entries = move || {
                let mut list: Vec<Entry> = q
                    .items
                    .get()
                    .unwrap_or_default()
                    .into_iter()
                    .map(Entry::Message)
                    .collect();
                if let Some(at) = q.removed.with(|r| r.as_ref().map(|r| r.at)) {
                    list.insert(at.min(list.len()), Entry::Undo);
                }
                list
            };
            let visible = move || q.items.with(|i| !i.is_empty()).unwrap_or(false) || q.removed.with(Option::is_some);
            div()
                .named("queued-messages-root")
                .child(
                    div()
                        .named("queued-messages-said")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(move || Some(q.said.get()))
                        .position(Position::Absolute)
                        .size(0.0),
                )
                .child(show(visible, move || {
                    let on_retry = on_retry.clone();
                    div()
                        .named("queued-messages")
                        .role(Role::Region)
                        .aria_label("Queued messages")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .padding_y(4.0)
                        .radius(move || c.get().radius.lg)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .background(move || c.get().card)
                        .text_size(14.0)
                        .text_color(move || c.get().fg)
                        .child(header(c, q))
                        .child(
                            div()
                                .named("queued-messages-list")
                                .role(Role::List)
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .child(each(
                                    entries,
                                    |e: &Entry| match e {
                                        Entry::Message(m) => m.id.clone(),
                                        Entry::Undo => "\u{0}undo".to_owned(),
                                    },
                                    move |row| match row.item_untracked() {
                                        Entry::Undo => once::component(move || undo_row(c, q)).into_element(),
                                        Entry::Message(_) => {
                                            let on_retry = on_retry.clone();
                                            once::component(move || message_row(c, q, on_retry.clone(), row))
                                                .into_element()
                                        }
                                    },
                                )),
                        )
                }))
        })
        .into_element()
    }
}

/// "n queued", what happens to them, Clear.
fn header(c: ChatcnHandle, q: Queue) -> Div {
    let count = move || q.items.with(Vec::len).unwrap_or(0);
    let steers = move || {
        q.items
            .with(|i| i.iter().any(|m| m.mode == QueueMode::Steer))
            .unwrap_or(false)
    };
    div()
        .named("queued-messages-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .height(32.0)
        .padding_left(40.0)
        .padding_right(8.0)
        .child(
            text_bound(move || format!("{} queued", count()))
                .named("queued-messages-count")
                .nowrap(true)
                .flex_shrink(0.0)
                .font_weight(500)
                .text_size(13.0)
                .tabular_nums(true),
        )
        .child(
            text_bound(move || {
                if steers() {
                    "Steering goes in at the next step. The rest waits for this run.".to_owned()
                } else {
                    "Sends when the agent finishes this run.".to_owned()
                }
            })
            .named("queued-messages-hint")
            .text_size(12.0)
            .text_color(move || c.get().fg_subtle)
            .truncate(true)
            .min_width(0.0)
            .flex_grow(1.0),
        )
        .child(
            button(ButtonVariant::Ghost, ButtonSize::Xs)
                .named("queued-messages-clear")
                .child("Clear")
                .on_click(move |_| q.clear()),
        )
}

/// A small square action at the end of a row.
fn action(c: ChatcnHandle, name: &'static str, label: impl Fn() -> String + 'static, glyph: Icon) -> Div {
    let i = Interaction::new();
    div()
        .named(name)
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_label(move || Some(label()))
        .size(24.0)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || c.get().radius.xs)
        .icon_size(14.0)
        .cursor(Cursor::Pointer)
        .background(move || i.hovered().then(|| c.get().fill_hover))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_subtle })
        .child(icon(glyph))
}

/// The bullet's glyph, by mode or delivery.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Bullet {
    Clock,
    Arrow,
    Sending,
}

/// One message: its bullet (the mode toggle), its text or editor, then Retry, edit, remove and its handle.
fn message_row(
    c: ChatcnHandle,
    q: Queue,
    on_retry: Option<Callback<String>>,
    row: gui::component::Row<Entry, String>,
) -> Div {
    let id = row.key();
    let msg = move || {
        row.with_item(|e| match e {
            Entry::Message(m) => m.clone(),
            Entry::Undo => QueuedMessage::default(),
        })
    };
    // The place among messages, not rows (the undo row is not a message).
    let key = Signal::new(id.clone());
    let at = move || {
        key.with_untracked(|id| q.items.with(|i| i.iter().position(|m| m.id == *id)))
            .flatten()
            .unwrap_or(0)
            .saturating_add(1)
    };
    let focus = FocusHandle::new();
    let wanted = move || key.with_untracked(|id| q.want_focus.with(|w| w.as_deref() == Some(id.as_str())));
    let take_focus = move || {
        focus.focus();
        q.want_focus.set(None);
    };
    gui::component::on_mounted(move || {
        if gui::untrack(wanted) {
            take_focus();
        }
    });
    gui::watch(wanted, move |hit, _| {
        if *hit {
            take_focus();
        }
    });
    let editing = move || key.with_untracked(|id| q.editing.with(|e| e.as_ref() == Some(id)));
    let sending = move || msg().status == QueueStatus::Sending;
    let failed = move || msg().status == QueueStatus::Failed;
    let glyph = move || {
        dynamic_view(
            move || match msg() {
                m if m.status == QueueStatus::Sending => Bullet::Sending,
                m if m.mode == QueueMode::Steer => Bullet::Arrow,
                _ => Bullet::Clock,
            },
            move |b: &Bullet| {
                let layer = div()
                    .position(Position::Absolute)
                    .inset(0.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center);
                let layer = if gui::untrack(|| q.by_key.get()) {
                    layer
                } else {
                    layer
                        .animation(motion::swap_in(0.6))
                        .exit_animation(motion::exit(motion::exit_of(motion::FAST)))
                };
                match b {
                    Bullet::Clock => layer.named("queued-bullet-clock").child(icon(Icon::Clock)),
                    Bullet::Arrow => layer.named("queued-bullet-steer").child(icon(Icon::Send)),
                    Bullet::Sending => layer.named("queued-bullet-sending").child(shadcn::spinner().size(14.0)),
                }
            },
        )
    };
    let bullet_i = Interaction::new();
    let (toggle_id, key_id) = (id.clone(), id.clone());
    let bullet = div()
        .named("queued-bullet")
        .interaction(bullet_i)
        .role(Role::Button)
        .focusable()
        .aria_pressed(move || {
            Some(if msg().mode == QueueMode::Steer {
                Toggled::True
            } else {
                Toggled::False
            })
        })
        .aria_label(move || Some(format!("Steer message {} now", at())))
        .size(24.0)
        .flex_shrink(0.0)
        .position(Position::Relative)
        .radius(move || c.get().radius.xs)
        .icon_size(14.0)
        .cursor(Cursor::Pointer)
        .background(move || bullet_i.hovered().then(|| c.get().fill_hover))
        .ring(move || bullet_i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .text_color(move || match msg().mode {
            QueueMode::Steer => c.get().fg_muted,
            QueueMode::AfterRun => c.get().fg_subtle,
        })
        .on_key_down(move |ev| {
            if (ev.is(NamedKey::Enter) || ev.is(NamedKey::Space)) && !gui::untrack(sending) {
                q.toggle(&key_id, true);
                true
            } else {
                false
            }
        })
        .on_click(move |_| {
            if !gui::untrack(sending) {
                q.toggle(&toggle_id, false);
            }
        })
        .child(glyph());
    let bullet: Element = if q.modes {
        shadcn::tooltip(
            bullet,
            text_bound(move || match msg().mode {
                QueueMode::AfterRun => "Sends when this run ends. Click to steer now.".to_owned(),
                QueueMode::Steer => "Steers at the next step. Click to send after this run.".to_owned(),
            })
            .text_size(12.0),
        )
        .into_element()
    } else {
        div()
            .named("queued-bullet")
            .size(24.0)
            .flex_shrink(0.0)
            .position(Position::Relative)
            .icon_size(14.0)
            .text_color(move || c.get().fg_subtle)
            .child(glyph())
            .into_element()
    };
    // The editor is a session of its own: its field is made in its setup and goes when the edit ends.
    let body = show(editing, {
        let id = id.clone();
        move || {
            let id = id.clone();
            once::component(move || editor(c, q, id))
        }
    })
    .or_else(move || {
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(2.0)
            .min_width(0.0)
            .padding_y(2.0)
            .child(
                text_bound(move || msg().text)
                    .named("queued-text")
                    .line_clamp(2)
                    .line_height(LineHeight::Px(20.0))
                    .text_color(move || if sending() { c.get().fg_muted } else { c.get().fg }),
            )
            .child(show(failed, move || {
                text_bound(move || {
                    msg()
                        .error
                        .unwrap_or_else(|| "Not delivered. Check your connection, then retry.".to_owned())
                })
                .named("queued-error")
                .text_size(12.0)
                .text_color(move || c.get().status.red.fg)
            }))
    });
    let (edit_id, remove_id, handle_id, retry_id) = (id.clone(), id.clone(), id.clone(), id.clone());
    let actions = show(
        move || !sending() && !editing(),
        move || {
            let (edit_id, remove_id, handle_id) = (edit_id.clone(), remove_id.clone(), handle_id.clone());
            let drag_id = handle_id.clone();
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(2.0)
                .child(
                    action(c, "queued-edit", move || format!("Edit message {}", at()), Icon::Pencil)
                        .on_click(move |_| q.start_edit(&edit_id)),
                )
                .child(
                    action(
                        c,
                        "queued-remove",
                        move || format!("Remove message {}", at()),
                        Icon::Trash2,
                    )
                    .on_click(move |_| q.remove(&remove_id)),
                )
                .child(
                    action(
                        c,
                        "queued-handle",
                        move || format!("Reorder message {}", at()),
                        Icon::GripVertical,
                    )
                    .cursor(Cursor::Grab)
                    .on_key_down(move |ev| {
                        let id = &handle_id;
                        let Some(from) = q.index(id) else { return false };
                        let to = if ev.is(NamedKey::ArrowUp) {
                            from.saturating_sub(1)
                        } else if ev.is(NamedKey::ArrowDown) {
                            from.saturating_add(1)
                        } else if ev.is(NamedKey::Home) {
                            0
                        } else if ev.is(NamedKey::End) {
                            usize::MAX
                        } else {
                            return false;
                        };
                        q.move_to(id, to);
                        true
                    })
                    .on_drag(move |ev| q.dragged(&drag_id, ev)),
                )
        },
    );
    let can_retry = on_retry.is_some();
    let retry = show(move || failed() && can_retry, {
        move || {
            let (id, on_retry) = (retry_id.clone(), on_retry.clone());
            button(ButtonVariant::Outline, ButtonSize::Xs)
                .named("queued-retry")
                .child(icon(Icon::RotateCcw))
                .child("Retry")
                .on_click(move |_| {
                    if let Some(f) = &on_retry {
                        let _ = f.call(id.clone());
                    }
                })
        }
    });
    let steering = show(
        move || sending() && msg().mode == QueueMode::Steer,
        move || {
            text("Steering")
                .named("queued-steering")
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle)
        },
    );
    let (key_id, i) = (id, Interaction::new());
    let offset = move || key.with_untracked(|id| q.offset(id));
    let row_el = div()
        .named("queued-message")
        .role(Role::ListItem)
        .interaction(i)
        // The row follows a dragged handle; where rows sit at rest is where a dragged one lands.
        .translate_y(move || gui::style::Calc::px(offset()))
        .on_measured(move |gui::Placed { bounds: b, .. }| {
            if gui::untrack(offset) == 0.0 {
                key.with_untracked(|id| q.measured(id, b.y, b.height));
            }
        })
        .track_focus(focus)
        .focusable()
        .aria_label(move || {
            let m = msg();
            let mode = match m.mode {
                QueueMode::AfterRun => "sends after this run",
                QueueMode::Steer => "steers at the next step",
            };
            let status = match m.status {
                QueueStatus::Queued => String::new(),
                QueueStatus::Sending => ", sending".to_owned(),
                QueueStatus::Failed => ", not delivered".to_owned(),
            };
            Some(format!("Message {}, {mode}{status}: {}", at(), m.text))
        })
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(8.0)
        .padding_x(8.0)
        .padding_y(6.0)
        .margin_x(4.0)
        .radius(move || c.get().radius.md)
        .background(move || (offset() != 0.0).then(|| c.get().card))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_key_down(move |ev: &KeyEvent| {
            if !i.focused() || gui::untrack(editing) {
                return false;
            }
            if ev.is(NamedKey::Enter) && !gui::untrack(sending) {
                q.start_edit(&key_id);
                true
            } else if ev.is(NamedKey::Delete) || ev.is(NamedKey::Backspace) {
                q.remove(&key_id);
                true
            } else {
                false
            }
        })
        .child(bullet)
        .child(div().flex_grow(1.0).min_width(0.0).child(body))
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .flex_shrink(0.0)
                .child(steering)
                .child(retry)
                .child(actions),
        );
    if motion::reduced() {
        row_el.animation(motion::fade_in(motion::FAST))
    } else {
        row_el.animation(rise())
    }
}

/// A new message rises 4 px and fades in.
fn rise() -> gui::Animation {
    use gui::motion::{Keyframe, Pose};
    use gui::style::Calc;
    gui::Animation::new(
        vec![Keyframe::new(
            0.0,
            Pose::default().opacity(Some(0.0)).translate_y(Some(Calc::px(4.0))),
        )],
        motion::DISCLOSE,
        motion::EASE_OUT,
    )
}

/// The message as a field: Enter saves, Shift+Enter adds a line, Escape cancels.
/// Call in the editor's own setup: the field is the session's.
fn editor(c: ChatcnHandle, q: Queue, id: String) -> Div {
    let now = q
        .list()
        .into_iter()
        .find(|m| m.id == id)
        .map(|m| m.text)
        .unwrap_or_default();
    let field = TextField::new(now);
    gui::component::on_mounted(move || field.focus.focus());
    let at = q.index(&id).unwrap_or(0).saturating_add(1);
    div()
        .named("queued-editor")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(
            text_input(&field)
                .named("queued-input")
                .multiline()
                .aria_label(format!("Edit message {at}"))
                .on_key_down(move |ev| {
                    if ev.is(NamedKey::Enter) && !ev.modifiers.shift {
                        if field.edit.with_untracked(|e| e.preedit().is_some()) {
                            return false;
                        }
                        q.finish_edit(&id, Some(field.text()));
                        true
                    } else if ev.is(NamedKey::Escape) {
                        q.finish_edit(&id, None);
                        true
                    } else {
                        false
                    }
                })
                .min_height(28.0)
                .padding_x(8.0)
                .padding_y(4.0)
                .radius(move || c.get().radius.sm)
                .border(1.0)
                .border_color(move || c.get().border_strong)
                .background(move || c.get().bg)
                .text_size(14.0)
                .text_color(move || c.get().fg),
        )
        .child(
            text("Enter to save, Shift+Enter for a new line, Esc to cancel")
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle),
        )
}

/// "Message removed." and Undo, in the removed message's place; the window pauses while it is hovered or holds
/// focus, however the focus came.
fn undo_row(c: ChatcnHandle, q: Queue) -> Div {
    let i = Interaction::new();
    let held = move || i.hovered() || i.focus_within();
    gui::component::on_mounted(move || {
        if gui::untrack(held) {
            q.pause();
        }
    });
    gui::watch(held, move |held, _| {
        if *held {
            q.pause();
        } else {
            q.resume();
        }
    });
    div()
        .named("queued-undo-row")
        .role(Role::ListItem)
        .interaction(i)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .height(36.0)
        .padding_left(40.0)
        .padding_right(8.0)
        .text_size(13.0)
        .text_color(move || c.get().fg_muted)
        .animation(motion::fade_in(motion::FAST))
        .child(text("Message removed.").flex_grow(1.0))
        .child(
            button(ButtonVariant::Ghost, ButtonSize::Xs)
                .named("queued-undo")
                .track_focus(q.undo_focus)
                .child(icon(Icon::RotateCcw))
                .child("Undo")
                .on_click(move |_| q.restore()),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mode_toggles_between_its_two_values() {
        assert_eq!(QueueMode::AfterRun.toggled(), QueueMode::Steer);
        assert_eq!(QueueMode::Steer.toggled(), QueueMode::AfterRun);
        let m = QueuedMessage::new("a", "Use pnpm").mode(QueueMode::Steer);
        assert_eq!(m.status, QueueStatus::Queued);
    }
}
