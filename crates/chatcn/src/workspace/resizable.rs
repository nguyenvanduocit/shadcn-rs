//! Resizable: panes in a row or a column with hairline handles between them, resized by pointer and keyboard, with
//! limits in percent or pixels and panels that collapse.
//!
//! The behaviour is `primitives::splitter` (the window splitter pattern: the layout in percent, the drag measured
//! against the group less its handles and taken within 5 px of a handle, 15 px for a finger, the cursors, the
//! semantics, the saved layout); this file adds chatcn's rules over it:
//!
//! - **Sizes** are percent ([`Size::Percent`]) or pixels ([`Size::Px`]); pixel limits are worked out again each
//!   time the group resizes, so a panel never drops under its pixel minimum on a narrow window.
//! - **Panels come and go** ([`ResizablePanel::shown`]): a panel that shows for the first time takes its default
//!   size, the others share the rest; one that comes back returns at its last size. A hidden panel drops its body
//!   and the handles beside it.
//! - **Keys** on a handle: Left and Right (Up and Down in a column, mirrored right to left) by the handle's
//!   [`ResizableHandle::keyboard_step`] (2 % by default), five times as far with Shift; Home and End to the
//!   smallest and largest size the pair allows; Enter collapses or restores the collapsible neighbour. A double
//!   click puts the panel before the handle back at its default size.
//! - **Look**: a 1 px line in the border colour that thickens to 3 px after 100 ms of hover, and at once while
//!   dragged or focused; resizing itself never animates.

use std::rc::Rc;
use std::time::Duration;

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, FocusHandle, Icon, NamedKey, Signal, clock, div, icon};
use primitives::splitter::{Constraints, HandleState, Panel, Splitter, SplitterOptions, Storage, Trigger};
pub use primitives::splitter::{MemoryStorage as ResizableMemory, Storage as ResizableStorage};
use primitives::{Availability, use_direction};

use crate::theme::use_chatcn;
use crate::workspace::parts::call;

/// Two clicks on a handle closer than this reset its panel.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);
/// Hover on a handle this long before it thickens.
const HOVER_INTENT: Duration = Duration::from_millis(100);

/// A size: a percent of the group, or pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    /// Percent of the group (`55`).
    Percent(f64),
    /// Pixels (`"360px"`): worked out again as the group resizes.
    Px(f64),
}

impl Size {
    /// In percent of a group `group` px long; pixels before the group is measured are `None`.
    #[must_use]
    pub fn percent(self, group: Option<f32>) -> Option<f64> {
        match self {
            Self::Percent(p) => Some(p),
            Self::Px(px) => group.filter(|g| *g > 0.0).map(|g| px / f64::from(g) * 100.0),
        }
    }
}

impl From<f64> for Size {
    fn from(p: f64) -> Self {
        Self::Percent(p)
    }
}

/// What a panel's [`ResizablePanelHandle`] can do from outside (a toolbar button).
#[derive(Clone, Copy, Debug)]
pub struct ResizablePanelHandle(Signal<Option<Placed>>);

/// Where a handle's panel is: its group's splitter, its index, and the group's length along the axis.
type Placed = (Splitter, usize, Signal<Option<f32>>);

impl ResizablePanelHandle {
    /// A handle not yet given to a panel. Make it in the setup that places the group.
    #[must_use]
    pub fn new() -> Self {
        Self(Signal::new(None))
    }

    fn with<R: Default>(self, f: impl FnOnce(Splitter, usize, Option<f32>) -> R) -> R {
        if !self.0.is_alive() {
            return R::default();
        }
        match self.0.get() {
            Some((s, i, g)) if g.is_alive() => f(s, i, g.get()),
            _ => R::default(),
        }
    }

    /// Collapse the panel, if it is collapsible.
    pub fn collapse(self) {
        gui::untrack(|| self.with(|s, i, _| s.collapse(i)));
    }

    /// Expand the panel, if it is collapsed: to its size before it collapsed.
    pub fn expand(self) {
        gui::untrack(|| self.with(|s, i, _| s.expand(i)));
    }

    /// Give the panel `size`.
    pub fn resize(self, size: Size) {
        gui::untrack(|| {
            self.with(|s, i, g| {
                if let Some(p) = size.percent(g) {
                    s.resize_panel(i, p);
                }
            });
        });
    }

    /// Whether the panel is collapsed (tracked).
    #[must_use]
    pub fn is_collapsed(self) -> bool {
        self.with(|s, i, _| s.is_collapsed(i))
    }

    /// The panel's size in percent of the group (tracked).
    #[must_use]
    pub fn size(self) -> f64 {
        self.with(|s, i, _| s.size(i))
    }
}

impl Default for ResizablePanelHandle {
    fn default() -> Self {
        Self::new()
    }
}

/// A panel of a [`resizable_group`].
#[must_use = "a panel does nothing until its group holds it"]
pub struct ResizablePanel {
    id: Option<String>,
    default_size: Option<Size>,
    min_size: Option<Size>,
    max_size: Option<Size>,
    collapsible: bool,
    collapsed_size: Option<Size>,
    on_collapsed_change: Option<Callback<bool>>,
    handle: Option<ResizablePanelHandle>,
    shown: Value<bool>,
    body: Rc<dyn Fn() -> Element>,
}

/// A panel holding what `body` builds.
pub fn resizable_panel<E: IntoElement>(body: impl Fn() -> E + 'static) -> ResizablePanel {
    ResizablePanel {
        id: None,
        default_size: None,
        min_size: None,
        max_size: None,
        collapsible: false,
        collapsed_size: None,
        on_collapsed_change: None,
        handle: None,
        shown: Value::Fixed(true),
        body: Rc::new(move || body().into_element()),
    }
}

impl ResizablePanel {
    /// Its id: what the saved layout and the handle's `aria-controls` name it by (`panel-{n}` by default).
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Its size at mount and on a double click of the handle after it.
    pub fn default_size(mut self, size: impl Into<Size>) -> Self {
        self.default_size = Some(size.into());
        self
    }

    /// Its smallest expanded size.
    pub fn min_size(mut self, size: impl Into<Size>) -> Self {
        self.min_size = Some(size.into());
        self
    }

    /// Its largest size.
    pub fn max_size(mut self, size: impl Into<Size>) -> Self {
        self.max_size = Some(size.into());
        self
    }

    /// It snaps shut past half its minimum.
    pub fn collapsible(mut self, on: bool) -> Self {
        self.collapsible = on;
        self
    }

    /// Its size while collapsed (0 by default).
    pub fn collapsed_size(mut self, size: impl Into<Size>) -> Self {
        self.collapsed_size = Some(size.into());
        self
    }

    /// Hears it collapse (`true`) and expand.
    pub fn on_collapsed_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_collapsed_change = Some(Callback::new(f));
        self
    }

    /// Gives `handle` its collapse, expand and resize.
    pub fn handle(mut self, handle: ResizablePanelHandle) -> Self {
        self.handle = Some(handle);
        self
    }

    /// Whether it is there (shown by default): hidden, it and the handles beside it leave the layout.
    pub fn shown<M>(mut self, shown: impl IntoValue<bool, M>) -> Self {
        self.shown = shown.into_value();
        self
    }
}

/// A handle between two panels of a [`resizable_group`].
#[derive(Clone)]
#[must_use = "a handle does nothing until its group holds it"]
pub struct ResizableHandle {
    with_grip: bool,
    keyboard_step: f64,
    disabled: Value<bool>,
    aria_label: String,
}

/// A handle.
pub fn resizable_handle() -> ResizableHandle {
    ResizableHandle {
        with_grip: false,
        keyboard_step: 2.0,
        disabled: Value::Fixed(false),
        aria_label: "Resize panels".to_owned(),
    }
}

impl ResizableHandle {
    /// Shows a small grip on the line.
    pub fn with_grip(mut self, on: bool) -> Self {
        self.with_grip = on;
        self
    }

    /// Percent per arrow press (2 by default); Shift moves five times as far.
    pub fn keyboard_step(mut self, step: f64) -> Self {
        self.keyboard_step = step;
        self
    }

    /// Whether it is off: it keeps focus and moves nothing.
    pub fn disabled<M>(mut self, off: impl IntoValue<bool, M>) -> Self {
        self.disabled = off.into_value();
        self
    }

    /// Its name, "Resize panels" by default.
    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.aria_label = label.into();
        self
    }
}

enum Item {
    Panel(ResizablePanel),
    Handle(ResizableHandle),
}

/// A group of panels being built.
#[must_use = "a group does nothing until it is placed"]
pub struct ResizableGroup {
    direction: Axis,
    on_layout: Option<Callback<Vec<f64>>>,
    save: Option<(String, Rc<dyn Storage>)>,
    items: Vec<Item>,
}

/// A group of panels in a row (`direction` horizontal, the default) or a column; add them with
/// [`ResizableGroup::panel`] and [`ResizableGroup::handle`] in order.
pub fn resizable_group() -> ResizableGroup {
    ResizableGroup {
        direction: Axis::Horizontal,
        on_layout: None,
        save: None,
        items: Vec::new(),
    }
}

impl ResizableGroup {
    /// A row (horizontal) or a column.
    pub fn direction(mut self, direction: Axis) -> Self {
        self.direction = direction;
        self
    }

    /// Hears the shown panels' sizes in percent, in order, after every change.
    pub fn on_layout(mut self, f: impl Fn(Vec<f64>) + 'static) -> Self {
        self.on_layout = Some(Callback::new(f));
        self
    }

    /// Saves the layout under `id` in `storage` and starts from what it saved (the app's settings, a file, or
    /// `primitives::splitter::MemoryStorage` for the session).
    pub fn auto_save(mut self, id: impl Into<String>, storage: Rc<dyn Storage>) -> Self {
        self.save = Some((id.into(), storage));
        self
    }

    /// The next panel.
    pub fn panel(mut self, panel: ResizablePanel) -> Self {
        self.items.push(Item::Panel(panel));
        self
    }

    /// A handle after the panels so far.
    pub fn handle(mut self, handle: ResizableHandle) -> Self {
        self.items.push(Item::Handle(handle));
        self
    }
}

/// The constraints of a panel: its own, worked out in percent of a group `group` px long; hidden, it is a
/// collapsible panel of size 0.
fn constraints_of(p: &PanelSpec, group: Option<f32>, shown: bool, default: Option<f64>) -> Constraints {
    if !shown {
        return Constraints::default()
            .collapsible(true)
            .collapsed(0.0)
            .default_size(Some(0.0));
    }
    let pct = |s: Option<Size>| s.and_then(|s| s.percent(group));
    Constraints::default()
        .min(pct(p.min_size).unwrap_or(0.0))
        .max(pct(p.max_size))
        .collapsible(p.collapsible)
        .collapsed(pct(p.collapsed_size).unwrap_or(0.0))
        .default_size(default.or_else(|| pct(p.default_size)))
}

/// What a panel says of its sizes, kept by the group.
#[derive(Clone, Copy)]
struct PanelSpec {
    default_size: Option<Size>,
    min_size: Option<Size>,
    max_size: Option<Size>,
    collapsible: bool,
    collapsed_size: Option<Size>,
}

impl IntoElement for ResizableGroup {
    fn into_element(self) -> Element {
        let Self {
            direction,
            on_layout,
            save,
            items,
        } = self;
        let items = Rc::new(items);
        once::component(move || {
            let c = use_chatcn();
            let layout = gui::Bind::default_value(Vec::<f64>::new());
            let splitter = Splitter::new(
                once::use_model(layout),
                move || SplitterOptions::default().orientation(direction),
                use_direction(None),
            );
            let splitter = match save.clone() {
                Some((id, storage)) => splitter.persist(id, storage),
                None => splitter,
            };
            // The room the panels share, along the axis, as last laid out.
            let length: Signal<Option<f32>> = Signal::new(None);
            let handles = items.iter().filter(|i| matches!(i, Item::Handle(_))).count();
            let specs: Vec<PanelSpec> = items
                .iter()
                .filter_map(|i| match i {
                    Item::Panel(p) => Some(PanelSpec {
                        default_size: p.default_size,
                        min_size: p.min_size,
                        max_size: p.max_size,
                        collapsible: p.collapsible,
                        collapsed_size: p.collapsed_size,
                    }),
                    Item::Handle(_) => None,
                })
                .collect();
            let shown_now: Vec<Computed<bool>> = items
                .iter()
                .filter_map(|i| match i {
                    Item::Panel(p) => {
                        let s = p.shown.clone();
                        Some(Computed::new(move || crate::read(&s)))
                    }
                    Item::Handle(_) => None,
                })
                .collect();
            let shown_all = shown_now.clone();
            let visible = Computed::new(move || shown_all.iter().map(Computed::get).collect::<Vec<bool>>());
            let splitter = match on_layout.clone() {
                None => splitter,
                Some(f) => splitter.on_layout(move |sizes: Vec<f64>| {
                    let on = gui::untracked(|| visible.get());
                    let shown: Vec<f64> = sizes.into_iter().zip(on).filter_map(|(s, v)| v.then_some(s)).collect();
                    let _ = f.call(shown);
                }),
            };
            let mut parts: Vec<Element> = Vec::new();
            let mut panel_at = 0_usize;
            for item in items.iter() {
                match item {
                    Item::Panel(p) => {
                        let index = panel_at;
                        panel_at = panel_at.saturating_add(1);
                        let spec = specs.get(index).copied().unwrap_or(PanelSpec {
                            default_size: None,
                            min_size: None,
                            max_size: None,
                            collapsible: false,
                            collapsed_size: None,
                        });
                        let shown = shown_now.get(index).copied().unwrap_or_else(|| Computed::new(|| true));
                        // The size it had when it was last hidden: it comes back at it.
                        let last: Signal<Option<f64>> = Signal::new(None);
                        let first = gui::untrack(|| shown.get());
                        // What the caller was last told: only a change is told (the splitter also reports the
                        // first layout, which changes nothing).
                        let folded = Signal::new(false);
                        let tell = p.on_collapsed_change.clone();
                        let report = move |on: bool| {
                            if gui::untracked(|| shown.get()) && folded.get_untracked() != on {
                                folded.set(on);
                                call(tell.as_ref(), on);
                            }
                        };
                        let id: Rc<str> = Rc::from(p.id.clone().unwrap_or_else(|| format!("panel-{index}")));
                        splitter.register(
                            index,
                            Panel::default()
                                .constraints(constraints_of(&spec, None, first, None))
                                .id(Some(id))
                                .on_collapse(Some({
                                    let report = report.clone();
                                    Callback::new(move |()| report(true))
                                }))
                                .on_expand(Some(Callback::new(move |()| report(false)))),
                        );
                        // Pixel limits follow the group's length; a panel coming or going sets its constraints, then
                        // its size.
                        let _limits = gui::watch(
                            move || (length.get(), shown.get()),
                            move |&(group, on), &(_, was)| {
                                if on == was {
                                    splitter.set_constraints(index, constraints_of(&spec, group, on, None));
                                    return;
                                }
                                if on {
                                    splitter.set_constraints(index, constraints_of(&spec, group, true, None));
                                    let to = last
                                        .get_untracked()
                                        .or_else(|| spec.default_size.and_then(|s| s.percent(group)));
                                    match to {
                                        Some(to) => splitter.resize_panel(index, to),
                                        None => splitter.expand(index),
                                    }
                                } else {
                                    last.set(Some(gui::untracked(|| splitter.size(index))));
                                    splitter.set_constraints(index, constraints_of(&spec, group, false, None));
                                    splitter.collapse(index);
                                }
                            },
                        );
                        if let Some(h) = p.handle {
                            // The caller's handle is live state: given in an effect, never by the render. Once
                            // the group is gone its length is disposed and the handle does nothing.
                            let _give = gui::Effect::new(move || h.0.set(Some((splitter, index, length))));
                        }
                        let body = Rc::clone(&p.body);
                        let el = div()
                            .named("resizable-panel")
                            .overflow(Overflow::Hidden)
                            .min_width(0.0)
                            .min_height(0.0)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .child(show(move || shown.get(), move || body()));
                        parts.push(splitter.panel(el, index).into_element());
                    }
                    Item::Handle(h) => {
                        let index = panel_at.saturating_sub(1);
                        let before = shown_now.get(index).copied();
                        let after = shown_now.get(panel_at).copied();
                        let near = move || before.is_none_or(|b| b.get()) && after.is_none_or(|a| a.get());
                        let h = h.clone();
                        let next_spec = specs.get(panel_at).copied();
                        let this_spec = specs.get(index).copied();
                        parts.push(
                            show(near, move || {
                                handle(c, splitter, index, &h, this_spec, next_spec, length, direction)
                            })
                            .into_element(),
                        );
                    }
                }
            }
            let gaps = f32::from(u16::try_from(handles).unwrap_or(u16::MAX));
            let group = div()
                .named("resizable-group")
                .size(pct(100.0))
                .display(Display::Flex)
                .flex_direction(if direction == Axis::Vertical {
                    FlexDirection::Column
                } else {
                    FlexDirection::Row
                })
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    let along = if direction == Axis::Vertical { b.height } else { b.width };
                    let room = Some((along - gaps).max(0.0));
                    if length.get_untracked() != room {
                        length.set(room);
                    }
                })
                .children(parts);
            splitter.group(group)
        })
        .into_element()
    }
}

/// The handle after panel `index`.
#[expect(clippy::too_many_arguments, reason = "the handle's parts, each read once")]
fn handle(
    c: crate::theme::ChatcnHandle,
    splitter: Splitter,
    index: usize,
    h: &ResizableHandle,
    this_spec: Option<PanelSpec>,
    next_spec: Option<PanelSpec>,
    length: Signal<Option<f32>>,
    direction: Axis,
) -> Div {
    let d = h.disabled.clone();
    let off = Computed::new(move || crate::read(&d));
    let availability = move || {
        if off.get() {
            Availability::Unavailable
        } else {
            Availability::Enabled
        }
    };
    let focus = FocusHandle::new();
    let vertical = direction == Axis::Vertical;
    // Hover thickens the line after 100 ms; a drag or focus at once.
    let intent = Signal::new(false);
    let timer: Signal<Option<clock::TimerId>> = Signal::new(None);
    let _hover = gui::watch(
        move || splitter.handle_state(index) == HandleState::Hover,
        move |on, _| {
            if let Some(t) = timer.get_untracked() {
                clock::cancel(t);
            }
            timer.set(None);
            if *on {
                let t = clock::after(HOVER_INTENT, move || {
                    if intent.is_alive() {
                        intent.set(true);
                    }
                });
                timer.set(Some(t));
            } else {
                intent.set(false);
            }
        },
    );
    let thick =
        Computed::new(move || intent.get() || splitter.handle_state(index) == HandleState::Drag || focus.is_focused());
    let step = h.keyboard_step;
    let dir = use_direction(None);
    let rtl = move || !vertical && dir.get() == Direction::Rtl;
    let last_click: Signal<Option<Duration>> = Signal::new(None);
    let line = div()
        .named("resizable-line")
        .position(Position::Absolute)
        .pass_through()
        .background(move || {
            let t = c.get();
            if thick.get() { t.border_strong } else { t.border }
        })
        .top(move || {
            if vertical {
                if thick.get() { -1.0 } else { 0.0 }
            } else {
                0.0
            }
        })
        .left(move || {
            if vertical {
                0.0
            } else if thick.get() {
                -1.0
            } else {
                0.0
            }
        })
        .width(move || {
            if vertical {
                pct(100.0)
            } else {
                gui::px(if thick.get() { 3.0 } else { 1.0 })
            }
        })
        .height(move || {
            if vertical {
                gui::px(if thick.get() { 3.0 } else { 1.0 })
            } else {
                pct(100.0)
            }
        });
    let label = h.aria_label.clone();
    let control = div()
        .named("resizable-handle")
        .position(Position::Relative)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .flex_shrink(0.0)
        .width(move || if vertical { pct(100.0) } else { gui::px(1.0) })
        .height(move || if vertical { gui::px(1.0) } else { Length::Auto })
        .with_interaction(|d, i| d.ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent))))
        .on_key_down(move |ev| {
            if gui::untracked(gui::focus::focused) != Some(focus.id()) {
                return false;
            }
            let m = ev.modifiers;
            if m.control || m.alt || m.command {
                return false;
            }
            let (back, forward) = if vertical {
                (NamedKey::ArrowUp, NamedKey::ArrowDown)
            } else if rtl() {
                (NamedKey::ArrowRight, NamedKey::ArrowLeft)
            } else {
                (NamedKey::ArrowLeft, NamedKey::ArrowRight)
            };
            let by = if m.shift { step * 5.0 } else { step };
            let delta = if ev.is(back) {
                -by
            } else if ev.is(forward) {
                by
            } else if ev.is(NamedKey::Enter) {
                if !off.get_untracked() {
                    // The collapsible neighbour: the panel before, else the one after.
                    let which = if this_spec.is_some_and(|s| s.collapsible) {
                        Some(index)
                    } else if next_spec.is_some_and(|s| s.collapsible) {
                        Some(index.saturating_add(1))
                    } else {
                        None
                    };
                    if let Some(p) = which {
                        if gui::untracked(|| splitter.is_collapsed(p)) {
                            splitter.expand(p);
                        } else {
                            splitter.collapse(p);
                        }
                    }
                }
                return true;
            } else {
                return false;
            };
            if !off.get_untracked() {
                splitter.move_handle(index, delta, Trigger::Keyboard);
            }
            true
        })
        .on_click(move |_| {
            if off.get_untracked() {
                return;
            }
            let now = clock::current_time();
            let double = last_click
                .get_untracked()
                .is_some_and(|t| now.saturating_sub(t) < DOUBLE_CLICK);
            last_click.set(if double { None } else { Some(now) });
            if double
                && let Some(to) = this_spec
                    .and_then(|s| s.default_size)
                    .and_then(|s| s.percent(length.get_untracked()))
            {
                splitter.resize_panel(index, to);
            }
        })
        .child(line)
        .child(show(
            {
                let grip = h.with_grip;
                move || grip
            },
            move || {
                div()
                    .named("resizable-grip")
                    .pass_through()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .flex_shrink(0.0)
                    .height(if vertical { 8.0 } else { 16.0 })
                    .width(if vertical { 16.0 } else { 8.0 })
                    .radius(move || c.get().radius.xs)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .background(move || c.get().card)
                    .icon_size(8.0)
                    .text_color(move || c.get().fg_subtle)
                    .child(
                        div()
                            .rotate(if vertical { 90.0 } else { 0.0 })
                            .child(icon(Icon::GripVertical)),
                    )
            },
        ));
    splitter.handle(control, index, availability, focus).aria_label(label)
}
