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
//! stack (which spreads it out), while focus is in it, or while a toast is
//! pressed, or while the window is not focused, and resume from the time
//! they had left. Escape on a toast, or a swipe right, takes it away;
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
    Announcement, Hotkey, Lifetime, Sensitivity, ShowOptions, Spoken, ToastStatus, Toaster, ToasterOptions,
};

pub use primitives::toast::ToastId;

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
}

impl Toast {
    setters!(
        kind: ToastKind,
        title: String,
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
            .lifetime(Lifetime::Toaster)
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

/// The toaster (`<Toaster />`): the toasts over the window's bottom-right
/// corner, nothing while there are none. Place it once, last in the window's
/// tree; [`toast()`] goes to the one mounted last.
#[must_use]
pub fn toaster() -> Element {
    gui::component::show(
        || true,
        || {
            let store = Store {
                toasts: Toaster::new(
                    ToasterOptions::default().duration(Some(LIFETIME)).hotkey(
                        Hotkey::default()
                            .key(Key::Character("t".into()))
                            .modifiers(Modifiers::default().alt(true)),
                    ),
                ),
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
            gui::component::show(move || store.toasts.with(|all| !all.is_empty()), move || stack(store))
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
fn stack(store: Store) -> Element {
    let expanded = move || store.toasts.region_interaction().hovered();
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
            let surface = toast_box(store, row, depth).into_element().restyle(move |style| {
                let depth = depth();
                let style = style
                    .position(if depth > 0.0 {
                        Position::Absolute
                    } else {
                        Position::Relative
                    })
                    .overflow(if depth > 0.0 {
                        Overflow::Hidden
                    } else {
                        Overflow::Visible
                    })
                    .translate_y(Calc::px(-GAP * depth))
                    .scale(1.0 - SHRINK * depth);
                match row.with_item(|item| item.content.class.clone()) {
                    Some(class) => class(style),
                    None => style,
                }
            });
            // In a gathered row each track occupies zero horizontal advance.
            // Its full-width box still measures a custom in-flow surface, and
            // stretch gives an absolute surface the height of the tallest one.
            div()
                .width(WIDTH)
                .flex_shrink(0.0)
                .margin_right(-WIDTH)
                .align_content(Justify::End)
                .child(surface)
        },
    );
    let stack = store
        .toasts
        .region(
            div().named("toaster").position(Position::Relative).width(WIDTH),
            "Notifications alt+T",
        )
        .display(Display::Flex)
        .flex_direction(move || {
            if expanded() {
                FlexDirection::Column
            } else {
                FlexDirection::Row
            }
        })
        .align_items(Align::Stretch)
        .row_gap(GAP)
        .child(rows);
    let end = Edge::End(Offset::px(OFFSET));
    let corner = gui::stack(|slots| {
        slots.overlay(Anchor { x: end, y: end }, stack);
    })
    .named("toaster-viewport")
    .size(pct(100.0))
    .pass_through();
    deferred(Positioning::Fill, corner).into_element()
}

/// The surface every toast has.
fn surface() -> Div {
    let t = use_theme();
    let design = crate::use_design();
    div()
        .background(t.bind_ink(crate::theme::Tone::role(ColorRole::Popover)))
        .text_color(t.bind_ink(crate::theme::Tone::role(ColorRole::PopoverForeground)))
        .border(1.0)
        .border_color(t.bind_ink(crate::theme::Tone::role(ColorRole::Border)))
        .radius(move || t.corner(design.toast()))
        .shadow(move || t.shadow(design.elevation().popup.shadow))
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

fn toast_box(store: Store, row: ToastItem, depth: impl Fn() -> f32 + Copy + 'static) -> Div {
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
                    div()
                        .named("toast-content")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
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
    let surface = store.toasts.toast(surface(), id);
    let toasts = store.toasts;
    surface
        .named("toast")
        .key(id.get())
        // Swiped, it follows the pointer, with no transition while it does
        // (vue-sonner's `--swipe-amount`, `[data-swiping=true]`).
        .translate_x(move || Calc::px(toasts.swipe_offset(id).map_or(0.0, |o| o.0)))
        // Mounting rises from below and fades in; leaving sinks and fades
        // for the 200ms before vue-sonner unmounts it (`TIME_BEFORE_UNMOUNT`),
        // half its 400ms transition.
        .transition(Properties::TRANSFORM | Properties::OPACITY)
        .duration_ms(move || if toasts.swipe_offset(id).is_some() { 0.0 } else { 400.0 })
        .ease(Easing::EASE)
        .animation(Animation::enter().slide(Slide::Y(Calc::fraction(1.0))).fade(0.0))
        .exit_animation(
            Animation::exit()
                .slide(Slide::Y(Calc::fraction(1.0)))
                .fade(0.0)
                .iterations(Some(0.5)),
        )
        .top(0.0)
        .bottom(0.0)
        .left(0.0)
        .right(0.0)
        .width(WIDTH)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .padding(16.0)
        .text_size(13.0)
        .line_height(13.0 * 1.5)
        .child(pieces)
}

#[cfg(test)]
mod tests {
    use super::*;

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
                .nodes
                .iter()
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
        let stack = scene
            .last()
            .nodes
            .iter()
            .find(|n| n.name == Some("toaster"))
            .expect("stack");
        let cell = stack.bounds(gui::inspect::OUTSIDE);
        assert_eq!(cell.height, 80.0);
        let surfaces: Vec<_> = scene
            .last()
            .nodes
            .iter()
            .filter(|n| n.name == Some("toast"))
            .map(|n| n.bounds(gui::inspect::OUTSIDE))
            .collect();
        assert_eq!(surfaces.len(), 2);
        for surface in surfaces {
            assert_eq!((surface.x, surface.bottom()), (cell.x, cell.bottom()));
        }
        Ok(())
    }
}
