//! Sonner (`ui/sonner`): toasts, as vue-sonner draws them with shadcn's
//! colours. As there, [`toaster`] is placed once (`<Toaster />`) and holds
//! the toasts, rendering them in the window's bottom-right corner, the newest
//! in front and up to two peeking behind it, spread out while the pointer is
//! over them; [`toast()`] and the functions of [`toast`](mod@toast) raise them from
//! anywhere (`toast('…')`, `toast.success('…')`), going to the toaster
//! mounted last. A toast rises in as it comes, sinks out as it goes, and
//! slides between front and behind.
//!
//! Each toast leaves after 4 seconds (a loading toast stays until it is
//! updated); the countdowns pause together while the pointer is over the
//! stack (which spreads it out), while the keyboard's focus is in it, or
//! while a toast is pressed, or while the window is not focused, and resume
//! from the time they had left. Escape on a toast, or a swipe toward the edge
//! the toaster is at ([`ToasterPosition`]), takes it away;
//! Alt+T focuses the stack (vue-sonner's hotkey). The store and its countdowns are `primitives::toast`'s
//! (`Toaster`): unmounted, the toaster cancels them. This module draws them.

#[expect(
    clippy::disallowed_types,
    reason = "the toasters mounted, added and taken out only as each mounts and unmounts (`gui::while_mounted`)"
)]
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gui::events::{Key, Modifiers};
use gui::layout::engine::{Anchor, Edge, Offset};
use gui::prelude::*;
use gui::style::Calc;
use gui::{Animation, Div, Easing, Element, Icon, Positioning, Properties, deferred, div, icon};
use primitives::toast::{
    Announcement, Hotkey, Sensitivity, ShowOptions, Spoken, SwipeWay, ToastStatus, Toaster, ToasterOptions,
};

pub use primitives::toast::{Lifetime, ToastId};

use crate::focus::StateLook;
use crate::spinner::spinner;
use crate::theme::{ColorRole, use_theme};

/// vue-sonner's `TOAST_LIFETIME`.
const LIFETIME: Duration = Duration::from_millis(4000);
/// vue-sonner's `TOAST_WIDTH`, in pixels.
const WIDTH: f32 = 356.0;
/// vue-sonner's `GAP`: between spread-out toasts, and how far each one
/// behind the front peeks out above it.
const GAP: f32 = 14.0;
/// vue-sonner's `VISIBLE_TOASTS_AMOUNT`.
const VISIBLE: usize = 3;
/// vue-sonner's `VIEWPORT_OFFSET`, in pixels.
const OFFSET: f32 = 24.0;
/// How much narrower each toast behind the front is (`scale(1 - n * 0.05)`).
const SHRINK: f32 = 0.05;

/// Which icon a toast carries (`toast()`, `toast.success()`, …).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ToastKind {
    /// Uses the preset’s standard toast kind treatment.
    #[default]
    Default,
    /// Marks the notification as a successful operation.
    Success,
    /// Marks the notification as informational.
    Info,
    /// Marks the notification as requiring attention.
    Warning,
    /// Indicates that the operation failed.
    Error,
    /// A spinner; the toast stays until it is updated.
    Loading,
}

/// A button on a toast that runs `on_click` and then dismisses the toast;
/// its label, never blank, is what it shows and what it is read as.
#[derive(Clone)]
#[non_exhaustive]
pub struct ToastAction {
    /// Label presented for the toast action.
    pub label: Spoken,
    /// Runs when the user activates the toast action.
    pub on_click: gui::Callback<()>,
}

impl ToastAction {
    /// Creates the toast action from its required fields.
    #[must_use]
    pub fn new(label: Spoken, on_click: gui::Callback<()>) -> Self {
        Self { label, on_click }
    }
    setters!(
        label: Spoken,
        on_click: gui::Callback<()>,
    );
}

/// What a toast says under its title: vue-sonner's `description`, a
/// string or a component.
#[derive(Clone)]
pub enum ToastDescription {
    /// Displays a plain-text description below the title.
    Text(String),
    /// Builds custom description content when the notification is shown or updated.
    View(Rc<dyn Fn() -> Element>),
}

/// A toast's own styles over the toaster's: vue-sonner's per-toast `class`
/// and `style`.
pub type ToastClass = Rc<dyn Fn(gui::Style) -> gui::Style>;

/// What a toast says.
#[derive(Clone)]
#[non_exhaustive]
pub struct Toast {
    /// Selects the notification’s status treatment.
    pub kind: ToastKind,
    /// Heading shown in the notification.
    pub title: String,
    /// Optional supporting content below the notification title.
    pub description: Option<ToastDescription>,
    /// Optional control displayed alongside the notification.
    pub action: Option<ToastAction>,
    /// Optional transformation applied to the toast node.
    pub class: Option<ToastClass>,
    /// How long it stays (sonner's `duration`); a loading one stays whatever this says.
    pub lifetime: Lifetime,
}

impl Toast {
    setters!(
        kind: ToastKind,
        title: String,
        lifetime: Lifetime,
    );
}

impl Toast {
    /// A plain toast saying `title`.
    #[must_use]
    pub fn new(kind: ToastKind, title: impl Into<String>) -> Self {
        Self {
            kind,
            title: title.into(),
            description: None,
            action: None,
            class: None,
            lifetime: Lifetime::Toaster,
        }
    }

    /// Supplies secondary text describing the component.
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(ToastDescription::Text(description.into()));
        self
    }

    /// A description drawn by `view` (vue-sonner's `description: h(...)`).
    #[must_use]
    pub fn description_view(mut self, view: impl Fn() -> Element + 'static) -> Self {
        self.description = Some(ToastDescription::View(Rc::new(view)));
        self
    }

    /// Style this toast after the toaster's (`class: 'flex flex-col gap-2'`).
    #[must_use]
    pub fn class(mut self, class: impl Fn(gui::Style) -> gui::Style + 'static) -> Self {
        self.class = Some(Rc::new(class));
        self
    }

    /// A button labelled `label` that runs `on_click`, then dismisses the
    /// toast. A blank label is refused: the toast gets no action, and a
    /// debug build reports where it was asked for (reka throws on an
    /// action with no `altText`; a button that shows nothing and is read as
    /// nothing is no action).
    #[must_use]
    #[track_caller]
    pub fn action(mut self, label: impl Into<String>, on_click: impl Into<gui::Callback<()>>) -> Self {
        let label = label.into();
        let on_click = on_click.into();
        match Spoken::new(label) {
            Some(label) => {
                self.action = Some(ToastAction { label, on_click });
            }
            None => {
                if cfg!(debug_assertions) {
                    eprintln!(
                        "shadcn: a toast action asked for at {} has a blank label: it is refused, its handler not attached.",
                        std::panic::Location::caller()
                    );
                }
            }
        }
        self
    }
}

impl Toast {
    /// How the toaster shows it: read politely (vue-sonner's `<section
    /// aria-live="polite">`), its title, its description's text and its
    /// action; a loading one stays.
    fn show_options(&self) -> ShowOptions {
        let mut announcement = Announcement::new().text(self.title.clone());
        if let Some(ToastDescription::Text(d)) = &self.description {
            announcement = announcement.text(d.clone());
        }
        if let Some(a) = &self.action {
            announcement = announcement.action(&a.label);
        }
        ShowOptions::default()
            .sensitivity(Sensitivity::Background)
            .lifetime(self.lifetime)
            .status(match self.kind {
                ToastKind::Loading => ToastStatus::Loading,
                ToastKind::Success => ToastStatus::Success,
                ToastKind::Error => ToastStatus::Error,
                ToastKind::Default | ToastKind::Info | ToastKind::Warning => ToastStatus::Plain,
            })
            .anchor(None)
            .announcement(announcement)
    }
}

impl From<&str> for Toast {
    fn from(title: &str) -> Self {
        Self::new(ToastKind::Default, title)
    }
}

impl From<String> for Toast {
    fn from(title: String) -> Self {
        Self::new(ToastKind::Default, title)
    }
}

gui::engine_local! {
    /// The toasters mounted, by the order they mounted in: [`toast()`] goes
    /// to the last.
    #[expect(clippy::disallowed_types, reason = "the toasters mounted, added and taken out only as each mounts and unmounts (`gui::while_mounted`)")]
    /// Each by handle (ADR-0034 S7): a store is engine handles alone, so
    /// nothing changes through the handle; a check's insert or forget is
    /// its own.
    [Fork(log)] static TOASTERS: RefCell<gui::engine::ForkMap<u64, gui::engine::AppHandle<Store>>> = RefCell::default();
}

/// The toasters' places in that order, increasing on a thread.
static MOUNTED: gui::engine::IdKind = gui::engine::IdKind::new("sonner toaster");
/// The toasts' ids.
static NEXT: gui::engine::IdKind = gui::engine::IdKind::new("sonner toast");

/// The toasts a [`toaster`] holds, newest first. Made in its setup.
#[derive(Clone, Copy, PartialEq)]
struct Store {
    toasts: Toaster<Toast>,
    /// The toast rows mounted, leaving ones included: the stack stays
    /// while one plays its exit (D486), as sonner keeps a deleted toast in
    /// its list until it unmounts.
    rows: gui::Signal<usize>,
}

impl Store {
    fn last() -> Option<Self> {
        TOASTERS.with_borrow(|t| t.iter().max_by_key(|(n, _)| **n).map(|(_, s)| **s))
    }

    /// Show `toast` as `id`, in front of the others, or in place of the
    /// toast `id` it updates, its countdown started again.
    fn show(self, id: ToastId, toast: Toast) {
        let options = toast.show_options();
        self.toasts.show(id, toast, options);
    }

    /// Replace what toast `id` says, if it is shown.
    fn update(self, id: ToastId, toast: &Toast) {
        if self.toasts.with(|all| all.iter().any(|s| s.id == id)) {
            self.show(id, toast.clone());
        }
    }

    fn dismiss(self, id: ToastId) {
        self.toasts.dismiss(id);
    }
}

/// Show `toast` (a title, or a [`Toast`]) on the toaster mounted last
/// (vue-sonner's `toast('…')`); with none mounted it shows nowhere.
pub fn toast(toast: impl Into<Toast>) -> ToastId {
    let id = fresh_id();
    if let Some(store) = Store::last() {
        store.show(id, toast.into());
    }
    id
}

/// vue-sonner's `toast.success(…)` and its siblings, `toast.dismiss(id)`,
/// and updating a toast in place.
pub mod toast {
    use super::{Store, Toast, ToastId, ToastKind};

    /// `toast.success(title)`.
    pub fn success(title: impl Into<String>) -> ToastId {
        super::toast(Toast::new(ToastKind::Success, title))
    }

    /// `toast.info(title)`.
    pub fn info(title: impl Into<String>) -> ToastId {
        super::toast(Toast::new(ToastKind::Info, title))
    }

    /// `toast.warning(title)`.
    pub fn warning(title: impl Into<String>) -> ToastId {
        super::toast(Toast::new(ToastKind::Warning, title))
    }

    /// `toast.error(title)`.
    pub fn error(title: impl Into<String>) -> ToastId {
        super::toast(Toast::new(ToastKind::Error, title))
    }

    /// `toast.loading(title)`: stays until [`update`] or [`dismiss`].
    pub fn loading(title: impl Into<String>) -> ToastId {
        super::toast(Toast::new(ToastKind::Loading, title))
    }

    /// Replace what toast `id` says, in place, and restart its countdown
    /// (`toast.success(…, { id })`, how `toast.promise` turns a loading
    /// toast into its result).
    pub fn update(id: ToastId, toast: impl Into<Toast>) {
        let toast = toast.into();
        if let Some(store) = Store::last() {
            store.update(id, &toast);
        }
    }

    /// Take toast `id` off the screen (`toast.dismiss(id)`).
    pub fn dismiss(id: ToastId) {
        if let Some(store) = Store::last() {
            store.dismiss(id);
        }
    }

    /// `toast.promise(promise, { loading, success, error })`: a loading
    /// toast saying `loading` that the result sent through the returned
    /// sender, from any thread, turns into what `success` or `error` make
    /// of it, in place. With no toaster mounted it shows nowhere and there
    /// is no sender.
    pub fn promise<V: Send + 'static, E: Send + 'static>(
        loading: impl Into<String>,
        success: impl FnOnce(V) -> Toast + 'static,
        error: impl FnOnce(E) -> Toast + 'static,
    ) -> (ToastId, Option<gui::Sender<Result<V, E>>>) {
        let id = super::fresh_id();
        let sender = Store::last().map(|store| {
            let loading = Toast::new(ToastKind::Loading, loading);
            let options = loading.show_options();
            store.toasts.promise(id, (loading, options), move |result| {
                let toast = match result {
                    Ok(v) => success(v),
                    Err(e) => error(e),
                };
                let options = toast.show_options();
                (toast, options)
            })
        });
        (id, sender)
    }
}

/// The next toast's id.
fn fresh_id() -> ToastId {
    ToastId::new(gui::engine::unique_id(&NEXT))
}

/// Where the toaster holds its toasts (`<Toaster position="…" />`).
/// At the top, the newest toast is the topmost, the ones behind peek out
/// below it and toasts come in from above; at the bottom, the other way up.
/// A toast is swiped away toward the edge it is at: in the middle up or down,
/// in a corner to its side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ToasterPosition {
    /// The window's top-left corner.
    TopLeft,
    /// The middle of the window's top edge.
    TopCenter,
    /// The window's top-right corner.
    TopRight,
    /// The window's bottom-left corner.
    BottomLeft,
    /// The middle of the window's bottom edge.
    BottomCenter,
    /// The window's bottom-right corner (vue-sonner's default).
    #[default]
    BottomRight,
}

impl ToasterPosition {
    /// Whether the toasts hang from the window's top edge.
    fn top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopCenter | Self::TopRight)
    }

    /// The way its toasts are swiped away.
    fn swipe(self) -> SwipeWay {
        match self {
            Self::TopCenter => SwipeWay::Up,
            Self::BottomCenter => SwipeWay::Down,
            Self::TopLeft | Self::BottomLeft => SwipeWay::Left,
            Self::TopRight | Self::BottomRight => SwipeWay::Right,
        }
    }

    /// The overlay anchor, `OFFSET` in from the edges it touches, or from
    /// what the system draws over them ([`gui::environment::safe_area`]).
    fn anchor(self) -> Anchor {
        let (start, end, centre) = (
            Edge::Start(Offset::px(OFFSET)),
            Edge::End(Offset::px(OFFSET)),
            Edge::Center(Offset::px(0.0)),
        );
        let x = match self {
            Self::TopLeft | Self::BottomLeft => start,
            Self::TopCenter | Self::BottomCenter => centre,
            Self::TopRight | Self::BottomRight => end,
        };
        Anchor {
            x,
            y: if self.top() { start } else { end },
        }
    }
}

/// The toaster (`<Toaster />`): the toasts over the window's bottom-right
/// corner, nothing while there are none. Place it once, last in the window's
/// tree; [`toast()`] goes to the one mounted last.
#[must_use]
pub fn toaster() -> Element {
    toaster_at(ToasterPosition::default())
}

/// The toaster at `position` (`<Toaster position="…" />`); otherwise as
/// [`toaster`].
#[must_use]
pub fn toaster_at(position: ToasterPosition) -> Element {
    gui::component::show(
        || true,
        move || {
            let store = Store {
                toasts: Toaster::new(
                    ToasterOptions::default()
                        .duration(Some(LIFETIME))
                        .swipe(position.swipe())
                        .hotkey(
                            Hotkey::default()
                                .key(Key::Character("t".into()))
                                .modifiers(Modifiers::default().alt(true)),
                        ),
                ),
                rows: gui::Signal::labeled("toast rows mounted", 0),
            };
            // In the toasters while mounted: a setup never pushes into the
            // shared list (one that never mounts, a cold re-render's, leaves it).
            gui::while_mounted(move || {
                let n = gui::engine::unique_id(&MOUNTED);
                TOASTERS.with_borrow_mut(|t| t.replace(n, gui::engine::AppHandle::new(std::rc::Rc::new(store))));
                move || {
                    TOASTERS.try_with(|t| t.with_mut(|t| t.forget(&n))).ok();
                }
            });
            // Shown while a toast is listed, then until the last one leaving
            // has played its exit and unmounted (an exit is local to its
            // block, D486): sonner's list holds a deleted toast until it
            // unmounts (`if (!filteredToasts.length) return null`). The rows
            // are read only once the list is empty, so a row mounting does
            // not run this again.
            gui::component::show(
                move || store.toasts.with(|all| !all.is_empty()) || store.rows.get() > 0,
                move || stack(store, position),
            )
        },
    )
    .into_element()
}

/// The primitive increments the revision for every edit to the content.
#[derive(Clone)]
struct ToastRow {
    id: ToastId,
    revision: u64,
    index: usize,
    content: Toast,
}
impl PartialEq for ToastRow {
    fn eq(&self, other: &Self) -> bool {
        (self.id, self.revision, self.index) == (other.id, other.revision, other.index)
    }
}
impl Eq for ToastRow {}
type ToastItem = gui::component::Row<ToastRow, ToastId>;

/// What `store` shows.
fn stack(store: Store, position: ToasterPosition) -> Element {
    // Away from the edge the toasts hang from: down from the top, up from the bottom.
    let away = if position.top() { 1.0 } else { -1.0 };
    let theme = use_theme();
    let design = crate::use_design();
    // A finger on a toast spreads nothing: what it presses would move away.
    let expanded = move || store.toasts.region_interaction().pointed();
    let heights = gui::Signal::labeled("visible toast heights", Vec::<(ToastId, f32)>::new());
    let height_of = move |id| heights.with(|h| h.iter().find(|(key, _)| *key == id).map(|&(_, h)| h));
    let spread = move |count| {
        store.toasts.with(|all| {
            all.iter()
                .take(count)
                .map(|toast| height_of(toast.id).unwrap_or_default() + GAP)
                .sum::<f32>()
        })
    };
    let rows = gui::component::each(
        move || {
            store.toasts.with(|all| {
                all.iter()
                    .take(VISIBLE)
                    .enumerate()
                    .rev()
                    .map(|(index, s)| ToastRow {
                        id: s.id,
                        revision: s.updates,
                        index,
                        content: s.content.clone(),
                    })
                    .collect()
            })
        },
        |item| item.id,
        move |row| {
            // Counted while mounted: a leaving row is counted until its exit
            // ends and it unmounts.
            gui::while_mounted(move || {
                store.rows.update(|n| *n = n.saturating_add(1));
                move || store.rows.update(|n| *n = n.saturating_sub(1))
            });
            let depth = move || {
                if expanded() {
                    0.0
                } else {
                    match row.with_item(|item| item.index) {
                        0 => 0.0,
                        1 => 1.0,
                        _ => 2.0,
                    }
                }
            };
            // The stack places its item after the toast has styled its own surface.
            let id = row.key();
            let style = gui::Computed::new(move || {
                // The expanded slot is layout geometry: a 53.5 px card plus
                // the gap must advance 67.5 px even on a 1x display.
                let slot_offset = if expanded() {
                    spread(row.with_item(|r| r.index))
                } else {
                    0.0
                };
                let swiped = store.toasts.swipe_offset(id);
                let (x, y) = swiped.unwrap_or_default();
                let style = toast_style(theme, design, swiped, away)
                    .top(away * slot_offset)
                    .translate_x(Calc::px(x))
                    .translate_y(Calc::px(away * GAP * depth() + y))
                    .scale(1.0 - SHRINK * depth());
                match row.with_item(|item| item.content.class.clone()) {
                    Some(class) => class(style),
                    None => style,
                }
            });
            let body = div()
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    if heights.with_untracked(|h| h.contains(&(id, b.height))) {
                        return;
                    }
                    let visible = store
                        .toasts
                        .with(|all| all.iter().take(VISIBLE).map(|t| t.id).collect::<Vec<_>>());
                    heights.update(|h| {
                        h.retain(|(key, _)| *key != id && visible.contains(key));
                        h.push((id, b.height));
                    });
                })
                .child(toast_pieces(store, row, depth))
                .into_element()
                .restyle(move |_| natural_body(style.get()));
            let surface = store
                .toasts
                .toast(div(), id)
                .named("toast")
                .key(id.get())
                .child(body)
                .into_element()
                .restyle(move |_| {
                    let mut card = style.get();
                    if card.display == Display::None {
                        return card;
                    }
                    if row.with_item(|r| r.index != 0) {
                        let source = if expanded() {
                            Some(id)
                        } else {
                            store.toasts.with(|all| all.first().map(|r| r.id))
                        };
                        if let Some(height) = source.and_then(height_of) {
                            card.height = px(height);
                        }
                        card = card
                            .min_height(Length::Auto)
                            .max_height(Length::Auto)
                            .overflow(Overflow::Hidden);
                    }
                    card.display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .align_items(Align::Stretch)
                        .justify_content(Justify::Start)
                        .padding(0.0)
                });
            div().grid_row_start(1).grid_column_start(1).width(WIDTH).child(surface)
        },
    );
    let stack = store
        .toasts
        .region(
            div().named("toaster").position(Position::Relative).width(WIDTH),
            "Notifications alt+T",
        )
        // All tracks share one cell, aligned to the edge the toasts hang
        // from. While gathered, grid sizes it to the front toast without a
        // second binding run on open.
        .display(Display::Grid)
        .align_content(if position.top() { Justify::Start } else { Justify::End })
        .align_items(if position.top() { Align::Start } else { Align::End })
        .height(move || {
            if expanded() {
                px(spread(VISIBLE) - GAP)
            } else {
                Length::Auto
            }
        })
        .child(rows);
    // Within what the system leaves free of the window: clear of a phone's
    // status bar, cutout and home indicator.
    let safe = |side: fn(gui::Edges<f32>) -> f32| move || gui::environment::safe_area().map_or(0.0, side);
    let corner = gui::stack(|slots| {
        slots.overlay(position.anchor(), stack);
    })
    .named("toaster-viewport")
    .size(pct(100.0))
    .pass_through();
    let free = div()
        .size(pct(100.0))
        .padding_top(safe(|e| e.top))
        .padding_right(safe(|e| e.right))
        .padding_bottom(safe(|e| e.bottom))
        .padding_left(safe(|e| e.left))
        .pass_through()
        .child(corner);
    deferred(Positioning::Fill, free).into_element()
}

/// The surface every toast has; it comes in from, and goes out to, the
/// edge it hangs from (`away` points from that edge into the window). One
/// `swiped` by a pointer is where the pointer has it, and let go it leaves by
/// its own size from there (sonner's `swipe-out-*`).
fn toast_style(
    t: crate::theme::ThemeHandle,
    design: crate::DesignHandle,
    swiped: Option<(f32, f32)>,
    away: f32,
) -> gui::Style {
    let on_by_its_size = |px: f32| Calc {
        fraction: px.signum(),
        ..Calc::px(px)
    };
    let out = match swiped {
        Some((x, _)) if x != 0.0 => Slide::X(on_by_its_size(x)),
        Some((_, y)) if y != 0.0 => Slide::Y(on_by_its_size(y)),
        _ => Slide::Y(Calc::fraction(-away)),
    };
    // The duration stays while it is held: its exit takes it too.
    let moves = if swiped.is_some() {
        Properties::NONE
    } else {
        Properties::TRANSFORM
    };
    gui::Style::default()
        .background(t.color(ColorRole::Popover))
        .text_color(t.color(ColorRole::PopoverForeground))
        .border(1.0)
        .border_color(t.color(ColorRole::Border))
        .radius(t.corner(design.toast().corner))
        .shadow(t.shadow(design.elevation().popup.shadow))
        .transition(moves | Properties::OPACITY | Properties::HEIGHT | Properties::INSET)
        .duration_ms(400.0)
        .ease(Easing::EASE)
        .animation(Animation::enter().slide(Slide::Y(Calc::fraction(-away))).fade(0.0))
        .exit_animation(Animation::exit().slide(out).fade(0.0).iterations(Some(0.5)))
        .inset(0.0)
        .width(WIDTH)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .padding(16.0)
        .text_size(13.0)
        .line_height(13.0 * 1.5)
}

/// Lay out the content with the card's padding, border and app-defined layout, independently
/// of the animated shell. Its transparent border overlaps the shell's painted border.
fn natural_body(card: gui::Style) -> gui::Style {
    let b = card.border_widths;
    let mut body = gui::Style::default()
        .display(card.display)
        .flex_direction(card.flex_direction)
        .flex_wrap(card.flex_wrap)
        .flex_shrink(0.0)
        .padding(card.padding)
        .border(b)
        .border_color(gui::Color::TRANSPARENT)
        .margin_left(-b.left)
        .margin_right(-b.right)
        .margin_top(-b.top)
        .margin_bottom(-b.bottom)
        .row_gap(card.row_gap)
        .column_gap(card.column_gap)
        .height(card.height)
        .min_height(card.min_height)
        .max_height(card.max_height);
    body.align_items = card.align_items;
    body.align_content = card.align_content;
    body.justify_items = card.justify_items;
    body.justify_content = card.justify_content;
    body.grid_columns = card.grid_columns;
    body.grid_rows = card.grid_rows;
    body.grid_auto_rows = card.grid_auto_rows;
    body.grid_auto_flow = card.grid_auto_flow;
    body.aspect_ratio = card.aspect_ratio;
    body
}

/// Parts that have independent identities as a notification is edited.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ToastPiece {
    Icon(ToastKind),
    Message(Description),
    Action,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Description {
    Absent,
    Text,
    View(u64),
}

fn toast_pieces(store: Store, row: ToastItem, depth: impl Fn() -> f32 + Copy + 'static) -> Element {
    let t = use_theme();
    let id = row.key();
    let part = move |d: Div| {
        d.transition(Properties::OPACITY)
            .duration_ms(400.0)
            .ease(Easing::EASE)
            .opacity(move || if depth() > 0.0 { 0.0 } else { 1.0 })
    };
    let pieces = gui::component::each(
        move || {
            row.with_item(|r| {
                let mut parts = Vec::with_capacity(3);
                if r.content.kind != ToastKind::Default {
                    parts.push(ToastPiece::Icon(r.content.kind));
                }
                parts.push(ToastPiece::Message(match &r.content.description {
                    None => Description::Absent,
                    Some(ToastDescription::Text(_)) => Description::Text,
                    Some(ToastDescription::View(_)) => Description::View(r.revision),
                }));
                if r.content.action.is_some() {
                    parts.push(ToastPiece::Action);
                }
                parts
            })
        },
        |p| *p,
        move |item| match item.key() {
            ToastPiece::Icon(kind) => {
                let glyph = match kind {
                    ToastKind::Success => icon(Icon::CircleCheck),
                    ToastKind::Info => icon(Icon::Info),
                    ToastKind::Warning => icon(Icon::TriangleAlert),
                    ToastKind::Error => icon(Icon::OctagonX),
                    ToastKind::Loading => spinner(),
                    ToastKind::Default => return Element::Empty,
                };
                part(
                    div()
                        .named("toast-icon")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .size(16.0)
                        .flex_shrink(0.0)
                        .margin_left(-3.0)
                        .margin_right(4.0)
                        .child(glyph),
                )
                .into_element()
            }
            ToastPiece::Message(description) => {
                let desc = match description {
                    Description::Absent => None,
                    Description::Text => Some(
                        gui::text_bound(move || {
                            row.with_item(|r| match &r.content.description {
                                Some(ToastDescription::Text(s)) => s.clone(),
                                _ => String::new(),
                            })
                        })
                        .into_element(),
                    ),
                    Description::View(_) => match row.item_untracked().content.description {
                        Some(ToastDescription::View(view)) => Some(view()),
                        _ => None,
                    },
                }
                .map(|content| {
                    div()
                        .named("toast-description")
                        .font_weight(400)
                        .line_height(18.2)
                        .text_color(t.bind_ink(crate::theme::Tone::role(ColorRole::MutedForeground)))
                        .child(content)
                });
                part(
                    // Shrinks below its longest word (a flex item's min-width is that word otherwise), so a long
                    // description wraps and the action keeps its width.
                    div()
                        .named("toast-content")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .min_width(0.0)
                        .row_gap(2.0)
                        .child(
                            gui::text_bound(move || row.with_item(|r| r.content.title.clone()))
                                .named("toast-title")
                                .font_weight(500)
                                .line_height(LineHeight::Relative(1.5)),
                        )
                        .child(desc),
                )
                .into_element()
            }
            ToastPiece::Action => {
                let Some(action) = row.item_untracked().content.action else {
                    return Element::Empty;
                };
                let label = move || {
                    row.with_item(|r| {
                        r.content
                            .action
                            .as_ref()
                            .map_or_else(String::new, |a| a.label.as_str().to_owned())
                    })
                };
                let button = div()
                    .named("toast-action")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .flex_shrink(0.0)
                    .margin_left(Length::Auto)
                    .height(24.0)
                    .padding_x(8.0)
                    .radius(4.0)
                    .text_size(12.0)
                    .line_height(16.0)
                    .font_weight(500)
                    .background(t.bind_ink(crate::theme::Tone::role(ColorRole::PopoverForeground)))
                    .text_color(t.bind_ink(crate::theme::Tone::role(ColorRole::Popover)))
                    .cursor(Cursor::Pointer)
                    .with_interaction(|d, i| {
                        d.ring(move || i.focus_visible().then(|| Ring::new(2.0, t.color(ColorRole::Ring))))
                            .dim_touched(i, 1.0)
                    });

                let button = store
                    .toasts
                    .action(button, id, &action.label, move |()| {
                        let callback = row.item_untracked().content.action.map(|a| a.on_click);
                        if let Some(f) = callback {
                            f.call(());
                        }
                    })
                    .aria_label(label)
                    .child(gui::text_bound(label));
                part(button).into_element()
            }
        },
    );
    pieces.into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_center_hangs_the_newest_toast_from_the_top_with_the_older_peeking_below() -> Result<(), gui::ScenarioError> {
        let mut scene = gui::Scenario::measuring(|| toaster_at(ToasterPosition::TopCenter), 640, 480, 1.0)?;
        scene.settle()?;
        scene.act("two", || {
            toast(Toast::new(ToastKind::Loading, "Older"));
            toast(Toast::new(ToastKind::Loading, "Newer"));
        });
        scene.settle()?;
        scene.wait(Duration::from_millis(500));
        scene.settle()?;
        let cards: Vec<_> = scene
            .last()
            .walk()
            .filter(|n| n.name == Some("toast"))
            .map(|n| n.bounds(gui::inspect::OUTSIDE))
            .collect();
        let [back, front] = cards.as_slice() else {
            panic!("expected two toasts")
        };
        assert_eq!(front.y, OFFSET);
        assert_eq!(front.x + front.width / 2.0, 320.0);
        assert_eq!(back.y - front.y, GAP);
        Ok(())
    }

    /// On a phone the stack is as far from the status bar, the home indicator and a cutout at the side as it is
    /// from the edges of a window that has none.
    #[test]
    fn every_position_clears_what_the_system_draws_over_the_window() -> Result<(), gui::ScenarioError> {
        use ToasterPosition::{BottomCenter, BottomLeft, BottomRight, TopCenter, TopLeft, TopRight};
        let upright = gui::Edges {
            top: 59.0,
            right: 0.0,
            bottom: 34.0,
            left: 0.0,
        };
        let on_its_side = gui::Edges {
            top: 0.0,
            right: 59.0,
            bottom: 21.0,
            left: 59.0,
        };
        for position in [TopLeft, TopCenter, TopRight, BottomLeft, BottomCenter, BottomRight] {
            let mut scene = gui::Scenario::measuring(move || toaster_at(position), 390, 844, 1.0)?;
            scene.settle()?;
            scene.act("one", || {
                toast(Toast::new(ToastKind::Loading, "Could not open the file"));
            });
            for (size, edges) in [
                ((390_u16, 844_u16), None),
                ((390, 844), Some(upright)),
                ((844, 390), Some(on_its_side)),
                ((844, 390), None),
            ] {
                scene.resize(size.0.into(), size.1.into())?;
                scene.insets(edges, 0.0);
                scene.settle()?;
                scene.wait(Duration::from_millis(500));
                scene.settle()?;
                let b = scene
                    .last()
                    .walk()
                    .find(|n| n.name == Some("toast"))
                    .map(|n| gui::testing::window_bounds(scene.last(), n))
                    .expect("a toast");
                let (width, height) = (f32::from(size.0), f32::from(size.1));
                let e = edges.unwrap_or_default();
                let y = if position.top() {
                    b.y - e.top
                } else {
                    height - e.bottom - b.bottom()
                };
                assert_eq!(y, OFFSET, "{position:?} {edges:?}");
                let x = match position {
                    TopLeft | BottomLeft => b.x - e.left - OFFSET,
                    TopRight | BottomRight => width - e.right - b.right() - OFFSET,
                    TopCenter | BottomCenter => b.x + b.width / 2.0 - width / 2.0,
                };
                assert_eq!(x, 0.0, "{position:?} {edges:?}");
            }
        }
        Ok(())
    }

    /// A finger's swipe toward the edge takes a toast away, a flick short of 50 px too; it leaves from where it was
    /// let go, and a tap does not keep it past its time.
    #[test]
    fn a_finger_swipes_a_top_center_toast_up_and_a_tap_does_not_hold_it() -> Result<(), gui::ScenarioError> {
        use gui::window::Input;
        use gui::{PointerKind, TouchEvent, TouchPhase};
        const STATUS_BAR: f32 = 59.0;
        const TOP: f32 = STATUS_BAR + OFFSET;
        let card = |s: &gui::Scenario| {
            s.last()
                .walk()
                .find(|n| n.name == Some("toast"))
                .map(|n| gui::testing::window_bounds(s.last(), n).y)
        };
        // Each finger goes from the toast by these steps, 16 ms apart, and lifts.
        let swiped = |steps: &[(f32, f32)]| -> Result<gui::Scenario, gui::ScenarioError> {
            let mut scene = gui::Scenario::measuring(|| toaster_at(ToasterPosition::TopCenter), 390, 844, 1.0)?;
            scene.play_motion();
            scene.insets(
                Some(gui::Edges {
                    top: STATUS_BAR,
                    ..gui::Edges::default()
                }),
                0.0,
            );
            scene.settle()?;
            scene.act("notify", || {
                toast::error("Could not open the file");
            });
            scene.settle()?;
            scene.wait(Duration::from_millis(500));
            scene.settle()?;
            let (mut x, mut y) = (195.0, TOP + 26.0);
            let touch = |scene: &mut gui::Scenario, phase, x, y| {
                scene.send(Input::Touch(TouchEvent::for_test(1, PointerKind::Touch, phase, x, y)));
                scene.settle()
            };
            touch(&mut scene, TouchPhase::Started, x, y)?;
            for (dx, dy) in steps {
                (x, y) = (x + dx, y + dy);
                scene.wait(Duration::from_millis(16));
                touch(&mut scene, TouchPhase::Moved, x, y)?;
            }
            touch(&mut scene, TouchPhase::Ended, x, y)?;
            Ok(scene)
        };
        for steps in [3_u8, 7] {
            let mut scene = swiped(&vec![(0.0, -10.0); usize::from(steps)])?;
            let let_go = TOP - 10.0 * f32::from(steps);
            assert_eq!(card(&scene), Some(let_go), "it is where the finger left it");
            scene.wait(Duration::from_millis(100));
            scene.settle()?;
            let leaving = card(&scene);
            assert!(
                leaving.is_some_and(|y| y < let_go),
                "it goes on up from {let_go} as it leaves: {leaving:?}"
            );
            scene.wait(Duration::from_millis(150));
            scene.settle()?;
            scene.settle()?;
            assert_eq!(card(&scene), None);
        }
        let mut sideways = swiped(&[(10.0, 0.0); 7])?;
        sideways.wait(Duration::from_millis(300));
        sideways.settle()?;
        assert_eq!(card(&sideways), Some(TOP), "sideways is no way out");
        let mut tapped = swiped(&[])?;
        tapped.wait(LIFETIME);
        tapped.settle()?;
        tapped.wait(Duration::from_millis(250));
        tapped.settle()?;
        tapped.settle()?;
        assert_eq!(card(&tapped), None, "a tap does not hold it");
        Ok(())
    }

    #[test]
    fn tall_back_toast_peeks_then_grows_to_fit_its_description() -> Result<(), gui::ScenarioError> {
        let mut scene = gui::Scenario::measuring(toaster, 640, 480, 1.0)?;
        scene.settle()?;
        scene.act("tall then short", || {
            toast(Toast::new(ToastKind::Loading, "Tall").description_view(|| div().height(140.0).into_element()));
            toast(Toast::new(ToastKind::Loading, "Short"));
        });
        scene.settle()?;
        scene.wait(Duration::from_millis(500));
        scene.settle()?;
        let cards = |s: &gui::Scenario| {
            s.last()
                .walk()
                .filter(|n| n.name == Some("toast"))
                .map(|n| n.bounds(gui::inspect::OUTSIDE))
                .collect::<Vec<_>>()
        };
        let gathered = cards(&scene);
        let [back, front] = gathered.as_slice() else {
            panic!("expected two toasts")
        };
        assert_eq!(front.y - back.y, GAP);
        assert_eq!(front.height, back.height);
        scene.play_motion();
        scene.hover(front.x + 30.0, front.bottom() - 20.0);
        scene.settle()?;
        assert_eq!(cards(&scene), gathered);
        scene.wait(Duration::from_millis(100));
        scene.settle()?;
        let midway = cards(&scene)[0].height;
        scene.wait(Duration::from_millis(300));
        scene.settle()?;
        let expanded = cards(&scene);
        assert!(back.height < midway && midway < expanded[0].height);
        assert!(expanded[0].height > 140.0);
        assert_eq!(expanded[0].bottom() + GAP, front.y);
        scene.leave();
        scene.settle()?;
        scene.wait(Duration::from_millis(400));
        scene.settle()?;
        assert_eq!(cards(&scene), gathered);
        Ok(())
    }

    #[test]
    fn hover_spaces_unequal_toasts_and_pauses_the_remaining_lifetime() -> Result<(), gui::ScenarioError> {
        let mut scene = gui::Scenario::measuring(toaster, 640, 480, 1.0)?;
        scene.settle()?;
        scene.act("three heights", || {
            for (title, height) in [("Oldest", 72.0), ("Middle", 96.0), ("Newest", 60.0)] {
                toast(Toast::from(title).description(title).class(move |s| s.height(height)));
            }
        });
        scene.settle()?;
        let bounds = |s: &gui::Scenario| {
            s.last()
                .walk()
                .filter(|n| n.name == Some("toast"))
                .map(|n| n.bounds(gui::inspect::OUTSIDE))
                .collect::<Vec<_>>()
        };
        let opacity = |s: &gui::Scenario| {
            s.last()
                .walk()
                .filter(|n| n.name == Some("toast-content"))
                .map(|n| n.look.opacity)
                .collect::<Vec<_>>()
        };
        let gathered = bounds(&scene);
        assert_eq!(gathered.len(), 3);
        assert_eq!(opacity(&scene), [0.0, 0.0, 1.0]);
        assert_eq!(gathered[2].bottom(), 480.0 - OFFSET);
        scene.wait(Duration::from_secs(1));
        scene.hover(gathered[2].x + 30.0, gathered[2].bottom() - 20.0);
        scene.settle()?;
        scene.wait(LIFETIME);
        scene.settle()?;
        let expanded = bounds(&scene);
        assert_eq!(opacity(&scene), [1.0; 3]);
        assert_eq!(expanded[2], gathered[2]);
        assert_eq!(
            expanded.iter().map(|b| b.height).collect::<Vec<_>>(),
            [72.0, 96.0, 60.0]
        );
        for pair in expanded.windows(2) {
            assert_eq!(pair[0].bottom() + GAP, pair[1].y);
            assert_eq!(pair[0].x, pair[1].x);
        }
        scene.leave();
        scene.settle()?;
        assert_eq!(bounds(&scene), gathered);
        scene.wait(Duration::from_millis(2999));
        scene.settle()?;
        assert_eq!(bounds(&scene).len(), 3);
        scene.wait(Duration::from_millis(1));
        scene.settle()?;
        assert!(bounds(&scene).is_empty());
        Ok(())
    }

    #[test]
    fn hover_spreads_the_same_toasts_and_keeps_focus_on_the_action() -> Result<(), gui::ScenarioError> {
        let mut scene = gui::Scenario::measuring(toaster, 640, 480, 1.0)?;
        scene.settle()?;
        scene.act("notify", || {
            toast(Toast::new(ToastKind::Loading, "First"));
            toast(Toast::new(ToastKind::Loading, "Second").action("Stop", |()| {}));
        });
        scene.settle()?;
        let bounds = |s: &gui::Scenario| {
            s.last()
                .walk()
                .find(|n| n.name == Some("toaster"))
                .expect("region")
                .bounds(gui::inspect::OUTSIDE)
        };
        let gathered = bounds(&scene);
        assert_eq!(
            (gathered.x + gathered.width, gathered.y + gathered.height),
            (640.0 - OFFSET, 480.0 - OFFSET)
        );
        for _ in 0..5 {
            scene.press(gui::NamedKey::Tab, Modifiers::default());
            scene.settle()?;
            let focus = scene.read(gui::focus::focused);
            let tree = gui::access::tree(scene.last(), focus, 1.0, "w", &mut gui::text::TextSystem::new());
            if tree
                .nodes
                .iter()
                .any(|(id, n)| *id == tree.focus && n.label() == Some("Stop"))
            {
                break;
            }
        }
        let focus = scene.read(gui::focus::focused);
        let tree = gui::access::tree(scene.last(), focus, 1.0, "w", &mut gui::text::TextSystem::new());
        assert!(
            tree.nodes
                .iter()
                .any(|(id, n)| *id == tree.focus && n.label() == Some("Stop"))
        );
        let before = gui::component::stats();
        let rows = gui::component::structure_stats();
        for expand in [true, false] {
            if expand {
                scene.hover(gathered.x + gathered.width / 2.0, gathered.y + gathered.height / 2.0);
            } else {
                scene.leave();
            }
            scene.settle()?;
            let current = bounds(&scene);
            if expand {
                assert!(current.height >= gathered.height + GAP);
            } else {
                assert_eq!(current, gathered);
            }
            let after = gui::component::stats();
            let kept = gui::component::structure_stats();
            assert_eq!((after.setups, after.unmounts), (before.setups, before.unmounts));
            assert_eq!((kept.mounts, kept.unmounts), (rows.mounts, rows.unmounts));
            assert_eq!(scene.read(gui::focus::focused), focus);
        }
        Ok(())
    }

    #[test]
    fn gathered_custom_toasts_in_flow_share_one_cell() -> Result<(), gui::ScenarioError> {
        let mut scene = gui::Scenario::measuring(toaster, 640, 480, 1.0)?;
        scene.settle()?;
        scene.act("two custom toasts", || {
            for (title, height) in [("First", 80.0), ("Second", 60.0)] {
                toast(Toast::new(ToastKind::Default, title).class(move |s| {
                    s.position(Position::Relative)
                        .height(height)
                        .translate_y(Calc::px(0.0))
                        .scale(1.0)
                }));
            }
        });
        scene.settle()?;
        let stack = scene.last().walk().find(|n| n.name == Some("toaster")).expect("stack");
        let cell = stack.bounds(gui::inspect::OUTSIDE);
        assert_eq!(cell.height, 60.0);
        let surfaces: Vec<_> = scene
            .last()
            .walk()
            .filter(|n| n.name == Some("toast"))
            .map(|n| n.bounds(gui::inspect::OUTSIDE))
            .collect();
        assert_eq!(surfaces.len(), 2);
        for surface in surfaces {
            assert_eq!(surface.height, cell.height);
            assert_eq!((surface.x, surface.bottom()), (cell.x, cell.bottom()));
        }
        Ok(())
    }
}
