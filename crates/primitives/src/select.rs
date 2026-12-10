//! A select (reka's `Select`): a trigger showing what is chosen, opening a
//! list of options that floats against it (research §9, Select).
//!
//! The root ([`Select`]) keeps the value (one, `Option<T>`, or several,
//! `Vec<T>`: [`Choice`]) and whether the list is open, each its own or the
//! caller's ([`Bound`] over the part's `UseModel`). Its parts add the
//! behaviour to the look's nodes: [`Select::trigger_bound`], [`Select::content_bound`],
//! [`Select::viewport`], [`Select::option`], [`Select::scroll_button`], and
//! the free [`separator`]. The look reads
//! [`Select::is_open`], [`Select::is_empty`], [`Select::shown`],
//! [`Select::holds`], [`Select::is_highlighted`], [`Select::anchor`] and
//! [`Select::can_scroll`].
//!
//! Options are data, available even while the popup sleeps. The look lays
//! display rows on a window and builds each row when it comes into the window.
//! The data's [`Options::heading_of_row`] declares the groups.
//!
//! # Keys
//!
//! Trigger:
//!
//! | Key | What it does |
//! | --- | --- |
//! | Space, Enter, ArrowDown, ArrowUp | opens (unless disabled), the search reset; the anchor option is highlighted |
//! | a printable character, closed, one value | chooses the option the search reaches, without opening; disabled ones are skipped |
//! | Space while a search runs | a character of the search: neither opens nor chooses |
//!
//! Content (focus on the listbox): the list's table ([`crate::listbox`]) with
//! [`Keymap::LIST`](crate::keymap::Keymap::LIST) (stops at the ends; `wrap` makes it wrap), no select-all
//! and no Shift range (reka's Select has neither); Enter or Space chooses:
//! one value closes and focuses the trigger, several toggle and stay open;
//! Tab is consumed (focus does not leave the list); Escape closes (the
//! layer's) and focuses the trigger.
//!
//! # The anchor option
//!
//! What opening focuses, and what an item-aligned list lines up on the
//! trigger's value (`SelectContentImpl.vue:254-280`): one value, the chosen
//! option, or the first usable one when nothing is chosen or the chosen one
//! comes before it (disabled); several, the first chosen in display order,
//! else the first usable one. When the anchor cannot take focus (disabled),
//! the list itself takes it.
//!
//! # Pointer
//!
//! - A primary press without Control on the trigger opens the list at once
//!   ([`PRESS_SLOP`]). Released within 10 px of the press on both axes, it
//!   chooses nothing: the list just opened under the pointer. Dragged
//!   further and released on an option, it chooses it; released outside the
//!   list, it closes it (`SelectContentImpl.vue:151-199`).
//! - A touch opens the list as the tap ends, and an option is chosen only by
//!   a tap that started on it, so a finger scrolling the list never chooses
//!   (`gui::gesture`: a touch's click is a tap).
//! - The pointer over an option highlights it; over a disabled
//!   one, or leaving the highlighted one, the list takes focus back and
//!   nothing is highlighted.
//! - Resting on a scroll button scrolls the list one anchor option's height
//!   every [`SCROLL_EVERY`]; leaving it, or the list reaching its end that
//!   way (the button goes), stops it (`SelectScrollButtonImpl.vue`).
//!
//! # The two placeholder rules
//!
//! The trigger is "empty" by the value ([`Select::is_empty`]: nothing
//! chosen), but the value part shows its placeholder when no option has the
//! value ([`Select::shown`] gives `None`): a value no option has makes a
//! trigger that is not empty showing the placeholder (`SelectTrigger.vue:224`,
//! `SelectValue.vue:31-46`). Several values show their labels joined by
//! `", "`, in the order chosen.
//!
//! # Where this differs from reka, and why
//!
//! - The list is told to assistive technology as multi-select when it holds
//!   several (`aria-multiselectable`); reka's never is (research §4 item 14;
//!   ADR-0025, group 5: a difference to assistive technology, not to pixels,
//!   so not a `verdict/better.tsv` entry).
//! - Items may have any value, `''` included: no value is `None`.
//! - Closing plays no exit animation: the list is kept mounted, so it is
//!   hidden at once as kept-mounted content is ([`crate::presence`]; ADR-0025,
//!   "Group 5: third review fixes", item 3).

use gui::engine::{WorldCell, WorldRefCell};
use gui::hash::Map;
use std::rc::Rc;
use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::events::{DragEvent, DragPhase, KeyEvent, NamedKey};
use gui::list::{ListRow, ListRows, ListState, RowLayout};
use gui::prelude::*;
use gui::{
    AutoFocus, Computed, Direction, Dismiss, DismissPolicy, DismissReason, Div, FocusHandle, FocusScope, Layer,
    Placement, SideAlign, Signal,
};

use crate::availability::Availability;
use crate::collection::Items;
use crate::direction::ReadDirection;
use crate::keymap::Wrap;
use crate::listbox::{Bound, Choice, ListConfig, ListCore, ListFocus, ListKey, Options, Pick, Source};
use crate::popper::Popper;
use crate::relation::{Linked, Points};
use crate::selection::SelectionBehavior;

/// How far the pointer may move from its press on the trigger and still
/// choose nothing when released (`SelectContentImpl.vue:166-180`, research
/// §2.3), on each axis.
pub const PRESS_SLOP: f32 = 10.0;

/// How often a scroll button scrolls while the pointer rests on it
/// (`SelectScrollButtonImpl.vue:32-47`).
pub const SCROLL_EVERY: Duration = Duration::from_millis(50);

/// An option as the trigger and the look know it: value, label, whether it
/// can be used.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Known<T> {
    /// Value written to the model when this option is selected.
    pub value: T,
    /// Display text available even while the option is unmounted.
    pub label: Rc<str>,
    /// Determines whether this option can be chosen.
    pub availability: Availability,
}

impl<T> Known<T> {
    /// Creates the known from its required fields.
    #[must_use]
    pub fn new(value: T, label: Rc<str>) -> Self {
        Self {
            value,
            label,
            availability: Availability::Enabled,
        }
    }
    setters!(
        value: T,
        label: Rc<str>,
        availability: Availability,
    );
}

/// The press on the trigger that opened the list, while it is held.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    x: f32,
    y: f32,
    /// Moved beyond [`PRESS_SLOP`] on some axis since.
    moved: bool,
}

/// What a select keeps beside its value and open state. Its cells are the
/// world's that made the select: a check writes none of a live one's
/// (ADR-0034, S7).
struct Parts {
    list_box: WorldCell<Option<gui::Placed>>,
    viewport_box: WorldCell<Option<gui::Placed>>,
    scroll_up_box: WorldCell<Option<gui::Placed>>,
    scroll_down_box: WorldCell<Option<gui::Placed>>,
    rows: WorldRefCell<Vec<RowLayout>>,
    pending_reveal: WorldCell<bool>,
    stepping: WorldCell<Option<TimerId>>,
    by_keyboard: WorldCell<bool>,
}

#[derive(Clone)]
struct Window<T> {
    state: ListState,
    source: Computed<OptionsSnapshot<T>>,
    first_focusable: Computed<Option<usize>>,
    aligned: bool,
    estimate: f32,
}

struct IndexedOptions<T> {
    source: Rc<dyn Options<T>>,
    positions: Map<T, usize>,
}

impl<T> Drop for IndexedOptions<T> {
    fn drop(&mut self) {
        if std::mem::needs_drop::<T>() {
            let mut keys: Vec<_> = self.positions.drain().collect();
            keys.sort_unstable_by_key(|(_, index)| *index);
            for (key, _) in keys {
                drop(key);
            }
        }
    }
}

#[cfg(test)]
#[test]
fn audit_r2_select_options_release_keys_in_position_order() {
    use std::cell::Cell;
    #[derive(Clone)]
    struct Key(u8, Rc<Cell<Vec<u8>>>);
    impl PartialEq for Key {
        fn eq(&self, other: &Self) -> bool {
            self.0 == other.0
        }
    }
    impl Eq for Key {}
    impl std::hash::Hash for Key {
        fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
            std::hash::Hash::hash(&self.0, h);
        }
    }
    impl Drop for Key {
        fn drop(&mut self) {
            let mut log = self.1.take();
            log.push(self.0);
            self.1.set(log);
        }
    }
    for seed in [0x51ed, 0xd280_0000_ffff] {
        gui::testing::with_hash_seed(seed, || {
            let log = Rc::default();
            let order: Vec<_> = (0..16_u8).map(|id| id.rotate_left(3)).collect();
            let options = IndexedOptions {
                source: Rc::new(Vec::<Known<Key>>::new()),
                positions: order
                    .iter()
                    .copied()
                    .enumerate()
                    .map(|(index, id)| (Key(id, Rc::clone(&log)), index))
                    .collect(),
            };
            drop(options);
            assert_eq!(log.take(), order);
        });
    }
}

impl<T> Items for IndexedOptions<T> {
    fn len(&self) -> usize {
        self.source.len()
    }

    fn is_empty(&self) -> bool {
        self.source.is_empty()
    }

    fn availability(&self, index: usize) -> Availability {
        self.source.availability(index)
    }

    fn label(&self, index: usize) -> std::borrow::Cow<'_, str> {
        self.source.label(index)
    }

    fn focusable(&self, index: usize) -> bool {
        self.source.focusable(index)
    }
}

impl<T: Eq + std::hash::Hash> Options<T> for IndexedOptions<T> {
    fn value(&self, index: usize) -> Option<T> {
        self.source.value(index)
    }

    fn focus(&self, index: usize) -> Option<FocusHandle> {
        self.source.focus(index)
    }

    fn position(&self, value: &T) -> Option<usize> {
        self.positions.get(value).copied()
    }

    fn row_count(&self) -> usize {
        self.source.row_count()
    }

    fn row_of_item(&self, index: usize) -> Option<usize> {
        self.source.row_of_item(index)
    }

    fn item_at_row(&self, row: usize) -> Option<usize> {
        self.source.item_at_row(row)
    }

    fn heading_of_row(&self, row: usize) -> Option<usize> {
        self.source.heading_of_row(row)
    }
}

#[derive(Clone)]
struct OptionsSnapshot<T>(Rc<IndexedOptions<T>>);

impl<T> PartialEq for OptionsSnapshot<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A select: made once in its root's setup, `Copy`.
pub struct Select<T: 'static, M: Choice<T>> {
    value_part: gui::NodeRef,
    alignment: gui::Keyed<T, gui::NodeRef>,
    /// The value and its current alignment part, resolved when the layer opens.
    alignment_target: Signal<Option<(T, gui::NodeRef)>>,
    option_nodes: gui::Keyed<T, gui::NodeRef>,
    window: gui::Holder<Window<T>>,
    value: Bound<M>,
    open: Bound<bool>,
    availability: Signal<Availability>,
    required: Signal<bool>,
    list: ListCore<T>,
    press: Signal<Option<Press>>,
    /// The scroll buttons changed: a render of the content reads it.
    buttons: Signal<(bool, bool)>,
    parts: Signal<Rc<Parts>>,
    trigger: FocusHandle,
    content: FocusHandle,
    linked: Linked,
    direction: ReadDirection,
    /// What a form sends while nothing is chosen (reka's `BubbleSelect`
    /// fallback, `''` by default).
    fallback: Signal<String>,
    /// The scope it was made in: what an option's leaving queues work for.
    owner: Option<gui::Owner>,
}

impl<T: 'static, M: Choice<T>> Clone for Select<T, M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static, M: Choice<T>> Copy for Select<T, M> {}

impl<T: 'static, M: Choice<T>> PartialEq for Select<T, M> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value && self.open == other.open
    }
}

impl<T: 'static, M: Choice<T>> std::fmt::Debug for Select<T, M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Select").finish_non_exhaustive()
    }
}

impl<T: Clone + Eq + std::hash::Hash + 'static, M: Choice<T>> ListRows for Select<T, M> {
    fn row_count(&self) -> u64 {
        self.options()
            .and_then(|o| u64::try_from(o.row_count()).ok())
            .unwrap_or(0)
    }

    fn item_count(&self) -> usize {
        self.options().map_or(0, |o| o.len())
    }

    fn item_position(&self, index: usize) -> Option<usize> {
        self.options()?.item_at_row(index)?.checked_add(1)
    }

    fn group_heading(&self, row: u64) -> Option<u64> {
        let heading = self.options()?.heading_of_row(usize::try_from(row).ok()?)?;
        u64::try_from(heading).ok()
    }
}

impl<T: Clone + Eq + std::hash::Hash + 'static, M: Choice<T>> Select<T, M> {
    /// A select holding `value` and opening as `open` says, navigating in
    /// `direction`; made in its root's setup (its watchers live in that
    /// scope).
    #[must_use]
    #[track_caller]
    pub fn new(value: Bound<M>, open: Bound<bool>, direction: impl Into<ReadDirection>) -> Self {
        // One value replaces: choosing the chosen option keeps it
        // (`SelectRoot.vue` assigns `modelValue = value`); several toggle.
        let behavior = if M::MULTIPLE {
            SelectionBehavior::Toggle
        } else {
            SelectionBehavior::Replace
        };
        let direction = direction.into();
        let config = ListConfig::LISTBOX
            .direction(direction)
            .focus(ListFocus::Content)
            .behavior(behavior)
            .select_all(false);
        let select = Self {
            value_part: gui::NodeRef::new(),
            alignment: gui::Keyed::new(),
            alignment_target: Signal::new(None),
            option_nodes: gui::Keyed::new(),
            window: gui::Holder::new(),
            value,
            open,
            availability: Signal::new(Availability::Enabled),
            required: Signal::new(false),
            list: ListCore::new(config),
            press: Signal::new(None),
            buttons: Signal::new((false, false)),
            parts: Signal::new(Rc::new(Parts {
                list_box: WorldCell::new("a select's list box", None),
                viewport_box: WorldCell::new("a select's viewport", None),
                scroll_up_box: WorldCell::new("a select's up button", None),
                scroll_down_box: WorldCell::new("a select's down button", None),
                rows: WorldRefCell::new("a select's visible rows", Vec::new()),
                pending_reveal: WorldCell::new("a select's pending keyboard reveal", false),
                stepping: WorldCell::new("a select's scroll step timer", None),
                by_keyboard: WorldCell::new("whether a select opens from the keyboard", false),
            })),
            trigger: FocusHandle::new(),
            content: FocusHandle::new(),
            linked: Linked::new(Points::Controls),
            direction,
            fallback: Signal::new(String::new()),
            owner: gui::Owner::current(),
        };
        // An externally controlled opening enters the list the same way as a key.
        gui::watch(
            move || open.get(),
            move |open, _| {
                if !select.parts.is_alive() {
                    return;
                }
                if *open {
                    select.opened();
                } else {
                    select.stop_scrolling();
                    select.press.set(None);
                    select.parts().pending_reveal.set(false);
                    select.list.typeahead().reset();
                }
            },
        );
        select
    }

    /// Attach the data and its window in the popup's setup.
    pub fn set_options(self, state: ListState, source: Source<T>, aligned: bool, estimate: f32) {
        let options = Rc::clone(&source);
        let first_focusable = Computed::new(move || {
            let options = options();
            (0..options.len()).find(|&i| options.focusable(i))
        });
        let source = Computed::new(move || {
            let source = source();
            let mut positions = Map::with_capacity_and_hasher(source.len(), Default::default());
            for index in 0..source.len() {
                if let Some(value) = source.value(index) {
                    positions.entry(value).or_insert(index);
                }
            }
            OptionsSnapshot(Rc::new(IndexedOptions { source, positions }))
        });
        self.window.hold(Window {
            state,
            source,
            first_focusable,
            aligned,
            estimate,
        });
        state.active_from(move || {
            let options = self.options()?;
            let at = self.list.index_tracked(&*options).or_else(|| {
                if aligned && self.is_open() {
                    self.alignment_target
                        .with(|target| options.position(&target.as_ref()?.0))
                } else {
                    None
                }
            })?;
            display_row(&*options, at)
        });
        state.on_layout(move |layout| self.laid_out(state, layout, aligned));
        gui::watch(
            move || {
                // Keep the anchor lookup current while the popup sleeps.
                first_focusable.get();
                let o = self.options()?;
                let i = self.list.index_tracked(&*o)?;
                o.focusable(i).then_some(i)
            },
            move |now, _| {
                if now.is_none() {
                    self.list.clear();
                }
            },
        );
        self.later(move || {
            if self.open.get_untracked() {
                self.opened();
            } else if aligned && let Some(row) = self.anchor_row() {
                // Prepare the dormant window around its initial choice after the list's first layout.
                state.scroll_to_row_centred(row);
            }
        });
    }

    fn opened(self) {
        self.list.typeahead().reset();
        let by_keyboard = self.parts().by_keyboard.replace(false);
        let opts = gui::untracked(|| self.options());
        let aligned = self.window.with_untracked(|w| w.filter(|w| w.aligned).map(|w| w.state));
        if let Some(o) = opts.as_deref() {
            let anchor = anchor_of(o, &self.value.get_untracked(), self.first_focusable());
            if let Some(i) = anchor.filter(|&i| o.focusable(i)) {
                self.list.highlight(o, i, by_keyboard);
            } else {
                self.list.clear();
            }
            if let Some(state) = aligned {
                let target = anchor.and_then(|i| o.value(i)).map(|value| {
                    let part = self.alignment.get(&value, gui::NodeRef::new);
                    (value, part)
                });
                self.alignment_target.set(target);
                if let Some(row) = anchor.and_then(|i| display_row(o, i)) {
                    state.scroll_to_row_centred(row);
                }
            }
        }
        self.later(move || {
            if self.is_open() {
                gui::focus::set_focus(Some(self.content.id()), by_keyboard);
                if aligned.is_none() {
                    self.reveal(false);
                }
            }
        });
    }

    fn laid_out(self, state: ListState, layout: &gui::list::ListLayout, aligned: bool) -> bool {
        let shows = (
            layout.top > 0.5,
            layout.top + f64::from(layout.viewport) < layout.extent - 0.5,
        );
        let parts = self.parts();
        parts.rows.with_mut(|rows| rows.clone_from(&layout.rows));
        let changed = (!aligned || self.open.get_untracked()) && self.buttons.get_untracked() != shows;
        if changed {
            self.buttons.set(shows);
            return true;
        }
        // An in-flow button can change the viewport height during the jump.
        // Check the keyboard target once after the buttons and row heights settle.
        parts.pending_reveal.take()
            && self
                .highlighted_row()
                .is_some_and(|row| self.reveal_row(state, row, layout.top, layout.viewport))
    }

    /// Whether it can be used (its `disabled`; a field's).
    pub fn set_availability(self, availability: Availability) {
        self.availability.set(availability);
    }

    /// Whether a form needs it filled (its `required`; a field's).
    pub fn set_required(self, required: bool) {
        self.required.set(required);
    }

    /// Ask `f` before each choice, by the pointer, the keys or typeahead on
    /// a closed trigger; [`Pick::Refuse`] leaves the value as it is and the
    /// list as it is (`SelectItem.vue:84-89,97-108`).
    pub fn on_pick(self, f: impl Into<gui::Callback<T, Pick>>) {
        self.list.on_pick(f.into());
    }

    /// What a form sends while nothing is chosen (`''` by default).
    pub fn set_fallback(self, fallback: impl Into<String>) {
        self.fallback.set(fallback.into());
    }

    /// The direction it reads in: what an item-aligned list lines up by.
    #[must_use]
    pub fn direction(self) -> Direction {
        self.direction.get()
    }

    /// How tall an item-aligned list is at least: five anchor options
    /// (`SelectItemAlignedPosition.vue:120-123`); the engine takes the
    /// list's own height when it is less.
    #[must_use]
    pub fn aligned_min_height(self) -> f32 {
        self.step_height() * 5.0
    }

    /// Navigate wrapping at the ends or not (reka's `loop`).
    pub fn set_wrap(self, wrap: Wrap) {
        self.list.set_config(self.list.config().wrap(wrap));
    }

    fn parts(self) -> Rc<Parts> {
        self.parts.with_untracked(Rc::clone)
    }

    fn state(self) -> Option<ListState> {
        self.window.with(|w| w.map(|w| w.state))
    }

    /// What the select keeps beside its value, watched (tests: it goes
    /// with the select's scope).
    #[doc(hidden)]
    #[must_use]
    #[cfg(any(test, feature = "testing"))]
    pub fn parts_held(self) -> std::rc::Weak<dyn std::any::Any> {
        let parts: Rc<dyn std::any::Any> = self.parts();
        Rc::downgrade(&parts)
    }

    /// The value (tracked).
    #[must_use]
    pub fn value(self) -> M {
        self.value.get()
    }

    /// Whether the list is open (tracked).
    #[must_use]
    pub fn is_open(self) -> bool {
        self.open.get()
    }

    /// Whether it can be used (tracked).
    #[must_use]
    pub fn availability(self) -> Availability {
        self.availability.get()
    }

    /// Whether nothing is chosen (tracked): the trigger's placeholder state.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.value.get().is_empty()
    }

    /// Whether `value` is chosen (tracked): an option's indicator.
    #[must_use]
    pub fn holds(self, value: &T) -> bool {
        self.value.get().holds(value)
    }

    /// Whether the option valued `value` is highlighted, which is to say
    /// focused (tracked).
    #[must_use]
    pub fn is_highlighted(self, value: &T) -> bool {
        self.list.is_highlighted(value)
    }

    /// The typeahead search (tracked).
    #[must_use]
    pub fn search(self) -> String {
        self.list.typeahead().search()
    }

    /// What the value part shows (tracked): the labels of the chosen
    /// options in the order chosen, joined by `", "`; `None` (the
    /// placeholder) when no option has the value.
    #[must_use]
    pub fn shown(self) -> Option<String> {
        let value = self.value.get();
        let options = self.options()?;
        let labels: Vec<_> = value
            .values()
            .iter()
            .filter_map(|v| options.position(v).map(|i| options.label(i)))
            .collect();
        (!labels.is_empty()).then(|| labels.join(", "))
    }

    /// The anchor option's value, even when its row is outside the viewport.
    #[must_use]
    pub fn anchor(self) -> Option<T> {
        let options = self.options()?;
        options.value(anchor_of(&*options, &self.value.get(), self.first_focusable())?)
    }

    fn anchor_row(self) -> Option<u64> {
        let options = self.options()?;
        let at = self
            .alignment_target
            .with(|target| options.position(&target.as_ref()?.0))
            .or_else(|| anchor_of(&*options, &self.value.get(), self.first_focusable()));
        display_row(&*options, at?)
    }

    fn first_focusable(self) -> Option<usize> {
        let first = self.window.with(|window| window.map(|w| w.first_focusable))?;
        first.get()
    }

    /// The options' data, available while closed.
    #[must_use]
    pub fn options(self) -> Option<Rc<dyn Options<T>>> {
        let source = self.window.with(|window| window.map(|w| w.source))?;
        Some(source.get().0)
    }

    /// The focus that stays on the listbox as the highlight moves.
    #[must_use]
    pub fn content_focus(self) -> FocusHandle {
        self.content
    }

    /// Whether the list can scroll up and down now (tracked): which scroll
    /// buttons show.
    #[must_use]
    pub fn can_scroll(self) -> (bool, bool) {
        self.buttons.get()
    }

    /// The trigger's focus.
    #[must_use]
    pub fn trigger_focus(self) -> FocusHandle {
        self.trigger
    }

    /// Open the list, shown as from the keyboard when `by_keyboard`: what
    /// any opening does follows: the search reset, the list at its top, the
    /// anchor option focused once the list is laid out open. An open list
    /// stays as it is: where it scrolled, what is focused.
    pub fn open(self, by_keyboard: bool) {
        if !self.availability.get_untracked().actionable() || self.open.get_untracked() {
            return;
        }
        let parts = self.parts();
        parts.by_keyboard.set(by_keyboard);
        self.open.set(true);
        if !self.open.get_untracked() {
            // A caller that keeps `open` as a value opens it as it renders
            // again, this turn, when opening reads the opener's modality;
            // one that keeps it closed leaves no word for a later opening.
            let select = self;
            self.later(move || {
                if select.parts.is_alive() {
                    select.parts().by_keyboard.set(false);
                }
            });
        }
    }

    /// Close the list; `refocus` gives focus to the trigger (Escape, a
    /// choice), shown as from the keyboard when `by_keyboard`.
    pub fn close(self, refocus: bool, by_keyboard: bool) {
        self.open.set(false);
        if refocus {
            gui::focus::set_focus(Some(self.trigger.id()), by_keyboard);
        }
    }

    fn focus_inside(self) -> bool {
        gui::untracked(gui::focus::focused).is_none_or(|f| f == self.content.id())
    }

    /// Run `f` after the next layout as the select's work: queued for the
    /// scope it was made in, whoever asks (an option leaving, a caller's
    /// code outside any part), and never once that scope is gone.
    fn later(self, f: impl FnOnce() + 'static) {
        match self.owner {
            Some(owner) => owner.after_layout(f),
            None => gui::after_layout(f),
        }
    }

    fn pick(self, options: &dyn Options<T>, index: usize, by_keyboard: bool) -> ListKey {
        let was_open = self.open.get_untracked();
        let Some(value) = self.list.pickable(options, index) else {
            return ListKey::Refused;
        };
        // The callback can replace the source, disable an option, or dispose this select.
        if !self.parts.is_alive() || self.open.get_untracked() != was_open {
            return ListKey::Refused;
        }
        let Some(current) = gui::untracked(|| self.options()) else {
            return ListKey::Refused;
        };
        let current_index = if current.value(index).as_ref() == Some(&value) {
            Some(index)
        } else {
            current.position(&value)
        };
        if !self.availability.get_untracked().actionable()
            || !current_index.is_some_and(|i| current.availability(i).actionable())
        {
            return ListKey::Refused;
        }
        if was_open && !M::MULTIPLE {
            self.close(true, by_keyboard);
        }
        if self.parts.is_alive() {
            self.value.update(|m| m.choose(&value, self.list.config().behavior));
        }
        ListKey::Chose(index)
    }

    fn reveal(self, keyboard: bool) {
        let (Some(state), Some(row)) = (self.state(), self.highlighted_row()) else {
            return;
        };
        let moved = self.reveal_row(state, row, state.view_top(), state.viewport_height());
        if keyboard {
            self.parts().pending_reveal.set(moved);
        }
    }

    fn highlighted_row(self) -> Option<u64> {
        let options = self.options()?;
        display_row(&*options, self.list.index_in(&*options)?)
    }

    fn reveal_row(self, state: ListState, row: u64, view: f64, viewport: f32) -> bool {
        if row >= state.len() {
            return false;
        }
        let (up, down) = self.scroll_insets();
        let top = state.offset_of(row);
        let next = row.saturating_add(1);
        let bottom = state.offset_of(next);
        if top < view + f64::from(up) || bottom - top > f64::from(viewport - up - down) {
            state.scroll_to(gui::list::Anchor::default().row(row).offset(-up));
        } else if bottom > view + f64::from(viewport - down) {
            if next == state.len() {
                state.scroll_to_row(row);
            } else {
                // The next row's top is this row's bottom, even as its height is measured.
                state.scroll_to(gui::list::Anchor::default().row(next).offset(down - viewport));
            }
        } else {
            return false;
        }
        true
    }

    fn scroll_insets(self) -> (f32, f32) {
        let parts = self.parts();
        let Some(viewport) = parts.viewport_box.get().map(|p| p.bounds) else {
            return (0.0, 0.0);
        };
        let (up, down) = self.buttons.get_untracked();
        let top = if up && let Some(button) = parts.scroll_up_box.get().map(|p| p.bounds) {
            (button.bottom() - viewport.y).clamp(0.0, viewport.height)
        } else {
            0.0
        };
        let bottom = if down && let Some(button) = parts.scroll_down_box.get().map(|p| p.bounds) {
            (viewport.bottom() - button.y).clamp(0.0, viewport.height)
        } else {
            0.0
        };
        (top, bottom)
    }

    /// The trigger's keys.
    fn trigger_key(self, ev: &KeyEvent) -> bool {
        let typeahead = self.list.typeahead();
        let searching = typeahead.is_searching();
        if let Some(typed) = typeahead.typed(ev) {
            let typed = typed.to_owned();
            if self.open.get_untracked() {
                if let Some(o) = self.options() {
                    let current = self.list.index_in(&*o);
                    if let Some(i) = typeahead.find(&typed, &*o, current) {
                        self.list.highlight(&*o, i, true);
                        self.reveal(true);
                    }
                }
            } else if !M::MULTIPLE {
                self.choose_typed(&typed);
            } else {
                typeahead.push(&typed);
            }
            if searching || !ev.is(NamedKey::Space) {
                return true;
            }
        }
        let opens = crate::keymap::activates(ev) || ev.is(NamedKey::ArrowDown) || ev.is(NamedKey::ArrowUp);
        if opens && !self.open.get_untracked() {
            self.open(true);
            return true;
        }
        false
    }

    /// Closed: choose the option the search reaches from the chosen one.
    fn choose_typed(self, typed: &str) {
        let Some(o) = self.options() else { return };
        let value = self.value.get_untracked();
        let current = chosen_index(&*o, &value);
        if let Some(i) = self.list.typeahead().find(typed, &*o, current) {
            self.pick(&*o, i, true);
        }
    }

    /// The trigger's press dragged: released far enough on an option, it
    /// chooses it; outside the list, it closes it.
    fn drag(self, ev: &DragEvent) {
        let Some(mut press) = self.press.get_untracked() else {
            return;
        };
        let far = (ev.x - press.x).abs() > PRESS_SLOP || (ev.y - press.y).abs() > PRESS_SLOP;
        if far && !press.moved {
            press.moved = true;
            self.press.set(Some(press));
        }
        if !ev.phase.is_last() {
            return;
        }
        self.press.set(None);
        // Cancelled (the trigger was disabled mid-press): nothing is chosen.
        if ev.phase == DragPhase::Cancel {
            return;
        }
        if !press.moved || !self.open.get_untracked() {
            return;
        }
        let parts = self.parts();
        // The pointer is a window point, so the list's boxes are tested in
        // the shape they are painted as, and the row is read off the point
        // in the viewport's own space (a scaled, flipped or turned list, as
        // it zooms in, included).
        let at = ev.window_position;
        if let Some(viewport) = parts.viewport_box.get().filter(|p| p.contains_window(at))
            && let Some(o) = self.options()
        {
            let (up, down) = self.buttons.get_untracked();
            let hit = |b: Option<gui::Placed>| b.is_some_and(|b| b.contains_window(at));
            if (up && hit(parts.scroll_up_box.get())) || (down && hit(parts.scroll_down_box.get())) {
                return;
            }
            let Some([_, local]) = viewport.window_to_local(at) else {
                return;
            };
            let y = local - viewport.bounds.y;
            let row = parts
                .rows
                .with(|rows| rows.iter().find(|r| r.top <= y && y < r.top + r.height).map(|r| r.row));
            if let Some(i) = row.and_then(|r| item_at(&*o, r)) {
                self.pick(&*o, i, false);
            }
        } else if !parts.list_box.get().is_some_and(|b| b.contains_window(at)) {
            self.close(true, false);
        }
    }

    fn content_key(self, ev: &KeyEvent) -> bool {
        if ev.is(NamedKey::Tab) {
            return true;
        }
        let Some(o) = self.options() else { return false };
        let key = self.list.key_with::<M, _>(ev, &*o, None, |i| self.pick(&*o, i, true));
        if matches!(key, ListKey::Highlighted(_)) {
            self.reveal(true);
        }
        key.consumed()
    }

    /// Record the window's viewport for drag hit testing.
    #[must_use]
    pub fn viewport(self, d: Div) -> Div {
        let parts = self.parts();
        d.role(gui::Role::GenericContainer)
            .on_measured(move |b| parts.viewport_box.set(Some(*b)))
    }

    /// `d` as a scroll button (`up` or down): hidden from assistive
    /// technology; while the pointer rests on it the list scrolls one
    /// anchor option's height every [`SCROLL_EVERY`], and nothing is
    /// highlighted.
    #[must_use]
    pub fn scroll_button(self, d: Div, up: bool) -> Div {
        let parts = self.parts();
        d.aria_hidden(true)
            .on_measured(move |bounds| {
                let button = if up {
                    &parts.scroll_up_box
                } else {
                    &parts.scroll_down_box
                };
                button.set(Some(*bounds));
            })
            .on_hover(move |inside| {
                if inside {
                    self.list.clear();
                    self.step(up);
                } else {
                    self.stop_scrolling();
                }
            })
    }

    /// The anchor option's height, the step a scroll button scrolls by.
    fn step_height(self) -> f32 {
        let anchor = self.anchor_row();
        self.window.with(|w| {
            w.map_or(0.0, |w| {
                anchor
                    .filter(|&row| w.state.is_measured(row))
                    .map_or(w.estimate, |row| w.state.row_height(row))
            })
        })
    }

    fn step(self, up: bool) {
        self.stop_scrolling();
        if !self.open.get_untracked() {
            return;
        }
        let dy = if up { -self.step_height() } else { self.step_height() };
        let Some(state) = self.state() else { return };
        let room = state.extent() - f64::from(state.viewport_height());
        if room > 0.0 {
            state.scroll_to_fraction((state.view_top() + f64::from(dy)) / room);
        }
        // The select owns the step, not whatever runs this (a hover
        // handler's render scope, which may run again): closing, leaving
        // the button, the button going (the list cannot scroll its way any
        // further) or unmounting stops it (`SelectScrollButtonImpl.vue`
        // clears its timer as the button unmounts).
        let timer = gui::detached(|| {
            clock::after(SCROLL_EVERY, move || {
                if !self.parts.is_alive() {
                    return;
                }
                let (shows_up, shows_down) = self.buttons.get_untracked();
                if if up { shows_up } else { shows_down } {
                    self.step(up);
                } else {
                    self.parts().stepping.set(None);
                }
            })
        });
        self.parts().stepping.set(Some(timer));
    }

    fn stop_scrolling(self) {
        if !self.parts.is_alive() {
            return;
        }
        if let Some(t) = self.parts().stepping.take() {
            clock::cancel(t);
        }
    }

    /// `d` as the trigger: expanded, its
    /// value, its availability and its relation to the list are bindings,
    /// and its handlers are always there, asking its availability as they
    /// run.
    #[must_use]
    pub fn trigger_bound(self, d: Div) -> Div {
        let actionable = move || gui::untracked(|| self.availability.get()).actionable();
        self.linked
            .trigger(d, move || self.open.get())
            .disabled(move || self.availability.get() == Availability::Disabled)
            .unavailable(move || self.availability.get() == Availability::Unavailable)
            .role(gui::Role::ComboBox)
            .aria_expanded(move || self.open.get())
            .aria_required(move || self.required.get())
            .aria_value(move || self.shown().unwrap_or_default())
            .track_focus(self.trigger)
            .on_key_down(move |ev| actionable() && self.trigger_key(ev))
            .on_mouse_down(move |ev| {
                if !actionable() || ev.modifiers.control || self.open.get_untracked() {
                    return;
                }
                self.press.set(Some(Press {
                    x: ev.x,
                    y: ev.y,
                    moved: false,
                }));
                self.open(false);
            })
            .on_drag(move |ev| {
                if actionable() {
                    self.drag(ev);
                }
            })
            .on_click(move |_| {
                if !actionable() {
                    return;
                }
                if self.press.get_untracked().is_some() {
                    self.press.set(None);
                    return;
                }
                if !self.open.get_untracked() {
                    self.open(false);
                }
            })
    }

    /// A held modal listbox. Its root sleeps while the popup is closed.
    #[must_use]
    pub fn content_bound(self, d: Div, positioning: impl Fn() -> gui::Positioning + 'static) -> gui::Deferred {
        let layer = Layer::new()
            .modal(true)
            .dismiss(DismissPolicy::DEFAULT.focus_outside(false))
            .focus_scope(FocusScope::new().trapped(true).auto_focus(AutoFocus::Keep))
            .on_dismiss(move |reason| {
                let refocus = self.focus_inside();
                self.close(refocus, matches!(reason, DismissReason::Escape));
                Dismiss::Close
            });
        let parts = self.parts();
        let root = self
            .linked
            .content(d, false)
            .role(gui::Role::ListBox)
            .aria_multiselectable(M::MULTIPLE)
            .track_focus(self.content)
            .virtual_listbox_state(move || {
                let Some(options) = self.options() else {
                    return (0, None);
                };
                let active = self
                    .list
                    .index_tracked(&*options)
                    .and_then(|index| options.value(index))
                    .map(|value| self.option_nodes.get(&value, gui::NodeRef::new));
                (options.len(), active)
            })
            .tab_stop(false)
            .dormant(move || !self.open.get())
            .layer(layer)
            .on_measured(move |b| parts.list_box.set(Some(*b)))
            .on_key_down(move |ev| self.content_key(ev));
        gui::deferred_at(positioning, root)
    }

    /// One built row of the window. Events translate its live display row
    /// to an option index, so splicing data does not stale its handlers.
    #[must_use]
    pub fn option(self, d: Div, row: ListRow, value: T) -> Div {
        let node = self.option_nodes.hold(&value, gui::NodeRef::new);
        let availability = move || {
            let root = self.availability.get();
            if root != Availability::Enabled {
                return root;
            }
            self.options()
                .and_then(|o| item_at(&*o, row.index()).map(|i| o.availability(i)))
                .unwrap_or(Availability::Disabled)
        };
        let hovered = value.clone();
        d.role(gui::Role::ListBoxOption)
            .node_ref(node)
            .disabled(move || availability() == Availability::Disabled)
            .unavailable(move || availability() == Availability::Unavailable)
            .aria_selected(move || self.holds(&value))
            .on_hover(move |inside| {
                if let Some(o) = self.options()
                    && let Some(i) = item_at(&*o, row.index_untracked())
                    && inside
                    && availability().focusable()
                {
                    self.list.highlight(&*o, i, false);
                } else if inside || self.list.is_highlighted_untracked(&hovered) {
                    self.list.clear();
                }
            })
            .on_click(move |_| {
                if availability().actionable()
                    && let Some(o) = self.options()
                    && let Some(i) = item_at(&*o, row.index_untracked())
                {
                    self.pick(&*o, i, false);
                }
            })
    }

    /// The trigger value's alignment target for this select.
    pub fn value_part(self) -> gui::NodeRef {
        self.value_part
    }

    /// Name an item-aligned row's text while the row is built.
    pub fn alignment_part(self, value: &T) -> gui::NodeRef {
        self.alignment.hold(value, gui::NodeRef::new)
    }

    /// Place the held popup, lining up the measured anchor text in item-aligned mode.
    pub fn positioning(self, aligned: bool, popper: gui::Positioning) -> impl Fn() -> gui::Positioning + 'static {
        move || {
            if !aligned {
                return popper;
            }
            let Some(part) = self
                .alignment_target
                .with(|target| target.as_ref().map(|(_, part)| *part))
            else {
                return popper;
            };
            crate::popper::over(part, self.value_part, self.direction(), self.aligned_min_height())
        }
    }
}

/// `d` as a separator between options: decorative, hidden from assistive
/// technology (`SelectSeparator.vue:14-19`), and the pointer passes through
/// it.
#[must_use]
pub fn separator(d: Div) -> Div {
    d.aria_hidden(true).pass_through()
}

/// Where a select's list opens in popper mode: below, at the start, as wide
/// as the trigger at least and no taller than the room below
/// (`SelectPopperPosition.vue:12-15`). `.arrow(Some(ARROW))` gives it reka's arrow
/// ([`Select::arrow`]).
pub const POPPER: Popper = Popper::DEFAULT
    .align(SideAlign::Start)
    .match_width(true)
    .fit_height(true);

impl<T: Clone + Eq + std::hash::Hash + 'static, M: Choice<T>> Select<T, M> {
    /// `d` as the arrow of a list opened by `popper` (with its arrow) and
    /// placed as `placed` says (popper mode only): reka's 10 × 5 arrow,
    /// hidden from assistive technology, on the list's edge facing the
    /// trigger, pointing at its centre, kept in place but unseen when it
    /// cannot (`SelectArrow.vue:20-25`). The look draws its shape.
    #[must_use]
    pub fn arrow(d: Div, popper: &Popper, placed: Option<&Placement>) -> Div {
        let (w, h) = popper.arrow.unwrap_or(crate::popper::ARROW);
        let d = d.aria_hidden(true).position(Position::Absolute).width(w).height(h);
        let Some(at) = placed.and_then(|p| popper.arrow_at(p)) else {
            return d.invisible(true);
        };
        let d = match at.edge {
            gui::Side::Top => d.left(at.offset).top(-h),
            gui::Side::Bottom => d.left(at.offset).bottom(-h),
            gui::Side::Left => d.top(at.offset).left(-h),
            gui::Side::Right => d.top(at.offset).right(-h),
        };
        d.invisible(at.hidden)
    }

    /// What a form sends: the chosen values as [`crate::form::Submit`]
    /// sends them, or the fallback while nothing is chosen.
    #[must_use]
    pub fn form_data(self) -> crate::form::FormData
    where
        M: crate::form::Submit,
    {
        let value = self.value.get_untracked();
        if value.is_empty() {
            return crate::form::FormData::Text(self.fallback.get_untracked());
        }
        value.form_data()
    }
}

/// A form sends a select's value.
impl<T: Clone + Eq + std::hash::Hash + 'static, M: Choice<T>> crate::form::FormValue for Select<T, M> {
    type Value = M;

    fn value(&self) -> M {
        self.value.get()
    }

    fn set_value(&self, value: M) {
        self.value.set(value);
    }

    fn focus(&self) -> Option<FocusHandle> {
        Some(self.trigger)
    }
}

fn display_row<T>(options: &dyn Options<T>, index: usize) -> Option<u64> {
    u64::try_from(options.row_of_item(index)?).ok()
}

fn item_at<T>(options: &dyn Options<T>, row: u64) -> Option<usize> {
    options.item_at_row(usize::try_from(row).ok()?)
}

fn chosen_index<T: Clone + PartialEq, M: Choice<T>>(options: &dyn Options<T>, value: &M) -> Option<usize> {
    if !M::MULTIPLE {
        return options.position(value.first()?);
    }
    value.values().iter().filter_map(|v| options.position(v)).min()
}

/// The anchor among the options for `value` (see the module's docs).
fn anchor_of<T: Clone + PartialEq, M: Choice<T>>(
    options: &dyn Options<T>,
    value: &M,
    first_usable: Option<usize>,
) -> Option<usize> {
    let chosen = chosen_index(options, value);
    match (chosen, first_usable) {
        (Some(c), Some(f)) if !M::MULTIPLE => Some(c.max(f)),
        (c, f) => c.or(f),
    }
}

impl<T> Options<T> for Vec<Known<T>>
where
    T: Clone,
{
    fn value(&self, index: usize) -> Option<T> {
        self.get(index).map(|k| k.value.clone())
    }
}

impl<T> Items for Vec<Known<T>> {
    fn len(&self) -> usize {
        Vec::len(self)
    }

    fn availability(&self, index: usize) -> Availability {
        self.get(index).map_or(Availability::Disabled, |k| k.availability)
    }

    fn label(&self, index: usize) -> std::borrow::Cow<'_, str> {
        std::borrow::Cow::Borrowed(self.get(index).map_or("", |k| &k.label))
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::{Known, anchor_of};
    use crate::availability::Availability;

    fn known(disabled: &[bool]) -> Vec<Known<u8>> {
        disabled
            .iter()
            .zip(0_u8..)
            .map(|(d, v)| Known {
                value: v,
                label: Rc::from(""),
                availability: Availability::from_disabled(*d),
            })
            .collect()
    }

    #[test]
    fn the_anchor_follows_reka() {
        let k = known(&[true, false, false, false]);
        assert_eq!(
            anchor_of(&k, &None::<u8>, Some(1)),
            Some(1),
            "nothing chosen: the first usable"
        );
        assert_eq!(anchor_of(&k, &Some(2_u8), Some(1)), Some(2), "the chosen one");
        assert_eq!(
            anchor_of(&k, &Some(0_u8), Some(1)),
            Some(1),
            "chosen and disabled before the first usable: the first usable wins"
        );
        let k = known(&[false, false, true]);
        assert_eq!(
            anchor_of(&k, &Some(2_u8), Some(0)),
            Some(2),
            "chosen, disabled, after: it is the anchor"
        );
        assert_eq!(
            anchor_of(&k, &vec![1_u8, 0], Some(0)),
            Some(0),
            "several: the first chosen in display order"
        );
        assert_eq!(anchor_of(&k, &Vec::<u8>::new(), Some(0)), Some(0));
    }
}
