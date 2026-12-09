//! A row of tabs, each showing its own panel (reka's `Tabs`: `TabsRoot`,
//! `TabsList`, `TabsTrigger`, `TabsContent`, `TabsIndicator`).
//!
//! **Model.** The selected tab's value, the part's `v-model`
//! ([`gui::use_model`]). A tab is selected by pressing it with the primary
//! button (as it goes down, not on release; not with Control, which on a
//! Mac is the secondary click: such a press neither selects nor focuses
//! the tab, reka's `preventDefault`), by Enter or Space, or, when activation is
//! [`Activation::Automatic`], by focus reaching it however it came: the
//! keyboard, code, or a layer giving focus back (`Tabs/TabsTrigger.vue:56-78`). A disabled tab is never
//! selected. The caller's options (orientation, activation, wrap, keeping
//! panels mounted) are read when they are used: reka reads the activation
//! mode only at setup (research §4 item 11).
//!
//! **Keys** ([`crate::Roving`], [`crate::Keymap::TABS`] on the list's axis):
//!
//! | Key | Result |
//! | --- | --- |
//! | Tab into the list | the selected tab; else the one focused last; else the first usable |
//! | Tab from a tab | out of the list, to the panel (a Tab stop) |
//! | Shift+Tab from a tab | out of the list at once |
//! | ArrowRight, ArrowLeft (horizontal, swapped right to left); ArrowDown, ArrowUp (vertical) | next, previous usable tab, wrapping unless [`TabsOptions::wrap`] is [`Wrap::Stop`] |
//! | Home, PageUp; End, PageDown | first; last usable tab |
//! | an arrow across the axis; any navigation key with Control, Alt, Command or Shift | not handled |
//! | Enter, Space | select the focused tab |
//!
//! **To assistive technology.** The list is a tab list with its
//! orientation; each tab a tab, selected or not, controlling its panel
//! while the panel is there (`Tabs/TabsTrigger.vue:30-32`: the engine sends
//! a relation only to a node in the tree); a panel a tab panel named by its
//! tab, always a Tab stop (`Tabs/TabsContent.vue:63-68`).
//!
//! **Panels.** An inactive panel is gone, or hidden and inert when kept
//! mounted (never found by a search: `Tabs/TabsContent.vue:67`). It plays
//! its exit out; one active as it mounts plays no entry (the look's
//! `after_mount` animation).
//!
//! **Indicator** ([`Tabs::indicator`], reka's `TabsIndicator`): where the
//! selected tab lies in its list, measured as layout places them: its
//! offset from the list's padding box along the list's axis, its length
//! along it and its thickness across (`offsetLeft`, `offsetWidth`,
//! `offsetHeight`; `offsetTop` and the others swapped for a vertical
//! list). It follows the selection, the reading direction and every
//! size, since layout measures each tab every pass, and is none until the
//! selected tab has been laid out (`Tabs/TabsIndicator.vue:34-71`). The
//! look draws a bar from it ([`Tabs::indicator_part`]).

use gui::hash::Set;
use std::hash::Hash;
use std::rc::Rc;

use gui::component::once::UseModel;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Axis, Bounds, Div, Element, FocusHandle, NamedKey, NodeRef, Signal};

use crate::availability::Availability;
use crate::collection::Item;
use crate::direction::ReadDirection;
use crate::keymap::{Arrows, Keymap, Wrap};
use crate::relation::{Linked, Points};
use crate::roving::{Nav, Roving};

/// When a tab focused from the keyboard is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Activation {
    /// As focus reaches it (reka's default).
    #[default]
    Automatic,
    /// Only by Enter, Space or a press.
    Manual,
}

/// What the caller decides of a tabs, read when it is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TabsOptions {
    /// The axis its list runs along: horizontal unless set.
    pub orientation: Axis,
    /// Determines whether moving focus selects the tab or requires explicit activation.
    pub activation: Activation,
    /// Whether the arrows go on past the ends (reka's `loop`, on).
    pub wrap: Wrap,
    /// Inactive panels stay mounted, hidden and inert.
    pub keep_mounted: bool,
}

impl TabsOptions {
    setters!(const
        orientation: Axis,
        activation: Activation,
        wrap: Wrap,
        keep_mounted: bool,
    );
}

impl Default for TabsOptions {
    fn default() -> Self {
        Self {
            orientation: Axis::Horizontal,
            activation: Activation::Automatic,
            wrap: Wrap::Around,
            keep_mounted: false,
        }
    }
}

impl TabsOptions {
    fn keymap(self) -> Keymap {
        let arrows = match self.orientation {
            Axis::Horizontal => Arrows::Horizontal,
            Axis::Vertical => Arrows::Vertical,
        };
        Keymap::TABS.arrows(arrows).wrap(self.wrap)
    }
}

/// Where the selected tab lies in its list (reka's `TabsIndicator`'s
/// three variables), in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Indicator {
    /// From the list's padding box to the tab, along the list's axis.
    pub position: f32,
    /// The tab's length along the axis.
    pub size: f32,
    /// The tab's thickness across it.
    pub thickness: f32,
}

#[derive(Clone)]
struct State {
    options: Rc<dyn Fn() -> TabsOptions>,
    /// The tab asked for by its focus arriving or by a press, and the frame
    /// it was in: a press focuses as it selects, and the one act asks once,
    /// whichever of the two runs first.
    /// The world's that made the tabs: a check writes none of live tabs'.
    asked: gui::engine::WorldCell<Option<(gui::focus::FocusId, f32)>>,
    /// The tabs' claim on the window's automatic page (D315), held by the
    /// root's scope; a panel labels it with its site.
    page: std::rc::Weak<gui::profile::AutoPage>,
}

/// A tabs' state: made once in its root's body, `Copy`.
pub struct Tabs<T: 'static> {
    value: UseModel<T>,
    roving: Roving<T>,
    /// Each mounted tab's border box, as last laid out.
    tabs: Signal<TabBounds<T>>,
    /// The list's padding box, as last laid out.
    list: Signal<Option<Bounds>>,
    /// Whether the indicator has a place: what its part's presence reads,
    /// not its place, so a move renders nothing.
    placed: gui::Computed<bool>,
    /// Each value's tab and panel nodes, issued as the value is first asked
    /// for, held by its tab and its panel while each is on screen, let go
    /// as the last of them leaves.
    links: gui::Keyed<T, (NodeRef, NodeRef)>,
    state: Signal<State>,
}

struct TabBounds<T> {
    entries: gui::hash::Map<T, (u64, Bounds)>,
    next: u64,
}

impl<T> Default for TabBounds<T> {
    fn default() -> Self {
        Self {
            entries: gui::hash::Map::default(),
            next: 0,
        }
    }
}

impl<T: Clone + Eq + Hash> Clone for TabBounds<T> {
    fn clone(&self) -> Self {
        let mut entries: Vec<_> = self.entries.iter().collect();
        entries.sort_unstable_by_key(|(_, (index, _))| *index);
        Self {
            entries: entries.into_iter().map(|(key, &value)| (key.clone(), value)).collect(),
            next: self.next,
        }
    }
}

impl<T: Clone + Eq + Hash> TabBounds<T> {
    fn get(&self, key: &T) -> Option<&Bounds> {
        self.entries.get(key).map(|(_, bounds)| bounds)
    }

    fn set(&mut self, key: &T, bounds: Bounds) {
        if let Some((_, have)) = self.entries.get_mut(key) {
            *have = bounds;
        } else {
            self.entries.insert(key.clone(), (self.next, bounds));
            self.next = self.next.saturating_add(1);
        }
    }

    fn absent(&self, present: &Set<&T>) -> Vec<u64> {
        let mut ordered: Vec<_> = self.entries.iter().collect();
        ordered.sort_unstable_by_key(|(_, (index, _))| *index);
        ordered
            .into_iter()
            .filter_map(|(key, (index, _))| (!present.contains(key)).then_some(*index))
            .collect()
    }

    fn take(&mut self, absent: &[u64]) -> Vec<(T, (u64, Bounds))> {
        let mut removed: Vec<_> = self
            .entries
            .extract_if(|_, (index, _)| absent.binary_search(index).is_ok())
            .collect();
        removed.sort_unstable_by_key(|(_, (index, _))| std::cmp::Reverse(*index));
        removed
    }
}

impl<T> Drop for TabBounds<T> {
    fn drop(&mut self) {
        if std::mem::needs_drop::<T>() {
            let mut entries: Vec<_> = self.entries.drain().collect();
            entries.sort_unstable_by_key(|(_, (index, _))| std::cmp::Reverse(*index));
            for (key, _) in entries {
                drop(key);
            }
        }
    }
}

#[cfg(test)]
#[test]
fn audit_r2_tab_bounds_release_keys_in_reverse_issue_order() {
    use std::{cell::Cell, rc::Rc};
    #[derive(Clone)]
    struct Key(u8, Option<Rc<Cell<Vec<u8>>>>);
    impl PartialEq for Key {
        fn eq(&self, other: &Self) -> bool {
            self.0 == other.0
        }
    }
    impl Eq for Key {}
    impl Hash for Key {
        fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
            self.0.hash(h);
        }
    }
    impl Drop for Key {
        fn drop(&mut self) {
            if let Some(log) = &self.1 {
                let mut entries = log.take();
                entries.push(self.0);
                log.set(entries);
            }
        }
    }
    for seed in [0x51ed, 0xd280_0000_ffff] {
        gui::testing::with_hash_seed(seed, || {
            let log = Rc::default();
            let mut bounds = TabBounds::default();
            let order: Vec<_> = (0..16_u8).map(|id| id.rotate_left(3)).collect();
            for id in &order {
                bounds.set(&Key(*id, Some(Rc::clone(&log))), Bounds::default());
            }
            let keep: Vec<_> = order.iter().copied().take(4).map(|id| Key(id, None)).collect();
            #[expect(clippy::mutable_key_type, reason = "the drop log does not participate in Hash or Eq")]
            let present = keep.iter().collect();
            let _ = log.take();
            for (key, _) in bounds.take(&bounds.absent(&present)) {
                drop(key);
            }
            assert_eq!(log.take(), order.iter().copied().skip(4).rev().collect::<Vec<_>>());
            drop(bounds);
            assert_eq!(log.take(), order.iter().copied().take(4).rev().collect::<Vec<_>>());
        });
    }
}

impl<T: 'static> Clone for Tabs<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for Tabs<T> {}

impl<T: 'static> PartialEq for Tabs<T> {
    fn eq(&self, other: &Self) -> bool {
        self.state == other.state
    }
}

impl<T: 'static> std::fmt::Debug for Tabs<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tabs").finish_non_exhaustive()
    }
}

impl<T: Clone + Eq + Hash + 'static> Tabs<T> {
    /// Tabs selecting `value` (the part's `v-model`, its form fixed at the
    /// call), with the caller's `options` read when used, navigated in
    /// `direction`. Called once, in the root's body.
    #[must_use]
    #[track_caller]
    pub fn new(
        value: UseModel<T>,
        options: impl Fn() -> TabsOptions + 'static,
        direction: impl Into<ReadDirection>,
    ) -> Self {
        let options: Rc<dyn Fn() -> TabsOptions> = Rc::new(options);
        let first = gui::untracked(|| options());
        let tabs_bounds: Signal<TabBounds<T>> = Signal::new(TabBounds::default());
        let list: Signal<Option<Bounds>> = Signal::labeled("tabs list bounds", None);
        let placed = gui::Computed::new(move || {
            list.with(Option::is_some)
                && value
                    .with(|v| tabs_bounds.with(|b| b.get(v).is_some()))
                    .unwrap_or(false)
        });
        // The automatic page (ADR-0051 3.6, D315): claimed here, released
        // as the root's scope ends. Named by the selected value when it is a
        // `&'static str`; any other value is named by its panel's site
        // ([`Tabs::panel`]). Never by the tab's text.
        let claim = Rc::new(gui::profile::auto_page());
        let page = Rc::downgrade(&claim);
        gui::on_cleanup(move || drop(claim));
        let held = page.clone();
        gui::Effect::new(move || {
            let Some(claim) = held.upgrade() else { return };
            match value.with(|v| {
                let any: &dyn std::any::Any = v;
                any.downcast_ref::<&'static str>().copied()
            }) {
                Some(Some(name)) => claim.name(name),
                // No value selected: no page. Another type: its panel's site.
                None => claim.clear(),
                Some(None) => {}
            }
        });
        let tabs = Self {
            value,
            roving: Roving::new(first.keymap(), direction),
            tabs: tabs_bounds,
            list,
            placed,
            links: gui::Keyed::new(),
            state: Signal::new(State {
                options: Rc::clone(&options),
                asked: gui::engine::WorldCell::new("the tab asked for (`Tabs`)", None),
                page,
            }),
        };
        // The keymap follows the caller's orientation and wrap.
        gui::watch(
            move || options().keymap(),
            move |keymap, _| {
                if tabs.state.is_alive() {
                    tabs.roving.set_keymap(*keymap);
                }
            },
        );
        // Automatic activation: focus reaching a tab selects it, whoever
        // moved it (reka's `@focus`): the keyboard, code, a layer giving it
        // back. A press, which focuses as it selects, selects as it goes
        // down; one that may not select (Control) does not focus either.
        gui::watch(gui::focus::focused, move |now, _| {
            if let Some(f) = *now
                && tabs.state.is_alive()
                && gui::untracked(|| tabs.options()).activation == Activation::Automatic
                && tabs.first_ask(f)
            {
                tabs.select_focused(f);
            }
        });
        // What a tab no longer laid out had is dropped: its box. A pass
        // that laid out the same values as the last does nothing; one that
        // changed them makes a set of them once (linear work), in buffers
        // kept from pass to pass.
        let last: std::cell::Cell<Vec<T>> = std::cell::Cell::default();
        tabs.roving.items().on_laid_out(move |now| {
            if !tabs.tabs.is_alive() {
                return;
            }
            let mut seen = last.take();
            let same = seen.len() == now.len() && seen.iter().zip(now).all(|(a, b)| *a == b.value);
            if !same {
                seen.clear();
                seen.extend(now.iter().map(|i| i.value.clone()));
                let set = seen.iter().collect();
                let absent = tabs.tabs.with_untracked(|bounds| bounds.absent(&set));
                if !absent.is_empty() {
                    let mut removed = Vec::new();
                    tabs.tabs.update(|bounds| removed = bounds.take(&absent));
                    for (key, _) in removed {
                        drop(key);
                    }
                }
            }
            last.set(seen);
        });
        tabs
    }

    /// The caller's options now (tracked through what its closure reads).
    #[must_use]
    pub fn options(self) -> TabsOptions {
        let f = self.state.with_untracked(|s| Rc::clone(&s.options));
        f()
    }

    /// The selected value (tracked).
    #[must_use]
    pub fn value(self) -> Option<T> {
        self.value.get()
    }

    /// Whether `value` is selected (tracked): what a tab's and a panel's
    /// looks read (`data-state`).
    #[must_use]
    pub fn is_selected(self, value: &T) -> bool {
        self.value.with(|v| v == value).unwrap_or(false)
    }

    /// Whether `value` is selected, as a memo made in the calling scope:
    /// it recomputes on every change of the value, but wakes what reads it
    /// only when it flips, so a change of tab runs the bindings of the two
    /// tabs and panels it concerns, however many there are.
    #[must_use]
    pub fn selection(self, value: &T) -> gui::Computed<bool> {
        let value = value.clone();
        gui::Computed::new(move || self.is_selected(&value))
    }

    /// The tabs, one Tab stop among them.
    #[must_use]
    pub fn roving(self) -> Roving<T> {
        self.roving
    }

    /// Select `value`: the user chose it, or the caller did.
    pub fn select(self, value: T) {
        self.value.set(value);
    }

    /// Whether the tab of `focus` was not asked for yet in this frame (by
    /// the other of a press and its focus); it is from now.
    fn first_ask(self, focus: gui::focus::FocusId) -> bool {
        let now = (focus, gui::clock::frame_time());
        self.state.with_untracked(|s| s.asked.replace(Some(now))) != Some(now)
    }

    fn select_focused(self, focus: gui::focus::FocusId) {
        let found = self.roving.items().with(|items| {
            items
                .iter()
                .find(|i| i.focus.id() == focus && i.availability.actionable())
                .map(|i| i.value.clone())
        });
        if let Some(value) = found {
            self.select(value);
        }
    }

    /// How many values the tabs keep anything of: the mounted tabs' boxes,
    /// and the nodes issued to the values (let go as the last tab or panel
    /// of a value leaves).
    #[must_use]
    #[cfg(any(test, feature = "testing"))]
    pub fn kept_tabs(self) -> usize {
        self.tabs
            .with_untracked(|bounds| bounds.entries.len())
            .max(self.links.len())
    }

    /// The nodes of `value`'s tab and panel, held by the calling mount's
    /// scope until it ends.
    fn link(self, value: &T) -> Linked {
        let (trigger, content) = self.links.hold(value, || (NodeRef::new(), NodeRef::new()));
        Linked {
            trigger,
            content,
            points: Points::Controls,
        }
    }

    /// `d` as the list: a tab list with its orientation, measured for the
    /// indicator. Sets `on_measured`.
    #[must_use]
    pub fn list(self, mut d: Div) -> Div {
        let border = d.style_mut().border_widths;
        d.role(gui::Role::TabList)
            .aria_orientation(move || self.options().orientation)
            .on_measured(move |gui::Placed { bounds: b, .. }| {
                let padding_box = Bounds {
                    x: b.x + border.left,
                    y: b.y + border.top,
                    width: (b.width - border.left - border.right).max(0.0),
                    height: (b.height - border.top - border.bottom).max(0.0),
                };
                if self.list.is_alive() && self.list.get_untracked() != Some(padding_box) {
                    self.list.set(Some(padding_box));
                }
            })
    }

    /// Where the selected tab lies in the list (tracked): none until both
    /// have been laid out. What the look's indicator reads.
    #[must_use]
    pub fn indicator(self) -> Option<Indicator> {
        let list = self.list.get()?;
        let tab = self.value.with(|v| self.tabs.with(|b| b.get(v).copied()))??;
        Some(match self.options().orientation {
            Axis::Horizontal => Indicator {
                position: tab.x - list.x,
                size: tab.width,
                thickness: tab.height,
            },
            Axis::Vertical => Indicator {
                position: tab.y - list.y,
                size: tab.height,
                thickness: tab.width,
            },
        })
    }

    /// `d`, the look's bar, as the indicator: placed absolutely in the list
    /// (which the look positions) at the selected tab, its offset and length
    /// bound to the node, so a new selection or size moves it without a
    /// render; there while the tab has been laid out (a `show`). The look
    /// sets its thickness, or reads [`Indicator::thickness`].
    #[must_use]
    pub fn indicator_part(self, d: Div) -> Element {
        let at = move || {
            self.indicator().unwrap_or(Indicator {
                position: 0.0,
                size: 0.0,
                thickness: 0.0,
            })
        };
        let d = d.position(Position::Absolute);
        let bar = match gui::untracked(|| self.options()).orientation {
            Axis::Horizontal => d
                .left(move || Length::Px(at().position))
                .width(move || Length::Px(at().size)),
            Axis::Vertical => d
                .top(move || Length::Px(at().position))
                .height(move || Length::Px(at().size)),
        };
        gui::component::show(move || self.placed.get(), move || bar.clone()).into_element()
    }

    /// `d`, the look's tab, as the tab of `value`, usable as
    /// `availability` says (a value or a closure), focused through `focus`
    /// (the trigger's own, made in its body). Called once per mount: its
    /// selection and availability are bindings. Sets `on_mouse_down`,
    /// `focus_on_press`, `on_measured` and `on_key_down`.
    #[must_use]
    pub fn trigger<M>(
        self,
        d: Div,
        value: T,
        availability: impl IntoValue<Availability, M>,
        focus: FocusHandle,
    ) -> Div {
        let availability: Rc<dyn Fn() -> Availability> = match availability.into_value() {
            Value::Fixed(a) => Rc::new(move || a),
            Value::Bound(f) => f,
        };
        let selected = self.selection(&value);
        let d = d.role(gui::Role::Tab).aria_selected(move || selected.get());
        let d = self.link(&value).trigger(d, true);
        let (item_value, item_avail) = (value.clone(), Rc::clone(&availability));
        let (pressed, measured) = (value.clone(), value.clone());
        let (press_avail, key_avail) = (Rc::clone(&availability), availability);
        // Its own keys below, the group's included (handlers add up).
        self.roving
            .member_bound(d, focus, move || {
                Item::new(item_value.clone(), focus)
                    .active(selected.get())
                    .availability(item_avail())
            })
            .on_mouse_down(move |ev| {
                let usable = gui::untracked(|| press_avail()).actionable();
                if usable && !ev.modifiers.control && self.first_ask(focus.id()) {
                    self.select(pressed.clone());
                }
            })
            // A Control press is a Mac's secondary click: it neither selects
            // nor focuses (reka's `preventDefault`).
            .focus_on_press(|m| !m.control)
            .on_measured(move |gui::Placed { bounds: b, .. }| {
                if self.tabs.is_alive() && self.tabs.with_untracked(|t| t.get(&measured) != Some(b)) {
                    self.tabs.update(|t| {
                        t.set(&measured, *b);
                    });
                }
            })
            .on_key_down(move |ev| match self.roving.key(focus, ev) {
                Nav::Ignored => {
                    let activates = ev.is(NamedKey::Enter) || ev.is(NamedKey::Space);
                    if activates && gui::untracked(|| key_avail()).actionable() {
                        self.select(value.clone());
                    }
                    activates
                }
                nav => nav.consumed(),
            })
    }

    /// `d`, the look's panel, as the panel of `value`: a tab panel named
    /// by its tab and a Tab stop, there while its tab is selected. Panels
    /// kept mounted ([`TabsOptions::keep_mounted`], read once here: fixed
    /// for the tabs' life) stay mounted, hidden and inert by bindings, so
    /// a change mounts nothing; otherwise the panel is a `show`, mounted as
    /// its tab is selected and disposed (after its exit) as another is.
    #[must_use]
    pub fn panel(self, d: Div, value: &T) -> Element {
        let d = d.role(gui::Role::TabPanel).focusable();
        let selected = self.selection(value);
        // A value that is not a static name labels the page by its panel's
        // site, taken in the panel's setup (D315).
        let by_site = std::any::TypeId::of::<T>() != std::any::TypeId::of::<&'static str>();
        let page = self.state.with_untracked(|s| s.page.clone());
        if gui::untracked(|| self.options()).keep_mounted {
            if by_site {
                let site = gui::profile::page_site();
                gui::Effect::new(move || {
                    if selected.get()
                        && let Some(claim) = page.upgrade()
                    {
                        claim.site(site);
                    }
                });
            }
            return self
                .link(value)
                .content(d, true)
                .invisible(move || !selected.get())
                .inert(move || !selected.get())
                .into_element();
        }
        let at = value.clone();
        gui::component::show(
            move || selected.get(),
            move || {
                if by_site && let Some(claim) = page.upgrade() {
                    claim.site(gui::profile::page_site());
                }
                self.link(&at).content(d.clone(), true)
            },
        )
        .into_element()
    }
}
