//! Message scroller (`ui/message-scroller`): the scrolling frame of a chat
//! thread. Its engine (`useMessageScroller`) keeps the thread pinned to the
//! bottom while replies stream and backs off when the reader scrolls up,
//! settles a new turn near the top with a peek of the one before, opens where
//! asked, keeps the reader's place when history is prepended, and says which
//! way there is more to read and which turn is in view.
//!
//! The thread is a virtual list ([`gui::list`], ADR-0014): a thread of a
//! million messages builds only the rows in view and a prefetch margin, and
//! every behaviour works on the messages' indices in the data, built or not.
//! The list holds the scroll position as a row and an offset into it, so a
//! message asked for lands at its logical edge once the rows around it are
//! measured. The scroll translation floors its offset to device pixels
//! (ADR-0020). History prepended above keeps the reader's message where it was
//! (the viewport reports the rows inserted to the list). The list's end
//! space lets the last turn scroll to the top.
//!
//! The list owns placement and follow. Its settled view and rows describe what the reader sees.
//! The thread's gap is part of each row (room below every message but the last), so the
//! list's offsets are its rows' boxes exactly. Scrolls jump: `gui` animates
//! no scroll, so `behavior: "smooth"` lands at once.

use gui::engine::{WorldCell, WorldRefCell};
use gui::hash::Set;
use std::ops::Range;
use std::rc::{Rc, Weak};
use std::time::Duration;

use gui::list::{Anchor, Edge, Hold, ListState, Stick, virtual_each_in};
use gui::prelude::*;
use gui::style::Calc;
use gui::{
    ComponentElement, Div, Effect, Element, ElementKey, Icon, Properties, Signal, clock, div, icon, key_of, watch,
};

use crate::button::{ButtonSize, ButtonVariant, button};
use crate::focus::StateLook;
use crate::theme::{ColorRole, use_theme};

const SCROLL_EPSILON: f64 = 0.5;
const AUTOSCROLLING_TIMEOUT: Duration = Duration::from_millis(180);

/// How tall a message is taken to be until one is measured.
const ROW_ESTIMATE: f32 = 96.0;

/// A height or offset in the list's `f64` pixels as an `f32` (small: one
/// relative to a row or the viewport).
#[expect(clippy::as_conversions, reason = "a pixel offset local to the viewport")]
fn local(v: f64) -> f32 {
    v as f32
}

/// Where a thread opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum MessageScrollerDefaultScrollPosition {
    /// Initially show the beginning of the message thread.
    Start,
    /// Initially show the most recent messages.
    #[default]
    End,
    /// The last anchored turn near the top, or the end when what follows it fits.
    LastAnchor,
}

/// Which edge of the viewport a message is brought to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum MessageScrollerScrollAlign {
    /// Align the target message with the start of the viewport.
    #[default]
    Start,
    /// Center the target message within the viewport.
    Center,
    /// Align the target message with the end of the viewport.
    End,
    /// Only as far as it takes to show it whole.
    Nearest,
}

/// How [`MessageScroller::scroll_to_message`] places a message.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct MessageScrollerScrollOptions {
    /// Where the target message should appear after a programmatic scroll.
    pub align: MessageScrollerScrollAlign,
    /// Room kept between the message and the edge; the scroller's own when `None`.
    pub scroll_margin: Option<f32>,
}

impl MessageScrollerScrollOptions {
    setters!(const
        align: MessageScrollerScrollAlign,
        scroll_margin: Option<f32>,
    );
}

/// Whether there is more of the thread above (`start`) and below (`end`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MessageScrollerScrollable {
    /// Whether more messages can be reached by scrolling toward the beginning.
    pub start: bool,
    /// Whether more messages can be reached by scrolling toward the end.
    pub end: bool,
}

impl MessageScrollerScrollable {
    const EMPTY: Self = Self {
        start: false,
        end: false,
    };
}

/// The messages in view and the anchored turn the reader is in, as indices
/// in the thread's data.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MessageScrollerVisibility {
    /// The last anchored turn whose top is at or above the line a new turn
    /// settles at (built or not).
    pub current_anchor: Option<usize>,
    /// The messages showing below that line.
    pub visible: Range<usize>,
}

impl MessageScrollerVisibility {
    const EMPTY: Self = Self {
        current_anchor: None,
        visible: 0..0,
    };
}

/// Vue's `MessageScrollerProvider` props.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct MessageScrollerProps {
    /// Follow the end of the thread while the reader is there.
    pub auto_scroll: bool,
    /// Which end of the thread to show on initial mount.
    pub default_scroll_position: MessageScrollerDefaultScrollPosition,
    /// How close to an edge counts as at it.
    pub scroll_edge_threshold: f32,
    /// How much of the turn before stays in view above a new anchored turn.
    pub scroll_previous_item_peek: f32,
    /// Default clearance around a message when scrolling it into view.
    pub scroll_margin: f32,
}

impl MessageScrollerProps {
    setters!(const
        auto_scroll: bool,
        default_scroll_position: MessageScrollerDefaultScrollPosition,
        scroll_edge_threshold: f32,
        scroll_previous_item_peek: f32,
        scroll_margin: f32,
    );
}

impl Default for MessageScrollerProps {
    fn default() -> Self {
        Self {
            auto_scroll: false,
            default_scroll_position: MessageScrollerDefaultScrollPosition::End,
            scroll_edge_threshold: 8.0,
            scroll_previous_item_peek: 64.0,
            scroll_margin: 0.0,
        }
    }
}

/// Vue's `createEngine`: the scroller's state between layouts.
struct Engine {
    props: Signal<MessageScrollerProps>,
    list: ListState,
    me: Weak<WorldRefCell<Engine>>,
    /// Owns the engine's timers: they are cancelled with the provider.
    owner: gui::Scope,
    autoscrolling: Signal<bool>,
    /// The gap below every message but the last, in pixels.
    gap: f32,
    /// The height of the content above the first message, inside that message's row.
    before: Rc<WorldCell<f32>>,
    /// The data as last rendered: its length, first and last keys.
    len: u64,
    first: Option<ElementKey>,
    last: Option<ElementKey>,
    last_anchor: Option<u64>,
    default_applied: bool,
    pending: Option<(u64, MessageScrollerScrollOptions)>,
    handled_anchors: Set<ElementKey>,
    /// Bumped by each programmatic scroll; the timer that ends autoscrolling
    /// acts only for the last.
    autoscroll_run: u64,
    #[cfg(test)]
    owner_runs: usize,
}

impl Engine {
    // ── At render ──────────────────────────────────────────────────────────

    /// The data as the viewport renders it: what changed since the last
    /// render, reported to the list before it builds (rows inserted above,
    /// the gap moving to the row that is no longer last).
    fn data(&mut self, len: u64, gap: f32, key: &dyn Fn(u64) -> ElementKey, anchor: &dyn Fn(u64) -> bool) {
        self.gap = gap;
        let first = (len > 0).then(|| key(0));
        let last = len.checked_sub(1).map(key);
        if (len, first, last) != (self.len, self.first, self.last) {
            let previous = self.len;
            // Earlier messages came in above: the old first found further down.
            let prepended = match self.first {
                Some(old) if first != Some(old) && len > previous => {
                    (1..=len.saturating_sub(previous)).find(|&k| key(k) == old).unwrap_or(0)
                }
                _ => 0,
            };
            if prepended > 0 {
                let (shown, before) = (self.list.anchor(), self.before.get());
                let free = self.current_stick() == Stick::Free;
                self.list.splice(0, 0, prepended);
                // What stood above the old first message leaves its row: the row starts that much lower.
                if before > 0.0 && free && shown.row == 0 {
                    self.list.scroll_to(
                        Anchor::default()
                            .row(prepended)
                            .key(self.first)
                            .offset(shown.offset - before),
                    );
                }
                if let Some((row, _)) = &mut self.pending {
                    *row = row.saturating_add(prepended);
                }
            }
            let was_last = previous.checked_sub(1).map(|r| r.saturating_add(prepended));
            // The old last message gains the gap as messages come after it,
            // the new last one loses it when those after it went.
            match (was_last, self.last) {
                (Some(r), Some(old)) if r.saturating_add(1) < len && key(r) == old => {
                    self.list.adjust_row_height(r, gap);
                }
                _ if prepended == 0 && first == self.first && len > 0 && len < previous => {
                    self.list.adjust_row_height(len.saturating_sub(1), -gap);
                }
                _ => {}
            }
            let added_anchors: Vec<_> = if previous > 0 {
                (previous.saturating_add(prepended)..len)
                    .filter(|&r| anchor(r))
                    .map(|r| (r, key(r)))
                    .collect()
            } else {
                Vec::new()
            };
            let replaced_anchor = match last {
                Some(k) if len == previous && prepended == 0 && last != self.last => len
                    .checked_sub(1)
                    .filter(|&r| anchor(r) && !self.handled_anchors.contains(&k))
                    .map(|r| (r, k)),
                _ => None,
            };
            (self.len, self.first, self.last) = (len, first, last);
            if self.pending.is_none()
                && prepended == 0
                && !(added_anchors.len() > 1 && self.current_stick() == Stick::End)
                && let Some(&(row, key)) = added_anchors.first().or(replaced_anchor.as_ref())
            {
                self.place_turn(row, Some(key));
                self.handled_anchors.insert(key);
            }
        }
        if !self.default_applied
            && self.props.get_untracked().default_scroll_position == MessageScrollerDefaultScrollPosition::LastAnchor
        {
            self.last_anchor = (0..len).rev().find(|&row| anchor(row));
        }
    }

    fn ready(&mut self, viewport: f32) {
        if viewport > 0.0 && !self.flush_pending_scroll_to_message() {
            self.apply_default_scroll_position();
        }
    }

    fn mark_autoscrolling(&mut self) {
        self.autoscroll_run = self.autoscroll_run.wrapping_add(1);
        self.autoscrolling.set(true);
        let (me, run) = (self.me.clone(), self.autoscroll_run);
        self.owner.run(|| {
            clock::after(AUTOSCROLLING_TIMEOUT, move || {
                if let Some(engine) = me.upgrade() {
                    engine.try_with_mut(|e| {
                        if e.autoscroll_run == run {
                            e.autoscrolling.set(false);
                        }
                    });
                }
            })
        });
    }

    // ── Moving the viewport ────────────────────────────────────────────────

    fn current_stick(&self) -> Stick {
        self.list
            .command("MessageScroller::current_stick", None, |_, _, stick| stick)
    }

    /// A row's height without the gap below it.
    fn visual_height_of(&self, row: u64, height: f32) -> f32 {
        if row.saturating_add(1) < self.len {
            (height - self.gap).max(0.0)
        } else {
            height
        }
    }

    fn scroll_to_start(&mut self) -> bool {
        let list = self.list;
        list.command("MessageScroller::scroll_to_start", None, |view, _, _| {
            if view.viewport <= 0.0 {
                return false;
            }
            list.scroll_to_row(0);
            true
        })
    }

    fn scroll_to_end(&mut self) -> bool {
        let list = self.list;
        list.command("MessageScroller::scroll_to_end", None, |view, _, _| {
            if view.viewport <= 0.0 {
                return false;
            }
            if view.extent - f64::from(view.viewport) - view.top > SCROLL_EPSILON {
                self.mark_autoscrolling();
            }
            list.scroll_to_end();
            true
        })
    }

    fn place_turn(&mut self, row: u64, key: Option<ElementKey>) {
        let props = self.props.get_untracked();
        self.list.set_stick(Stick::Row {
            row,
            key,
            edge: Edge::Start,
            margin: props.scroll_margin + props.scroll_previous_item_peek,
            hold: Hold::WhileGrowing,
            then_end: props.auto_scroll,
        });
    }

    fn scroll_to_element(&mut self, row: u64, options: MessageScrollerScrollOptions) -> bool {
        let list = self.list;
        list.command("MessageScroller::scroll_to_element", Some(row), |view, bounds, _| {
            let Some((top, height)) = bounds else { return false };
            if view.viewport <= 0.0 {
                return false;
            }
            let edge = match options.align {
                MessageScrollerScrollAlign::Start => Edge::Start,
                MessageScrollerScrollAlign::Center => Edge::Center,
                MessageScrollerScrollAlign::End => Edge::End,
                MessageScrollerScrollAlign::Nearest => {
                    let h = f64::from(self.visual_height_of(row, height));
                    if top >= view.top && top + h <= view.top + f64::from(view.viewport) {
                        return true;
                    }
                    if top < view.top { Edge::Start } else { Edge::End }
                }
            };
            // Stick aligns the whole row, including the gap below the message.
            let gap = if row.saturating_add(1) < self.len {
                self.gap
            } else {
                0.0
            };
            let margin = options
                .scroll_margin
                .unwrap_or(self.props.get_untracked().scroll_margin);
            let margin = match edge {
                Edge::Start => margin,
                Edge::Center => margin + gap * 0.5,
                Edge::End => margin - gap,
            };
            self.list.set_stick(Stick::Row {
                row,
                key: None,
                edge,
                margin,
                hold: Hold::UntilPlaced,
                then_end: false,
            });
            true
        })
    }

    fn scroll_to_message(&mut self, row: u64, options: MessageScrollerScrollOptions) -> bool {
        let list = self.list;
        list.command("MessageScroller::scroll_to_message", None, |view, _, _| {
            self.default_applied = true;
            if view.viewport > 0.0 && self.len > 0 {
                if row >= self.len {
                    return false;
                }
                self.pending = None;
                return self.scroll_to_element(row, options);
            }
            // Before the thread has a message laid out: placed once it has.
            self.pending = Some((row, options));
            true
        })
    }

    fn flush_pending_scroll_to_message(&mut self) -> bool {
        let Some((row, options)) = self.pending else {
            return false;
        };
        if !self.scroll_to_element(row, options) {
            return false;
        }
        self.pending = None;
        self.default_applied = true;
        true
    }

    fn apply_default_scroll_position(&mut self) -> bool {
        if self.default_applied || self.len == 0 {
            return false;
        }
        let applied = match self.props.get_untracked().default_scroll_position {
            MessageScrollerDefaultScrollPosition::Start => self.scroll_to_start(),
            MessageScrollerDefaultScrollPosition::End => self.scroll_to_end(),
            MessageScrollerDefaultScrollPosition::LastAnchor => {
                let list = self.list;
                list.command("MessageScroller::last_anchor", self.last_anchor, |view, bounds, _| {
                    if let (Some(a), Some((top, _))) = (self.last_anchor, bounds)
                        && view.extent - top > f64::from(view.viewport)
                    {
                        self.place_turn(a, None);
                        true
                    } else {
                        self.scroll_to_end()
                    }
                })
            }
        };
        if applied {
            self.default_applied = true;
        }
        applied
    }
}

/// A thread's scroll state and commands, as the parts below a
/// [`message_scroller_provider`] read it (Vue's
/// `useMessageScroller`). It is the provider's: it lives while the provider
/// is mounted.
///
/// Its engine is the world's that made the provider: a check writes none of
/// a live one's (ADR-0034, S7). Data edits and explicit commands issue list policies.
#[derive(Clone)]
pub struct MessageScroller {
    list: ListState,
    engine: Rc<WorldRefCell<Engine>>,
    scrollable: gui::Computed<MessageScrollerScrollable>,
    visibility: gui::Holder<gui::Computed<MessageScrollerVisibility>>,
}

impl MessageScroller {
    /// Made in the provider's setup: what it makes belongs to the provider.
    fn new(props: MessageScrollerProps) -> Self {
        let list = ListState::new(ROW_ESTIMATE);
        list.set_end_tolerance(props.scroll_edge_threshold);
        list.follow_tail(props.auto_scroll);
        // Build the first window at the requested edge. The ready callback
        // also handles a thread that first mounts without messages.
        if props.default_scroll_position == MessageScrollerDefaultScrollPosition::End {
            list.scroll_to_end();
        }
        let props = Signal::new(props);
        let scrollable = list.derive(move |view, _| {
            let threshold = f64::from(props.get().scroll_edge_threshold);
            MessageScrollerScrollable {
                start: view.top > threshold,
                // Before its first layout the view has no viewport: the end is unknown, not away.
                end: view.viewport > 0.0 && !list.is_at_end(),
            }
        });
        let visibility = gui::Holder::new();
        let autoscrolling = Signal::labeled("message scroller autoscrolling", false);
        let owner = gui::Scope::new();
        let engine = Rc::new_cyclic(|me| {
            let engine = Engine {
                props,
                list,
                me: me.clone(),
                owner,
                autoscrolling,
                gap: 0.0,
                before: Rc::new(WorldCell::new("the height before the first message", 0.0)),
                len: 0,
                first: None,
                last: None,
                last_anchor: None,
                default_applied: false,
                pending: None,
                handled_anchors: Set::default(),
                autoscroll_run: 0,
                #[cfg(test)]
                owner_runs: 0,
            };
            WorldRefCell::new("a message scroller's engine", engine)
        });
        // No scrollbar while the engine scrolls the thread itself.
        Effect::new(move || list.hide_scrollbar(autoscrolling.get()));
        let weak = Rc::downgrade(&engine);
        watch(
            move || (list.view(), list.wheels(), list.stick()),
            move |(view, wheels, stick), (old, old_wheels, _)| {
                if let Some(engine) = weak.upgrade() {
                    engine.try_with_mut(|e| {
                        #[cfg(test)]
                        {
                            e.owner_runs = e.owner_runs.saturating_add(1);
                        }
                        e.ready(view.viewport);
                        if wheels == old_wheels && *stick != Stick::Free && view.top - old.top > SCROLL_EPSILON {
                            e.mark_autoscrolling();
                        }
                    });
                }
            },
        );
        Self {
            list,
            engine,
            scrollable,
            visibility,
        }
    }

    /// The virtual list the thread is laid out by.
    #[must_use]
    pub fn list(&self) -> &ListState {
        &self.list
    }

    /// Whether there is more of the thread above and below (reactive).
    #[must_use]
    pub fn scrollable(&self) -> MessageScrollerScrollable {
        if self.scrollable.is_alive() {
            self.scrollable.get()
        } else {
            MessageScrollerScrollable::EMPTY
        }
    }

    /// The messages in view and the anchored turn the reader is in (reactive).
    #[must_use]
    pub fn visibility(&self) -> MessageScrollerVisibility {
        if self.scrollable.is_alive() {
            self.visibility
                .get()
                .map_or(MessageScrollerVisibility::EMPTY, |v| v.get())
        } else {
            MessageScrollerVisibility::EMPTY
        }
    }

    /// Jump to the start of the thread.
    pub fn scroll_to_start(&self) -> bool {
        if !self.scrollable.is_alive() {
            return false;
        }
        self.engine.try_with_mut(|e| e.scroll_to_start()).unwrap_or(false)
    }

    /// Jump to the end of the thread, following it from there with `auto_scroll`.
    pub fn scroll_to_end(&self) -> bool {
        if !self.scrollable.is_alive() {
            return false;
        }
        self.engine.try_with_mut(|e| e.scroll_to_end()).unwrap_or(false)
    }

    /// Bring message `index` (its place in the thread's data, built or not)
    /// into view; before the thread has a message, once it has. False when
    /// the thread has messages and none at `index`.
    pub fn scroll_to_message(&self, index: usize, options: MessageScrollerScrollOptions) -> bool {
        if !self.scrollable.is_alive() {
            return false;
        }
        let row = u64::try_from(index).unwrap_or(u64::MAX);
        self.engine
            .try_with_mut(|e| e.scroll_to_message(row, options))
            .unwrap_or(false)
    }

    /// Take the provider's new props: those read as the thread moves (the
    /// peek, the margin, the edge threshold, following the end).
    fn set_props(&self, props: MessageScrollerProps) {
        let previous = self.engine.with(|e| e.props);
        let old = previous.get_untracked();
        if old.scroll_edge_threshold != props.scroll_edge_threshold {
            self.list.set_end_tolerance(props.scroll_edge_threshold);
        }
        if old.auto_scroll != props.auto_scroll {
            self.list.follow_tail(props.auto_scroll);
        }
        previous.set(props);
    }
}

/// Mount a thread and build its parts in its scope. A change to the peek or
/// follow policy updates the existing thread. A new key opens a fresh one.
#[must_use]
pub fn message_scroller_provider<M, E: IntoElement>(
    props: impl gui::value::IntoValue<MessageScrollerProps, M>,
    body: impl FnOnce(&MessageScroller) -> E + Clone + 'static,
) -> ComponentElement {
    let props = props.into_value();
    gui::component::once::component(move || {
        // A conversation without a named route still has a static page.
        // An explicit page or an enclosing router retains precedence.
        let page = gui::profile::auto_page();
        page.site(gui::profile::page_site());
        gui::on_cleanup(move || drop(page));
        let scroller = match props {
            gui::value::Value::Fixed(p) => MessageScroller::new(p),
            gui::value::Value::Bound(read) => {
                let state = MessageScroller::new(gui::untracked(|| read()));
                let target = state.clone();
                watch(move || read(), move |new, _| target.set_props(*new));
                state
            }
        };
        body(&scroller).into_element()
    })
}

/// The frame: it clips the [`MessageScroller::viewport`] and holds the
/// [`MessageScroller::button`] over it.
#[must_use]
pub fn message_scroller() -> Div {
    div()
        .named("message-scroller")
        .position(Position::Relative)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .size(pct(100.0))
        .min_height(0.0)
        .overflow(Overflow::Hidden)
}

type Meta<T> = Rc<dyn for<'a> Fn(&'a T) -> (&'a str, bool)>;
type Row<T> = Rc<dyn Fn(gui::list::ListRow, gui::Computed<T>) -> Div>;

/// A window of keyed messages. The source changes when messages are inserted,
/// removed or reordered. A retained message binds its contents to its own data.
/// The row's computed value tracks replacements under the same key. Its handle
/// gives its live index after insertion or reordering.
impl MessageScroller {
    /// Build a windowed viewport from the message source and its row builder.
    #[must_use]
    #[track_caller]
    pub fn viewport<T: Clone + PartialEq + 'static, M>(
        &self,
        items: impl gui::value::IntoValue<Vec<T>, M>,
        meta: impl for<'a> Fn(&'a T) -> (&'a str, bool) + 'static,
        row: impl Fn(gui::list::ListRow, gui::Computed<T>) -> Div + 'static,
    ) -> MessageScrollerViewport<T> {
        MessageScrollerViewport {
            state: self.clone(),
            items: items.into_value(),
            meta: Rc::new(meta),
            row: Rc::new(row),
            gap: None,
            before: None,
            viewport: Rc::new(|v| v),
        }
    }
}

/// Virtualized message content that shares scroll state with its provider.
#[derive(Clone)]
pub struct MessageScrollerViewport<T: 'static> {
    items: gui::value::Value<Vec<T>>,
    meta: Meta<T>,
    row: Row<T>,
    gap: Option<f32>,
    before: Option<Rc<dyn Fn() -> Element>>,
    viewport: Rc<dyn Fn(Div) -> Div>,
    state: MessageScroller,
}

impl<T: 'static> MessageScrollerViewport<T> {
    /// Set the gap between consecutive message rows in logical pixels.
    #[must_use]
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Content above the first message, such as a button that loads earlier ones. It scrolls with the thread, so
    /// only a reader at its start sees it. Earlier messages that come in take it with them: those shown keep
    /// their place.
    #[must_use]
    pub fn before<E: IntoElement>(mut self, content: impl Fn() -> E + 'static) -> Self {
        self.before = Some(Rc::new(move || content().into_element()));
        self
    }

    /// Customize the viewport's container before its message rows are mounted.
    #[must_use]
    pub fn viewport(mut self, f: impl Fn(Div) -> Div + 'static) -> Self {
        self.viewport = Rc::new(f);
        self
    }
}

impl<T: Clone + PartialEq + 'static> IntoElement for MessageScrollerViewport<T> {
    fn into_element(self) -> Element {
        gui::component::once::component(move || self.mount().into_element()).into_element()
    }
}

/// The data source publishes whole vectors. Compare anchor flags at publication
/// and splice only the edited interval into the sorted index. Streaming a
/// reply with unchanged flags leaves the index and its readers asleep.
fn anchor_index(flags: gui::Computed<Rc<[bool]>>) -> Signal<Vec<usize>> {
    let indices = |flags: &[bool], start: usize| {
        flags
            .iter()
            .enumerate()
            .filter_map(move |(i, &anchor)| anchor.then_some(start.saturating_add(i)))
            .collect::<Vec<_>>()
    };
    let index = Signal::new(flags.with_untracked(|flags| indices(flags, 0)));
    watch(
        move || flags.get(),
        move |new, old| {
            let prefix = old.iter().zip(new.iter()).take_while(|(a, b)| a == b).count();
            let common = old.len().min(new.len()).saturating_sub(prefix);
            let suffix = old
                .iter()
                .rev()
                .zip(new.iter().rev())
                .take(common)
                .take_while(|(a, b)| a == b)
                .count();
            let old_end = old.len().saturating_sub(suffix);
            let new_end = new.len().saturating_sub(suffix);
            let additions = indices(new.get(prefix..new_end).unwrap_or_default(), prefix);
            index.update(|rows| {
                let start = rows.partition_point(|&row| row < prefix);
                let end = rows.partition_point(|&row| row < old_end);
                if old_end != new_end
                    && let Some(tail) = rows.get_mut(end..)
                {
                    for row in tail {
                        *row = row.saturating_sub(old_end).saturating_add(new_end);
                    }
                }
                rows.splice(start..end, additions);
            });
        },
    );
    index
}

impl<T: Clone + PartialEq + 'static> MessageScrollerViewport<T> {
    fn mount(self) -> Div {
        let Self {
            items,
            meta,
            row,
            viewport,
            gap,
            before,
            state,
        } = self;
        let design = crate::use_design();
        let row_gap = move || gap.unwrap_or_else(|| design.message_scroller().gap);
        let items = gui::Computed::new(move || match &items {
            gui::value::Value::Fixed(rows) => rows.clone(),
            gui::value::Value::Bound(f) => f(),
        });
        let count = gui::Computed::new(move || items.with(|rows| u64::try_from(rows.len()).unwrap_or(u64::MAX)));
        let anchor_meta = meta.clone();
        let anchors = anchor_index(gui::Computed::new(move || {
            items.with(|rows| rows.iter().map(|item| anchor_meta(item).1).collect())
        }));
        let (props, before_height) = state.engine.with(|e| (e.props, e.before.clone()));
        state.visibility.hold(state.list.derive(move |view, rows| {
            let props = props.get();
            let line = props.scroll_margin + props.scroll_previous_item_peek;
            let len = count.get();
            let gap = row_gap();
            let mut visible = None;
            let mut at = rows.first().and_then(|r| r.row.checked_sub(1));
            for row in rows {
                if row.top <= line + local(SCROLL_EPSILON) {
                    at = Some(row.row);
                }
                let gap = if row.row.saturating_add(1) < len { gap } else { 0.0 };
                if row.top + (row.height - gap).max(0.0) > line && row.top < view.viewport {
                    let i = usize::try_from(row.row).unwrap_or(usize::MAX);
                    visible.get_or_insert(i..i).end = i.saturating_add(1);
                }
            }
            let current_anchor = at.and_then(|at| {
                anchors.with(|anchors| {
                    let n = anchors.partition_point(|i| u64::try_from(*i).is_ok_and(|i| i <= at));
                    n.checked_sub(1).and_then(|i| anchors.get(i)).copied()
                })
            });
            MessageScrollerVisibility {
                current_anchor,
                visible: visible.unwrap_or(0..0),
            }
        }));
        let lookup = move |i| {
            items.with(|rows| {
                usize::try_from(i)
                    .ok()
                    .and_then(|i| rows.get(i))
                    .map_or((ElementKey::default(), false), |item| {
                        let (id, anchor) = meta(item);
                        (key_of(id), anchor)
                    })
            })
        };
        let engine = Rc::downgrade(&state.engine);
        let data = lookup.clone();
        Effect::new(move || {
            items.with(|_| ());
            let len = count.get();
            let gap = row_gap();
            gui::untracked(|| {
                if let Some(engine) = engine.upgrade() {
                    engine.try_with_mut(|e| e.data(len, gap, &|i| data(i).0, &|i| data(i).1));
                }
            });
        });
        virtual_each_in(
            &state.list,
            move || count.get(),
            move |i| lookup(i).0,
            move |handle| {
                // The mounted row keeps this fallback; its computed below reads every later item and index.
                let initial = items.with_untracked(|rows| {
                    usize::try_from(handle.index_untracked())
                        .ok()
                        .and_then(|i| rows.get(i))
                        .cloned()
                });
                let content = initial.map(|initial| {
                    let item = gui::Computed::new(move || {
                        items.with(|rows| {
                            usize::try_from(handle.index())
                                .ok()
                                .and_then(|i| rows.get(i))
                                .unwrap_or(&initial)
                                .clone()
                        })
                    });
                    row(handle, item)
                });
                let before = before.clone().map(|before| {
                    let height = Rc::clone(&before_height);
                    gui::component::show(
                        move || handle.index() == 0,
                        move || {
                            let height = Rc::clone(&height);
                            div()
                                .named("message-scroller-before")
                                .on_measured(move |placed| height.set(placed.bounds.height))
                                .child(before())
                        },
                    )
                });
                div()
                    .named("message-scroller-item")
                    // One turn occupies one position. Lists in its content
                    // keep their own item roles, independent of that position.
                    .role(gui::Role::ListItem)
                    .width(pct(100.0))
                    .min_width(0.0)
                    .flex_shrink(0.0)
                    .padding_bottom(move || {
                        if handle.index().saturating_add(1) < count.get() {
                            row_gap()
                        } else {
                            0.0
                        }
                    })
                    .child(before)
                    .child(content)
            },
            move |v| {
                viewport(
                    v.position(Position::Relative)
                        .flex(Flex::grow(1.0))
                        .min_height(0.0)
                        .mask(ScrollFade::new(Axis::Vertical).start(false).end(true).size(None)),
                )
            },
        )
        .named("message-scroller-viewport")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .size(pct(100.0))
        .min_height(0.0)
        .min_width(0.0)
    }
}

/// Which end of the thread the button jumps to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum MessageScrollerDirection {
    /// Scroll toward the earliest messages.
    Start,
    /// Scroll toward the most recent messages.
    #[default]
    End,
}

/// A round arrow button centred over the bottom (or top) edge, shown while
/// there is more of the thread that way, jumping there. Vue centres it with
/// `-translate-x-1/2`; here a full-width row that lets clicks through centres it.
impl MessageScroller {
    /// Build a button that scrolls this thread in the supplied direction.
    #[must_use]
    pub fn button(&self, direction: MessageScrollerDirection) -> ComponentElement {
        let state = self.clone();
        gui::component::once::component(move || scroll_button(state, direction))
    }
}

fn scroll_button(state: MessageScroller, direction: MessageScrollerDirection) -> Div {
    let t = use_theme();
    let scrollable = state.scrollable;
    let active = move || match direction {
        MessageScrollerDirection::Start => scrollable.get().start,
        MessageScrollerDirection::End => scrollable.get().end,
    };
    let arrow = icon(Icon::ArrowDown).when(direction == MessageScrollerDirection::Start, |i| i.rotate(180.0));
    let control = button(ButtonVariant::Secondary, ButtonSize::IconSm);
    let i = control.interaction();
    let control = control
        .named("message-scroller-button")
        .border(1.0)
        .background(move || {
            t.color(if i.hovered() {
                ColorRole::Muted
            } else {
                ColorRole::Background
            })
        })
        .text_color(move || t.color(ColorRole::Foreground))
        .bound_focus_ring(i, move || t.color(ColorRole::Border))
        .transition(Properties::TRANSFORM | Properties::OPACITY)
        .duration_ms(move || crate::design::Motion::scroller_button(active()).0)
        .ease(move || crate::design::Motion::scroller_button(active()).1)
        .scale(move || if active() { 1.0 } else { 0.95 })
        .opacity(move || if active() { 1.0 } else { 0.0 })
        .translate_y(move || {
            Calc::fraction(if active() {
                0.0
            } else {
                match direction {
                    MessageScrollerDirection::End => 1.0,
                    MessageScrollerDirection::Start => -1.0,
                }
            })
        })
        .disabled(move || !active())
        .child(arrow)
        .on_click(move |_| {
            match direction {
                MessageScrollerDirection::Start => state.scroll_to_start(),
                MessageScrollerDirection::End => state.scroll_to_end(),
            };
        });
    let row = div()
        .position(Position::Absolute)
        .left(0.0)
        .right(0.0)
        .display(Display::Flex)
        .justify_content(Justify::Center)
        .pass_through()
        .child(control);
    match direction {
        MessageScrollerDirection::End => row.bottom(16.0),
        MessageScrollerDirection::Start => row.top(16.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gui::Scenario;
    use gui::layout::Content;
    #[expect(clippy::disallowed_types, reason = "RefCell is used only for test-local state")]
    use std::cell::RefCell;
    use std::rc::Rc;

    const WIDTH: u32 = 400;
    const HEIGHT: f32 = 600.0;

    #[derive(Clone, PartialEq)]
    struct Msg {
        id: String,
        user: bool,
        height: f32,
    }

    /// Message `i`: a user turn on even indices, 40 px tall; a reply 120 px.
    fn msg(i: usize) -> Msg {
        let user = i.is_multiple_of(2);
        Msg {
            id: format!("m{i}"),
            user,
            height: if user { 40.0 } else { 120.0 },
        }
    }

    fn thread_of(n: usize) -> Vec<Msg> {
        (0..n).map(msg).collect()
    }

    fn test_viewport(state: &MessageScroller, msgs: Signal<Vec<Msg>>) -> MessageScrollerViewport<Msg> {
        state.viewport(
            msgs,
            |m: &Msg| (m.id.as_str(), m.user),
            move |_, m| {
                div()
                    .height(move || m.with(|m| m.height))
                    .child(gui::text_bound(move || m.with(|m| m.id.clone())))
            },
        )
    }

    /// A 400×600 thread of `msgs` under a provider with `props`, settled,
    /// and the provider's scroller (as a control inside it reads it).
    fn scenario<M>(
        props: impl gui::value::IntoValue<MessageScrollerProps, M> + Copy + 'static,
        msgs: Signal<Vec<Msg>>,
    ) -> (Scenario, MessageScroller) {
        #[expect(clippy::disallowed_types, reason = "test-local state read back by the fixture")]
        let got: Rc<RefCell<Option<MessageScroller>>> = Rc::default();
        let into = Rc::clone(&got);
        let mut s = Scenario::measuring(
            move || {
                let into = Rc::clone(&into);
                div()
                    .width(400.0)
                    .height(HEIGHT)
                    .child(message_scroller_provider(props, move |s| {
                        *into.borrow_mut() = Some(s.clone());
                        message_scroller().child(test_viewport(s, msgs))
                    }))
                    .into_element()
            },
            WIDTH,
            600,
            1.0,
        )
        .unwrap();
        // Every frame is checked against a cold one (the viewport's render
        // writes nothing), with `GUI_COLD_CHECK` set or not.
        s.check_cold(true);
        s.settle().unwrap();
        s.settle().unwrap();
        let state = got.borrow().clone().unwrap();
        (s, state)
    }

    /// The messages built: id and the top of their box in window coordinates.
    fn built(s: &Scenario) -> Vec<(String, f32)> {
        let frame = s.last();
        frame
            .walk()
            .filter_map(|n| match &n.content {
                Content::Text { content, .. } if content.starts_with('m') => {
                    Some((content.to_string(), gui::testing::window_bounds(frame, n).y))
                }
                _ => None,
            })
            .collect()
    }

    fn top_of(s: &Scenario, id: &str) -> Option<f32> {
        built(s).into_iter().find(|(m, _)| m == id).map(|(_, y)| y)
    }

    /// Check the requested edge against the committed layout and the scroll
    /// transform separately. This fixture has one scroller at scale 1.
    fn assert_message_top(s: &Scenario, id: &str, expected: f32) -> f32 {
        let frame = s.last();
        let scroll = frame
            .walk()
            .find_map(|n| n.scroll(gui::inspect::OUTSIDE))
            .expect("message viewport scroll");
        let node = frame
            .walk()
            .find(|n| matches!(&n.content, Content::Text { content, .. } if content.as_ref() == id))
            .expect("message text");
        let layout_top = node.bounds(gui::inspect::OUTSIDE).y;
        assert_eq!(layout_top - scroll.offset.1, expected, "{id}: logical top");
        // ADR-0020 floors the offset, with values within 0.001 device px
        // of the next pixel counted as that pixel.
        let window_top = gui::testing::window_bounds(frame, node).y;
        assert_eq!(
            window_top,
            layout_top - (scroll.offset.1 + 0.001).floor(),
            "{id}: window top"
        );
        window_top
    }

    /// The message whose box holds the viewport's top, and its top.
    fn at_top(s: &Scenario, msgs: &[Msg]) -> (String, f32) {
        built(s)
            .into_iter()
            .find(|(id, y)| {
                let h = msgs.iter().find(|m| &m.id == id).map_or(0.0, |m| m.height);
                *y <= 0.0 && y + h > 0.0
            })
            .unwrap()
    }

    #[test]
    fn a_turn_keeps_its_own_rank_and_the_items_of_a_nested_list() {
        let mut scene = Scenario::measuring(
            || {
                message_scroller_provider(MessageScrollerProps::default(), |state| {
                    message_scroller().child(state.viewport(
                        vec![msg(0)],
                        |m: &Msg| (m.id.as_str(), m.user),
                        |_, _| {
                            div()
                                .role(gui::Role::List)
                                .child(div().role(gui::Role::ListItem).child(gui::text("one")))
                                .child(div().role(gui::Role::ListItem).child(gui::text("two")))
                        },
                    ))
                })
                .into_element()
            },
            WIDTH,
            600,
            1.0,
        )
        .unwrap();
        scene.settle().unwrap();
        let mut text = gui::text::TextSystem::new();
        let tree = gui::access::tree(scene.last(), None, 1.0, "chat", &mut text);
        let items: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.role() == gui::Role::ListItem)
            .collect();
        assert_eq!(items.len(), 3);
        let ranked: Vec<_> = items.iter().filter_map(|(_, n)| n.position_in_set()).collect();
        assert_eq!(ranked, [0]);
    }

    /// Before the first layout a long thread is not yet known to end below
    /// the view, so nothing offers to scroll to its end; laid out, it is.
    #[test]
    fn the_end_is_unknown_until_the_view_is_laid_out() {
        let msgs = Signal::new(thread_of(100));
        let first = Rc::new(std::cell::Cell::new(None));
        let into = Rc::clone(&first);
        #[expect(clippy::disallowed_types, reason = "test-local state read back by the fixture")]
        let got: Rc<RefCell<Option<MessageScroller>>> = Rc::default();
        let keep = Rc::clone(&got);
        let props =
            MessageScrollerProps::default().default_scroll_position(MessageScrollerDefaultScrollPosition::Start);
        let mut s = Scenario::measuring(
            move || {
                let (into, keep) = (Rc::clone(&into), Rc::clone(&keep));
                div()
                    .width(400.0)
                    .height(HEIGHT)
                    .child(message_scroller_provider(props, move |s| {
                        let viewport = test_viewport(s, msgs);
                        into.set(into.get().or(Some(s.scrollable.get_untracked().end)));
                        *keep.borrow_mut() = Some(s.clone());
                        message_scroller().child(viewport)
                    }))
                    .into_element()
            },
            WIDTH,
            600,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        assert_eq!(first.get(), Some(false), "before layout");
        let state = got.borrow().clone().unwrap();
        assert!(state.scrollable().end, "laid out at the start of 100 messages");
    }

    /// A viewport replaced by another in one update: the new one's setup
    /// installs its anchor lookup before the old one's cleanup runs, which
    /// takes back only its own, so the turn in view is still known.
    #[test]
    fn a_viewport_replaced_in_one_update_keeps_the_anchor_lookup() {
        let msgs = Signal::new(thread_of(100));
        let which = Signal::new(false);
        #[expect(clippy::disallowed_types, reason = "test-local state read back by the fixture")]
        let got: Rc<RefCell<Option<MessageScroller>>> = Rc::default();
        let into = Rc::clone(&got);
        let mut s = Scenario::measuring(
            move || {
                let into = Rc::clone(&into);
                div()
                    .width(400.0)
                    .height(HEIGHT)
                    .child(message_scroller_provider(MessageScrollerProps::default(), move |s| {
                        *into.borrow_mut() = Some(s.clone());
                        let state = s.clone();
                        message_scroller().child(gui::component::dynamic_view(
                            move || which.get(),
                            move |_| test_viewport(&state, msgs),
                        ))
                    }))
                    .into_element()
            },
            WIDTH,
            600,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        let state = got.borrow().clone().unwrap();
        let before = state.visibility().current_anchor;
        assert!(before.is_some(), "a turn in view to begin with");
        s.act("replace the viewport", || which.set(true));
        s.settle().unwrap();
        s.act("a reply streams on", || {
            msgs.update(|m| m.push(msg(100)));
        });
        s.settle().unwrap();
        assert!(
            state.visibility().current_anchor.is_some(),
            "the new viewport's anchors are still read"
        );
    }

    /// The rows mounted again have a height from the start: what their first
    /// data run edits is taken as any later edit is.
    #[test]
    fn a_reply_that_comes_as_the_viewport_is_replaced_lands_as_any_other() {
        let after_a_reply = |replaced: bool| {
            let msgs = Signal::new(thread_of(100));
            let which = Signal::new(false);
            #[expect(clippy::disallowed_types, reason = "test-local state read back by the fixture")]
            let got: Rc<RefCell<Option<MessageScroller>>> = Rc::default();
            let into = Rc::clone(&got);
            let mut s = Scenario::measuring(
                move || {
                    let into = Rc::clone(&into);
                    div()
                        .width(400.0)
                        .height(HEIGHT)
                        .child(message_scroller_provider(
                            MessageScrollerProps::default().auto_scroll(true),
                            move |s| {
                                *into.borrow_mut() = Some(s.clone());
                                let state = s.clone();
                                message_scroller().child(gui::component::dynamic_view(
                                    move || which.get(),
                                    move |_| test_viewport(&state, msgs),
                                ))
                            },
                        ))
                        .into_element()
                },
                WIDTH,
                600,
                1.0,
            )
            .unwrap();
            s.settle().unwrap();
            s.act("a reply comes", || {
                gui::batch(|| {
                    which.set(replaced);
                    // An odd one, a reply (`msg`).
                    msgs.update(|m| m.push(msg(101)));
                });
            });
            s.settle().unwrap();
            let state = got.borrow().clone().unwrap();
            (
                top_of(&s, "m101"),
                state.scrollable(),
                state.visibility().current_anchor,
            )
        };
        let plain = after_a_reply(false);
        assert!(plain.0.is_some(), "the reply is in view");
        assert_eq!(after_a_reply(true), plain);
    }

    #[test]
    fn a_mounted_thread_follows_the_preset_gap_unless_overridden() {
        for fixed_gap in [None, Some(16.0)] {
            let messages = Signal::new(thread_of(3));
            let mut scene = Scenario::measuring(
                move || {
                    message_scroller_provider(MessageScrollerProps::default(), move |state| {
                        let rows = test_viewport(state, messages);
                        let rows = match fixed_gap {
                            Some(px) => rows.gap(px),
                            None => rows,
                        };
                        message_scroller().child(rows)
                    })
                    .into_element()
                },
                WIDTH,
                600,
                1.0,
            )
            .expect("message scroller scene");
            let design = crate::use_design();
            for (preset, gap) in [(crate::VEGA, 32.0), (crate::design::NOVA, 24.0)] {
                scene.act(preset.name, || design.set(preset));
                scene.settle().expect("preset applied");
                let first = top_of(&scene, "m0").expect("first message");
                let second = top_of(&scene, "m1").expect("second message");
                assert_eq!(second - first, 40.0 + fixed_gap.unwrap_or(gap));
            }
        }
    }

    #[test]
    fn opening_scrolls_to_the_available_end_and_keeps_the_offset_when_a_reply_grows() {
        for auto_scroll in [false, true] {
            let mut rows = thread_of(2);
            rows[0].height = 250.0;
            rows[1].height = 400.0;
            let messages = Signal::new(rows);
            let props = MessageScrollerProps::default()
                .auto_scroll(auto_scroll)
                .scroll_margin(24.0)
                .scroll_previous_item_peek(64.0);
            let (mut scene, state) = scenario(props, messages);
            assert_eq!(top_of(&scene, "m1"), Some(HEIGHT - 400.0));
            assert!(!state.scrollable().end);

            scene.act("reply grows after opening", || {
                messages.update(|rows| rows[1].height += 72.0)
            });
            scene.settle().unwrap();
            // Opening at the end is a one-shot jump. With auto-scroll
            // enabled it also engages follow mode (D192).
            let expected = if auto_scroll { HEIGHT - 472.0 } else { HEIGHT - 400.0 };
            assert_eq!(top_of(&scene, "m1"), Some(expected), "auto_scroll={auto_scroll}");
            assert_eq!(state.scrollable().end, !auto_scroll);
        }
    }

    #[test]
    fn a_hundred_thousand_messages_build_only_the_rows_in_view() {
        let msgs = Signal::new(thread_of(100_000));
        let (mut s, state) = scenario(MessageScrollerProps::default(), msgs);
        let rows = built(&s);
        assert!(rows.len() < 40, "{} rows built", rows.len());
        // It opens at the end: the last message (a reply) ends at the viewport's.
        assert_eq!(top_of(&s, "m99999"), Some(HEIGHT - 120.0));
        assert_eq!(
            state.scrollable(),
            MessageScrollerScrollable {
                start: true,
                end: false
            }
        );
        let v = state.visibility();
        assert_eq!(v.visible.end, 100_000);
        // Tops from the end: m99998 at 408, m99996 at 216, m99994 at -8, the
        // last user turn at or above the 64 px line.
        assert_eq!(v.current_anchor, Some(99_994));

        let before = state.engine.with(|e| e.owner_runs);
        assert!(before > 0);
        for _ in 0..4 {
            s.frame("resting thread").expect("frame");
        }
        assert_eq!(state.engine.with(|e| e.owner_runs), before);
        // Editing only metadata must change visibility even with identical geometry and keys.
        s.act("turn becomes a reply", || msgs.update(|rows| rows[99_994].user = false));
        s.settle().unwrap();
        assert_eq!(state.visibility().current_anchor, Some(99_992));
    }

    #[test]
    #[ignore = "instruction counters require a quiet machine and a single test thread"]
    fn steady_message_scroller_worklist() {
        use gui::testing::phase;
        use std::time::Duration;

        let mut samples = Vec::new();
        for rows in [1_000, 100_000] {
            let msgs = Signal::new(thread_of(rows));
            let (mut scene, state) = scenario(MessageScrollerProps::default(), msgs);
            scene.rest(Duration::from_secs(2)).unwrap();
            let before = state.engine.with(|e| e.owner_runs);
            assert!(before > 0);
            phase::arm().unwrap();
            for _ in 0..4 {
                scene.wait(Duration::from_nanos(16_666_667));
                scene.frame("steady thread").unwrap();
            }
            let spent = phase::take();
            let runs = state.engine.with(|e| e.owner_runs).saturating_sub(before);
            let visits = spent.marks_of("scroll_handle");
            let takes = spent.marks_of("take_handle");
            let plans = spent.marks_of("list_take");
            println!(
                "STEADY_LIST-MEASURE message_scroller_{rows}: owner_runs {runs} handle_visits {visits} list_steps {plans} plan_visits {takes}"
            );
            samples.push((runs, visits, plans, takes));
        }
        assert_eq!(samples, [(0, 0, 0, 0); 2]);
    }

    #[test]
    fn a_message_never_built_lands_exactly_at_its_edge() {
        let msgs = Signal::new(thread_of(100_000));
        let (mut s, state) = scenario(
            MessageScrollerProps {
                scroll_margin: 24.0,
                ..MessageScrollerProps::default()
            },
            msgs,
        );
        assert!(top_of(&s, "m50000").is_none());
        assert!(!s.read(|| state.list().is_measured(50_000)));
        s.act("jump", || {
            assert!(state.scroll_to_message(50_000, MessageScrollerScrollOptions::default()));
        });
        s.settle().unwrap();
        assert!(s.read(|| state.list().is_measured(50_000)));
        let top = assert_message_top(&s, "m50000", 24.0);
        // The gap below the one before it is not part of it: 32 px above it.
        assert_eq!(top_of(&s, "m49999"), Some(top - 32.0 - 120.0));
        assert_eq!(state.visibility().current_anchor, Some(50_000));
        s.settle().unwrap();
        assert_eq!(assert_message_top(&s, "m50000", 24.0), top);
        // To the bottom edge: the reply's own box, not its gap, ends 24 px above it.
        assert!(!s.read(|| state.list().is_measured(70_001)));
        s.act("jump to the end edge", || {
            state.scroll_to_message(
                70_001,
                MessageScrollerScrollOptions {
                    align: MessageScrollerScrollAlign::End,
                    scroll_margin: None,
                },
            );
        });
        s.settle().unwrap();
        assert!(s.read(|| state.list().is_measured(70_001)));
        assert_message_top(&s, "m70001", HEIGHT - 24.0 - 120.0);
        assert!(built(&s).len() < 40);
    }

    #[test]
    fn a_streaming_reply_is_followed_until_the_reader_scrolls_up() {
        let msgs = Signal::new(thread_of(30));
        let (mut s, state) = scenario(
            MessageScrollerProps {
                auto_scroll: true,
                ..MessageScrollerProps::default()
            },
            msgs,
        );
        assert_eq!(top_of(&s, "m29"), Some(HEIGHT - 120.0));
        // A reply comes in after the last and grows.
        s.act("reply", || {
            msgs.update(|m| {
                m.push(Msg {
                    id: "m30".to_owned(),
                    user: false,
                    height: 20.0,
                });
            });
        });
        s.settle().unwrap();
        for h in [60.0, 200.0, 420.0, 900.0] {
            s.act("stream", || msgs.update(|m| m.last_mut().unwrap().height = h));
            s.settle().unwrap();
            assert_eq!(top_of(&s, "m30"), Some(HEIGHT - h), "at {h}");
            assert!(!state.scrollable().end);
        }
        // The reader wheels up: the reply grows below without moving the view.
        s.hover(200.0, 300.0);
        s.wheel(-300.0);
        s.settle().unwrap();
        let before = top_of(&s, "m30").unwrap();
        s.act("stream", || msgs.update(|m| m.last_mut().unwrap().height = 1000.0));
        s.settle().unwrap();
        assert_eq!(top_of(&s, "m30"), Some(before));
        assert!(state.scrollable().end);
        // Back to the end: followed again.
        s.act("to the end", || {
            state.scroll_to_end();
        });
        s.settle().unwrap();
        s.act("stream", || msgs.update(|m| m.last_mut().unwrap().height = 1100.0));
        s.settle().unwrap();
        assert_eq!(top_of(&s, "m30"), Some(HEIGHT - 1100.0));
    }

    #[test]
    fn poc_append_after_return_to_tail() {
        for settle_before_append in [false, true] {
            let msgs = uniform_thread();
            let (mut scene, state) = scenario(MessageScrollerProps::default().auto_scroll(true), msgs);
            scene.hover(200.0, 300.0);
            scene.wheel(-400.0);
            scene.settle().unwrap();
            assert!(state.scrollable().end);
            let append = || {
                msgs.update(|rows| {
                    rows.extend((20..22).map(|i| Msg {
                        user: true,
                        height: 100.0,
                        ..msg(i)
                    }));
                })
            };
            scene.act("return to tail", || {
                assert!(state.scroll_to_end());
                if !settle_before_append {
                    append();
                }
            });
            scene.settle().unwrap();
            if settle_before_append {
                scene.act("append after placement", append);
                scene.settle().unwrap();
            }
            assert_eq!(top_of(&scene, "m21"), Some(500.0));
        }
    }

    fn uniform_thread() -> Signal<Vec<Msg>> {
        Signal::new(
            (0..20)
                .map(|i| Msg {
                    height: 100.0,
                    ..msg(i)
                })
                .collect(),
        )
    }

    #[test]
    fn class60_nearest_uses_the_jump_just_requested() {
        let (mut s, state) = scenario(MessageScrollerProps::default(), uniform_thread());
        assert_message_top(&s, "m19", HEIGHT - 100.0);
        s.act("jump and reveal before layout", || {
            assert!(state.scroll_to_start());
            assert!(state.scroll_to_message(
                19,
                MessageScrollerScrollOptions {
                    align: MessageScrollerScrollAlign::Nearest,
                    scroll_margin: None,
                }
            ));
        });
        s.settle().unwrap();
        assert_message_top(&s, "m19", HEIGHT - 100.0);
    }

    #[test]
    fn poc_disabling_follow_before_handoff() {
        let msgs = uniform_thread();
        let props = Signal::new(MessageScrollerProps::default().auto_scroll(true));
        let (mut scene, _) = scenario(props, msgs);
        scene.act("append anchored turn", || {
            msgs.update(|rows| {
                rows.extend([
                    msg(20),
                    Msg {
                        height: 30.0,
                        ..msg(21)
                    },
                ]);
            })
        });
        scene.settle().unwrap();
        assert_eq!(top_of(&scene, "m20"), Some(64.0));
        scene.act("disable follow", || props.update(|p| p.auto_scroll = false));
        scene.settle().unwrap();
        for height in [700.0, 900.0] {
            scene.act("reply grows", || msgs.update(|rows| rows[21].height = height));
            scene.settle().unwrap();
            assert_eq!(top_of(&scene, "m20"), Some(64.0));
        }
    }

    #[test]
    fn poc_rearm_within_edge_threshold() {
        for (threshold, expected) in [(8.0, 400.0), (3.0, 504.0)] {
            let msgs = uniform_thread();
            let props = MessageScrollerProps::default()
                .auto_scroll(true)
                .scroll_edge_threshold(threshold);
            let (mut scene, state) = scenario(props, msgs);
            scene.hover(200.0, 300.0);
            scene.wheel(-100.0);
            scene.settle().unwrap();
            scene.wheel(96.0);
            scene.settle().unwrap();
            assert_message_top(&scene, "m19", HEIGHT - 100.0 + 4.0);
            assert_eq!(state.list().is_at_end(), threshold >= 4.0);
            assert_eq!(state.scrollable().end, threshold < 4.0);
            scene.act("grow on return", || msgs.update(|rows| rows[19].height = 200.0));
            scene.settle().unwrap();
            assert_eq!(top_of(&scene, "m19"), Some(expected));
        }
    }

    #[test]
    fn class37_57_seeded_reader_and_button_share_the_follow_tolerance() {
        gui::testing::run_seeded(3, &[1122], |seed| {
            let mut rng = gui::testing::Rng::new(seed);
            let gap = 4.0 + f32::from(u16::try_from(rng.below(40)).unwrap());
            let msgs = uniform_thread();
            let props = Signal::new(
                MessageScrollerProps::default()
                    .auto_scroll(true)
                    .scroll_edge_threshold(gap),
            );
            let (mut scene, state) = scenario(props, msgs);
            scene.hover(200.0, 300.0);
            scene.wheel(-gap);
            scene.frame("stop on the boundary").unwrap();
            for within in [gap, gap - 1.0, gap + 1.0] {
                scene.act("change only the tolerance", || {
                    props.update(|p| p.scroll_edge_threshold = within)
                });
                scene.frame("same boxes").unwrap();
                assert_message_top(&scene, "m19", HEIGHT - 100.0 + gap);
                assert_eq!(state.list().is_at_end(), gap <= within);
                assert_eq!(state.scrollable().end, gap > within);
            }
            scene.act("grow the last reply", || msgs.update(|rows| rows[19].height = 200.0));
            scene.frame("the first frame follows").unwrap();
            assert_message_top(&scene, "m19", HEIGHT - 200.0);
        });
    }

    #[test]
    fn class59_a_growing_anchored_reply_hands_off_to_auto_scroll() {
        let msgs = Signal::new(thread_of(20));
        let (mut s, state) = scenario(
            MessageScrollerProps {
                auto_scroll: true,
                ..MessageScrollerProps::default()
            },
            msgs,
        );
        s.act("send one anchored turn", || {
            msgs.update(|m| {
                m.push(msg(20));
                m.push(Msg {
                    height: 30.0,
                    ..msg(21)
                });
            });
        });
        s.settle().unwrap();
        assert_eq!(top_of(&s, "m20"), Some(64.0));
        // The reply begins below the 64 px peek, 40 px message and 32 px gap.
        for height in [100.0, 300.0, 700.0, 900.0] {
            s.act("stream", || msgs.update(|m| m.last_mut().unwrap().height = height));
            s.settle().unwrap();
            assert_eq!(top_of(&s, "m21"), Some((HEIGHT - height).min(136.0)), "at {height}");
            assert!(!state.scrollable().end);
        }
    }

    #[test]
    fn a_new_anchored_turn_settles_with_a_peek_of_the_one_before() {
        let msgs = Signal::new(thread_of(20));
        let (mut s, state) = scenario(MessageScrollerProps::default(), msgs);
        s.act("send", || {
            msgs.update(|m| {
                m.push(msg(20));
                m.push(Msg {
                    height: 30.0,
                    ..msg(21)
                });
            });
        });
        s.settle().unwrap();
        // The turn's top at the peek line (64 px), held while its reply grows.
        assert_eq!(top_of(&s, "m20"), Some(64.0));
        assert_eq!(top_of(&s, "m19").map(|y| y + 120.0 + 32.0), Some(64.0));
        for h in [100.0, 300.0, 700.0] {
            s.act("stream", || msgs.update(|m| m.last_mut().unwrap().height = h));
            s.settle().unwrap();
            assert_eq!(top_of(&s, "m20"), Some(64.0), "at {h}");
        }
        assert_eq!(state.visibility().current_anchor, Some(20));
    }

    #[test]
    fn history_prepended_keeps_the_reader_on_the_same_message() {
        let all = thread_of(1_200);
        let msgs = Signal::new(all.get(1_000..).unwrap().to_vec());
        let (mut s, _) = scenario(MessageScrollerProps::default(), msgs);
        s.hover(200.0, 300.0);
        for _ in 0..5 {
            s.wheel(-170.0);
            s.settle().unwrap();
        }
        let (id, y) = at_top(&s, &all);
        s.act("history", || msgs.set(all.clone()));
        s.settle().unwrap();
        assert_eq!(top_of(&s, &id), Some(y), "{id}");
        s.settle().unwrap();
        assert_eq!(top_of(&s, &id), Some(y), "{id}");
        assert!(built(&s).len() < 40);
    }
}
