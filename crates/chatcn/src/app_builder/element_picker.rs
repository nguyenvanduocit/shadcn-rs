//! Pick elements on a live preview as a design tool does: tag, name, size and padding on hover, a breadcrumb of the
//! element tree, arrow keys to walk it, and Command or Ctrl L to attach the element to the next message.
//!
//! gui has no DOM to walk, so the preview's element tree comes in as data ([`PickNode`], boxes in the preview's own
//! pixels) beside the [`Screen`] that draws it. A selection is a child index path (`0.2.1`), so it survives
//! re-renders and serializes.

use gui::component::once::{component, use_model};
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, Interaction, Key, NamedKey, Role, Signal, div, text, text_bound};

use super::glyphs;
use super::parts::{Latest, Rect, Sketch, announcer, dashed_box, glyph, row, sketch, text_button};
use crate::computer_use::Screen;
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// One element of the preview's tree.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PickNode {
    /// Its tag (`h1`, `button`).
    pub tag: String,
    /// Its friendly name (`Headline`), if it has one.
    pub name: Option<String>,
    /// Its box on the preview.
    pub rect: Rect,
    /// Its padding, top, right, bottom, left: hatched on hover.
    pub padding: [f32; 4],
    /// Its children, in paint order (a later one is on top).
    pub children: Vec<PickNode>,
}

impl PickNode {
    /// An element `tag` at `rect`.
    #[must_use]
    pub fn new(tag: impl Into<String>, rect: Rect) -> Self {
        Self {
            tag: tag.into(),
            rect,
            ..Self::default()
        }
    }

    /// Name it.
    #[must_use]
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Give it padding (top, right, bottom, left).
    #[must_use]
    pub const fn padding(mut self, padding: [f32; 4]) -> Self {
        self.padding = padding;
        self
    }

    /// Give it children.
    #[must_use]
    pub fn children(mut self, children: Vec<PickNode>) -> Self {
        self.children = children;
        self
    }

    /// The name an element goes by: its builder name, then its accessible name, then its id.
    #[must_use]
    pub fn name_from(builder_name: Option<&str>, aria_label: Option<&str>, id: Option<&str>) -> Option<String> {
        [builder_name, aria_label, id]
            .into_iter()
            .flatten()
            .map(str::trim)
            .find(|s| !s.is_empty())
            .map(str::to_owned)
    }

    /// `h1 Headline`, or the tag alone.
    #[must_use]
    pub fn label(&self) -> String {
        match &self.name {
            Some(n) => format!("{} {n}", self.tag),
            None => self.tag.clone(),
        }
    }
}

/// A picked element, as the app hears it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PickedElement {
    /// Its path (`0.2.1`).
    pub path: String,
    /// Its tag.
    pub tag: String,
    /// Its friendly name.
    pub name: Option<String>,
    /// Its box on the preview.
    pub rect: Rect,
    /// The labels from the root down to it.
    pub trail: Vec<String>,
}

impl PickedElement {
    /// `h1 Headline`, or the tag alone.
    #[must_use]
    pub fn label(&self) -> String {
        match &self.name {
            Some(n) => format!("{} {n}", self.tag),
            None => self.tag.clone(),
        }
    }
}

/// `"0.2.1"` as `[0, 2, 1]`; none for anything that is not dot-separated indices.
#[must_use]
pub fn parse_path(path: &str) -> Option<Vec<usize>> {
    if path.is_empty() {
        return None;
    }
    path.split('.').map(|s| s.parse::<usize>().ok()).collect()
}

/// `[0, 2, 1]` as `"0.2.1"`.
#[must_use]
pub fn path_text(path: &[usize]) -> String {
    path.iter().map(ToString::to_string).collect::<Vec<_>>().join(".")
}

fn node_at<'a>(tree: &'a [PickNode], path: &[usize]) -> Option<&'a PickNode> {
    let (first, rest) = path.split_first()?;
    let mut node = tree.get(*first)?;
    for i in rest {
        node = node.children.get(*i)?;
    }
    Some(node)
}

/// The deepest element under `(x, y)`; among siblings that overlap, the one painted last.
#[must_use]
pub fn pick_at(tree: &[PickNode], x: f32, y: f32) -> Option<Vec<usize>> {
    let (i, node) = tree.iter().enumerate().rev().find(|(_, n)| n.rect.contains(x, y))?;
    let mut path = vec![i];
    if let Some(rest) = pick_at(&node.children, x, y) {
        path.extend(rest);
    }
    Some(path)
}

/// The element at `path` as the app hears it.
#[must_use]
pub fn picked(tree: &[PickNode], path: &str) -> Option<PickedElement> {
    let p = parse_path(path)?;
    let node = node_at(tree, &p)?;
    let trail = (1..=p.len())
        .filter_map(|k| p.get(..k).and_then(|pre| node_at(tree, pre)).map(PickNode::label))
        .collect();
    Some(PickedElement {
        path: path.to_owned(),
        tag: node.tag.clone(),
        name: node.name.clone(),
        rect: node.rect,
        trail,
    })
}

/// A walk of the tree by key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Walk {
    Parent,
    Child,
    Sibling(isize),
}

fn walk(tree: &[PickNode], from: Option<&[usize]>, w: Walk) -> Option<Vec<usize>> {
    let Some(from) = from else {
        return (!tree.is_empty()).then(|| vec![0]);
    };
    let mut p = from.to_vec();
    match w {
        Walk::Parent => {
            if p.len() > 1 {
                p.pop();
            }
        }
        Walk::Child => {
            if node_at(tree, &p).is_some_and(|n| !n.children.is_empty()) {
                p.push(0);
            }
        }
        Walk::Sibling(d) => {
            let count = match p.len() {
                0 | 1 => tree.len(),
                n => p
                    .get(..n.saturating_sub(1))
                    .and_then(|pre| node_at(tree, pre))
                    .map_or(0, |n| n.children.len()),
            };
            if let Some(last) = p.last_mut() {
                let next = last.checked_add_signed(d).filter(|k| *k < count);
                if let Some(k) = next {
                    *last = k;
                }
            }
        }
    }
    Some(p)
}

/// One crumb of the breadcrumb: an element, or the fold where a deep path skips its middle.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Crumb {
    Node {
        path: String,
        tag: String,
        name: Option<String>,
        last: bool,
    },
    Fold,
}

impl Crumb {
    fn key(&self) -> String {
        match self {
            Self::Node { path, .. } => path.clone(),
            Self::Fold => "fold".to_owned(),
        }
    }
}

/// The crumbs of `path`: all of them up to five, else the first, a fold and the last three.
fn crumbs(tree: &[PickNode], path: &[usize]) -> Vec<Crumb> {
    let n = path.len();
    let node = |k: usize| {
        let pre = path.get(..k)?;
        node_at(tree, pre).map(|e| Crumb::Node {
            path: path_text(pre),
            tag: e.tag.clone(),
            name: e.name.clone(),
            last: k == n,
        })
    };
    if n <= 5 {
        (1..=n).filter_map(node).collect()
    } else {
        let mut out: Vec<Crumb> = node(1).into_iter().collect();
        out.push(Crumb::Fold);
        out.extend((n.saturating_sub(2)..=n).filter_map(node));
        out
    }
}

/// The picker's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ElementPickerProps {
    /// The preview's element tree (its top-level elements).
    pub tree: Vec<PickNode>,
    /// The preview itself, drawn under the overlays.
    pub screen: Option<Screen>,
    /// Paths already attached to the message: they wear a dashed outline.
    pub in_chat: Vec<String>,
    /// Hatch the hovered element's padding. Default true.
    pub show_spacing: bool,
    /// The bar with the path and the actions. Default true.
    pub breadcrumb: bool,
    /// No picking (the agent is editing the page, say).
    pub disabled: bool,
    /// Why it is disabled.
    pub disabled_reason: Option<String>,
    /// The preview's height; its content's own when none.
    pub height: Option<f32>,
    /// Hears Add to chat (Command or Ctrl L).
    pub on_add_to_chat: Option<Callback<PickedElement>>,
    /// Hears each selection the user makes, with the element.
    pub on_pick: Option<Callback<Option<PickedElement>>>,
}

impl Default for ElementPickerProps {
    fn default() -> Self {
        Self {
            tree: Vec::new(),
            screen: None,
            in_chat: Vec::new(),
            show_spacing: true,
            breadcrumb: true,
            disabled: false,
            disabled_reason: None,
            height: None,
            on_add_to_chat: None,
            on_pick: None,
        }
    }
}

impl ElementPickerProps {
    setters!(
        tree: Vec<PickNode>,
        in_chat: Vec<String>,
        show_spacing: bool,
        breadcrumb: bool,
        disabled: bool,
        disabled_reason: Option<String>,
        height: Option<f32>
    );

    /// Draw the preview with `f`.
    #[must_use]
    pub fn screen(mut self, f: impl Fn() -> Element + 'static) -> Self {
        self.screen = Some(Screen::new(f));
        self
    }

    /// Draw the preview with `screen` (keep one `Screen` across props changes to keep it mounted).
    #[must_use]
    pub fn screen_slot(mut self, screen: Screen) -> Self {
        self.screen = Some(screen);
        self
    }

    /// Hear Add to chat.
    #[must_use]
    pub fn on_add_to_chat(mut self, f: impl Fn(PickedElement) + 'static) -> Self {
        self.on_add_to_chat = Some(Callback::new(f));
        self
    }

    /// Hear each selection the user makes.
    #[must_use]
    pub fn on_pick(mut self, f: impl Fn(Option<PickedElement>) + 'static) -> Self {
        self.on_pick = Some(Callback::new(f));
        self
    }
}

/// A builder for the picker.
#[must_use]
pub struct ElementPicker {
    props: Value<ElementPickerProps>,
    value: Bind<Option<String>>,
    active: Bind<bool>,
}

/// The element picker around a preview.
pub fn element_picker<M>(props: impl IntoValue<ElementPickerProps, M>) -> ElementPicker {
    ElementPicker {
        props: props.into_value(),
        value: Bind::default().with_default(None),
        active: Bind::default().with_default(true),
    }
}

impl ElementPicker {
    bind_setters!(value: Option<String>, value_model, value, default_value, on_value_change);
    bind_setters!(active: bool, active_model, active, default_active, on_active_change);
}

/// What the bar says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BarState {
    Disabled,
    Off,
    Empty,
    Path,
}

impl IntoElement for ElementPicker {
    fn into_element(self) -> Element {
        let Self { props, value, active } = self;
        component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || read(&props));
            let value = use_model(value);
            let active = use_model(active);
            let hover: Signal<Option<Vec<usize>>> = Signal::new(None);
            let said: Signal<Option<String>> = Signal::new(None);
            // Attaches reported and not yet in `in_chat`: one report per path until the app answers.
            let pending: Signal<Vec<String>> = Signal::new(Vec::new());
            let direction = ::primitives::direction::use_direction(None);
            let can_pick = move || active.get().unwrap_or(true) && !data.with(|p| p.disabled);
            let selected = Computed::new(move || {
                value
                    .get()
                    .flatten()
                    .and_then(|p| parse_path(&p))
                    .filter(|p| data.with(|d| node_at(&d.tree, p).is_some()))
            });
            let sel_node = Computed::new(move || {
                selected.with(|p| p.as_ref().and_then(|p| data.with(|d| node_at(&d.tree, p).cloned())))
            });
            let hover_node = Computed::new(move || {
                let h = hover.get();
                if h.is_some() && h == selected.get() {
                    return None;
                }
                h.and_then(|p| data.with(|d| node_at(&d.tree, &p).cloned()))
            });
            // A selection whose element left the tree goes.
            let _stale = gui::watch(
                move || value.get().flatten().is_some() && selected.with(Option::is_none),
                move |stale: &bool, _| {
                    if *stale {
                        value.set(None);
                    }
                },
            );
            let _answered = gui::watch(
                move || data.with(|p| p.in_chat.clone()),
                move |_: &Vec<String>, _| pending.set(Vec::new()),
            );
            let select = move |path: Option<Vec<usize>>| {
                let text = path.as_deref().map(path_text);
                // What waits for the app's answer keeps waiting: selecting it again does not attach it twice.
                value.set(text.clone());
                let (el, cb) = latest.now(|p| (text.as_deref().and_then(|t| picked(&p.tree, t)), p.on_pick.clone()));
                said.set(Some(match &el {
                    Some(e) => format!("Selected {}, {}", e.label(), e.rect.size_words()),
                    None => "Selection cleared".to_owned(),
                }));
                if let Some(cb) = cb {
                    cb.call(el);
                }
            };
            let add = move || {
                let Some(path) = value.get_untracked().flatten() else {
                    return;
                };
                let (el, cb, disabled, attached) = latest.now(|p| {
                    (
                        picked(&p.tree, &path),
                        p.on_add_to_chat.clone(),
                        p.disabled,
                        p.in_chat.contains(&path),
                    )
                });
                if disabled {
                    return;
                }
                let Some(el) = el else { return };
                if attached || pending.with_untracked(|v| v.contains(&path)) {
                    said.set(Some(format!("{} is already in the chat", el.label())));
                    return;
                }
                pending.update(|v| v.push(path));
                said.set(Some(format!("Added {} to the chat", el.label())));
                if let Some(cb) = cb {
                    cb.call(el);
                }
            };
            let keys = move |ev: &gui::KeyEvent| -> bool {
                if let Key::Character(ch) = &ev.key
                    && ev.modifiers.primary()
                    && ch.eq_ignore_ascii_case("l")
                {
                    add();
                    return true;
                }
                if ev.is(NamedKey::Escape) {
                    if value.get_untracked().flatten().is_some() {
                        select(None);
                        return true;
                    }
                    if active.get_untracked().unwrap_or(true) {
                        active.set(false);
                        said.set(Some("Picking off".to_owned()));
                        return true;
                    }
                    return false;
                }
                if !gui::untrack(can_pick) {
                    return false;
                }
                let rtl = direction.get() == gui::Direction::Rtl;
                let w = match &ev.key {
                    Key::Named(NamedKey::ArrowUp) => Walk::Parent,
                    Key::Named(NamedKey::ArrowDown) => Walk::Child,
                    Key::Named(NamedKey::ArrowLeft) => Walk::Sibling(if rtl { 1 } else { -1 }),
                    Key::Named(NamedKey::ArrowRight) => Walk::Sibling(if rtl { -1 } else { 1 }),
                    Key::Named(NamedKey::Enter) => {
                        if let Some(h) = hover.get_untracked() {
                            select(Some(h));
                        }
                        return true;
                    }
                    _ => return false,
                };
                let next = gui::untrack(|| selected.with(|s| latest.now(|p| walk(&p.tree, s.as_deref(), w))));
                if next.is_some() && next != selected.get_untracked() {
                    select(next);
                }
                true
            };
            let i = Interaction::new();
            let preview_label = move || {
                let base = match sel_node.get() {
                    Some(n) => format!("Preview. Selected {}, {}.", n.label(), n.rect.size_words()),
                    None => "Preview. Nothing selected.".to_owned(),
                };
                format!("{base} Arrow keys walk the element tree, Enter selects, Command or Ctrl L adds to chat.")
            };
            let preview = div()
                .named("element-picker-preview")
                .interaction(i)
                .role(Role::Group)
                .focusable()
                .aria_label(move || Some(preview_label()))
                .position(Position::Relative)
                .overflow(Overflow::Hidden)
                .height(move || data.with(|p| p.height).map_or(Length::Auto, Length::Px))
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_key_down(keys)
                .child(div().named("element-picker-screen").inert(can_pick).child(dynamic_view(
                    move || data.with(|p| p.screen.clone()),
                    |s: &Option<Screen>| match s {
                        Some(s) => s.render(),
                        None => div().into_element(),
                    },
                )))
                .child(show(can_pick, move || {
                    div()
                        .named("element-picker-catcher")
                        .position(Position::Absolute)
                        .inset(0.0)
                        .cursor(Cursor::Default)
                        .on_pointer_move(move |e| {
                            let at = data.with_untracked(|p| pick_at(&p.tree, e.x - e.bounds.x, e.y - e.bounds.y));
                            if hover.get_untracked() != at {
                                hover.set(at);
                            }
                        })
                        .on_hover(move |on| {
                            if !on {
                                hover.set(None);
                            }
                        })
                        .on_click(move |e| {
                            let at = data.with_untracked(|p| pick_at(&p.tree, e.x - e.bounds.x, e.y - e.bounds.y));
                            if at.is_some() {
                                select(at);
                            }
                        })
                }))
                .child(sketch(move || {
                    let line = c.get().fg_muted;
                    Sketch {
                        marks: data.with(|p| {
                            p.in_chat
                                .iter()
                                .filter_map(|path| parse_path(path).and_then(|v| node_at(&p.tree, &v)))
                                .map(|n| dashed_box(n.rect, 3.0, line))
                                .collect()
                        }),
                        relative: false,
                    }
                }))
                .child(show(
                    move || hover_node.with(Option::is_some),
                    move || hover_box(c, hover_node, data),
                ))
                .child(show(
                    move || sel_node.with(Option::is_some),
                    move || selection_box(c, sel_node),
                ))
                .child(announcer("element-picker-live", move || said.get()));
            let state = Computed::new(move || {
                if data.with(|p| p.disabled) {
                    BarState::Disabled
                } else if !active.get().unwrap_or(true) {
                    BarState::Off
                } else if selected.with(Option::is_none) {
                    BarState::Empty
                } else {
                    BarState::Path
                }
            });
            let bar = move || {
                row(8.0)
                    .named("element-picker-bar")
                    .height(44.0)
                    .padding_x(8.0)
                    .border_top(1.0)
                    .border_color(move || c.get().border)
                    .background(move || c.get().bg_subtle)
                    .text_size(12.0)
                    .child(show(
                        move || state.get() != BarState::Disabled,
                        move || pick_toggle(c, active, said),
                    ))
                    .child(dynamic_view(
                        move || state.get(),
                        move |s: &BarState| match s {
                            BarState::Disabled => row(8.0)
                                .named("element-picker-disabled")
                                .flex_grow(1.0)
                                .padding_left(4.0)
                                .text_color(move || c.get().fg_muted)
                                .child(glyph(glyphs::lock(), 13.0))
                                .child(text_bound(move || {
                                    data.with(|p| p.disabled_reason.clone())
                                        .unwrap_or_else(|| "Picking is off while the page changes.".to_owned())
                                })),
                            BarState::Off => hint(c, "Turn on picking to select an element"),
                            BarState::Empty => hint(c, "Hover the preview and click an element"),
                            BarState::Path => path_bar(c, data, selected, select),
                        },
                    ))
                    .child(show(
                        move || state.get() != BarState::Disabled,
                        move || {
                            text_button(
                                c,
                                "element-picker-add",
                                || "Add to chat".to_owned(),
                                Some(glyphs::message_square()),
                                false,
                                add,
                            )
                            .aria_label("Add to chat, Command or Ctrl L")
                            .unavailable(move || selected.with(Option::is_none))
                            .child(
                                text("⌘L")
                                    .aria_hidden(true)
                                    .padding_x(4.0)
                                    .radius(4.0)
                                    .background(move || c.get().fill)
                                    .font_family(move || c.mono())
                                    .text_size(11.0)
                                    .text_color(move || c.get().fg_subtle),
                            )
                        },
                    ))
            };
            div()
                .named("element-picker")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .min_width(0.0)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .text_color(move || c.get().fg)
                .overflow(Overflow::Hidden)
                .child(preview)
                .child(show(move || data.with(|p| p.breadcrumb), bar))
        })
        .into_element()
    }
}

fn hint(c: ChatcnHandle, words: &'static str) -> gui::Div {
    row(0.0)
        .named("element-picker-hint")
        .flex_grow(1.0)
        .padding_left(4.0)
        .text_color(move || c.get().fg_muted)
        .child(text(words))
}

fn pick_toggle(
    c: ChatcnHandle,
    active: gui::component::once::UseModel<bool>,
    said: Signal<Option<String>>,
) -> gui::Div {
    let i = Interaction::new();
    let on = move || active.get().unwrap_or(true);
    div()
        .named("element-picker-toggle")
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_label("Pick an element")
        .aria_pressed(move || Some(if on() { gui::Toggled::True } else { gui::Toggled::False }))
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .flex_shrink(0.0)
        .size(28.0)
        .radius(move || c.get().radius.md)
        .icon_size(14.0)
        .cursor(Cursor::Pointer)
        .text_color(move || if on() { c.get().bg } else { c.get().fg_muted })
        .background(move || {
            if on() {
                Some(c.get().fg)
            } else {
                i.hovered().then(|| c.get().fill_hover)
            }
        })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| {
            let next = !active.get_untracked().unwrap_or(true);
            active.set(next);
            said.set(Some(if next { "Picking on" } else { "Picking off" }.to_owned()));
        })
        .child(glyph(glyphs::pointer(), 14.0))
}

fn path_bar(
    c: ChatcnHandle,
    data: Computed<ElementPickerProps>,
    selected: Computed<Option<Vec<usize>>>,
    select: impl Fn(Option<Vec<usize>>) + Copy + 'static,
) -> gui::Div {
    let list = Computed::new(move || {
        selected.with(|s| {
            s.as_ref()
                .map(|p| data.with(|d| crumbs(&d.tree, p)))
                .unwrap_or_default()
        })
    });
    row(10.0)
        .flex_grow(1.0)
        .child(
            row(2.0)
                .named("element-picker-path")
                .role(Role::Navigation)
                .aria_label("Element path")
                .flex_grow(1.0)
                .overflow(Overflow::Hidden)
                .child(each(
                    move || list.get(),
                    Crumb::key,
                    move |item| {
                        dynamic_view(
                            move || item.with_item(|k| matches!(k, Crumb::Fold)),
                            move |fold: &bool| {
                                if *fold {
                                    row(2.0)
                                        .aria_hidden(true)
                                        .text_color(move || c.get().fg_subtle)
                                        .child(glyph(gui::Icon::ChevronRight, 11.0))
                                        .child(text("…"))
                                } else {
                                    crumb(c, item, select)
                                }
                            },
                        )
                    },
                )),
        )
        .child(
            row(4.0)
                .aria_hidden(true)
                .text_size(11.0)
                .text_color(move || c.get().fg_subtle)
                .child(key_cap(c, gui::Icon::ArrowUp))
                .child(key_cap(c, gui::Icon::ArrowDown))
                .child(text("parent, child")),
        )
}

fn key_cap(c: ChatcnHandle, g: gui::Icon) -> gui::Div {
    glyph(g, 10.0)
        .size(18.0)
        .radius(4.0)
        .border(1.0)
        .border_color(move || c.get().border)
}

fn crumb(
    c: ChatcnHandle,
    item: gui::component::Row<Crumb, String>,
    select: impl Fn(Option<Vec<usize>>) + Copy + 'static,
) -> gui::Div {
    let i = Interaction::new();
    let field = move |f: fn(&Crumb) -> Option<String>| move || item.with_item(f).unwrap_or_default();
    let tag = field(|k| match k {
        Crumb::Node { tag, .. } => Some(tag.clone()),
        Crumb::Fold => None,
    });
    let name = field(|k| match k {
        Crumb::Node { name, .. } => name.clone(),
        Crumb::Fold => None,
    });
    let last = move || item.with_item(|k| matches!(k, Crumb::Node { last: true, .. }));
    let first = move || item.index() == 0;
    let (tag2, name2) = (tag, name);
    row(4.0)
        .child(show(
            move || !first(),
            move || glyph(gui::Icon::ChevronRight, 11.0).text_color(move || c.get().fg_subtle),
        ))
        .child(
            row(4.0)
                .named("element-picker-crumb")
                .interaction(i)
                .role(Role::Button)
                .focusable()
                .aria_label(move || {
                    let n = name2();
                    Some(if n.is_empty() {
                        tag2()
                    } else {
                        format!("{} {n}", tag2())
                    })
                })
                .aria_current(move || last().then_some(gui::AriaCurrent::Location))
                .height(24.0)
                .padding_x(4.0)
                .radius(move || c.get().radius.sm)
                .cursor(Cursor::Pointer)
                .background(move || i.hovered().then(|| c.get().fill_hover))
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| {
                    let path = item.with_item(|k| match k {
                        Crumb::Node { path, .. } => parse_path(path),
                        Crumb::Fold => None,
                    });
                    if path.is_some() {
                        select(path);
                    }
                })
                .child(
                    text_bound(tag)
                        .font_family(move || c.mono())
                        .text_color(move || if last() { c.get().fg } else { c.get().fg_subtle }),
                )
                .child(
                    text_bound(name)
                        .nowrap(true)
                        .font_weight(move || if last() { 600 } else { 400 })
                        .text_color(move || if last() { c.get().fg } else { c.get().fg_muted }),
                ),
        )
}

/// A box at `rect`, absolute on the preview, out of the pointer's way.
fn at_rect(r: impl Fn() -> Rect + Copy + 'static) -> gui::Div {
    div()
        .position(Position::Absolute)
        .left(move || r().x)
        .top(move || r().y)
        .width(move || r().width)
        .height(move || r().height)
        .pass_through()
        .aria_hidden(true)
}

fn chip(c: ChatcnHandle, words: impl Fn() -> String + 'static) -> gui::Div {
    div()
        .position(Position::Absolute)
        .left(-1.0)
        .top(-22.0)
        .height(18.0)
        .padding_x(5.0)
        .radius(3.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .background(move || c.get().fg)
        .text_color(move || c.get().bg)
        .font_family(move || c.mono())
        .text_size(11.0)
        .child(text_bound(words).nowrap(true))
}

fn hover_box(c: ChatcnHandle, node: Computed<Option<PickNode>>, data: Computed<ElementPickerProps>) -> gui::Div {
    let rect = move || node.with(|n| n.as_ref().map(|n| n.rect)).unwrap_or_default();
    let pad = move |k: usize| {
        node.with(|n| n.as_ref().and_then(|n| n.padding.get(k).copied()))
            .unwrap_or(0.0)
    };
    let spacing = move || data.with(|p| p.show_spacing);
    let band = move || c.get().accent.opacity(0.18);
    at_rect(rect)
        .named("element-picker-hover")
        .border(1.0)
        .border_color(move || c.get().accent)
        .child(show(spacing, move || {
            div()
                .position(Position::Absolute)
                .inset(0.0)
                .child(
                    div()
                        .position(Position::Absolute)
                        .left(0.0)
                        .right(0.0)
                        .top(0.0)
                        .height(move || pad(0))
                        .background(move || Some(band())),
                )
                .child(
                    div()
                        .position(Position::Absolute)
                        .top(0.0)
                        .bottom(0.0)
                        .right(0.0)
                        .width(move || pad(1))
                        .background(move || Some(band())),
                )
                .child(
                    div()
                        .position(Position::Absolute)
                        .left(0.0)
                        .right(0.0)
                        .bottom(0.0)
                        .height(move || pad(2))
                        .background(move || Some(band())),
                )
                .child(
                    div()
                        .position(Position::Absolute)
                        .top(0.0)
                        .bottom(0.0)
                        .left(0.0)
                        .width(move || pad(3))
                        .background(move || Some(band())),
                )
        }))
        .child(chip(c, move || {
            node.with(|n| n.as_ref().map(|n| format!("{} {}", n.label(), n.rect.size_text())))
                .unwrap_or_default()
        }))
}

fn selection_box(c: ChatcnHandle, node: Computed<Option<PickNode>>) -> gui::Div {
    let rect = move || node.with(|n| n.as_ref().map(|n| n.rect)).unwrap_or_default();
    let handle = move |left: bool, top: bool| {
        div()
            .position(Position::Absolute)
            .left(if left { Length::Px(-4.5) } else { Length::Auto })
            .right(if left { Length::Auto } else { Length::Px(-4.5) })
            .top(if top { Length::Px(-4.5) } else { Length::Auto })
            .bottom(if top { Length::Auto } else { Length::Px(-4.5) })
            .size(8.0)
            .radius(2.0)
            .border(1.0)
            .border_color(move || c.get().bg)
            .background(move || Some(c.get().fg))
    };
    // The selection appears with a short scale and fade; a keyboard move only moves it (no transition).
    at_rect(rect)
        .named("element-picker-selection")
        .border(1.5)
        .border_color(move || c.get().fg)
        .animation(motion::enter(0.12))
        .child(handle(true, true))
        .child(handle(false, true))
        .child(handle(true, false))
        .child(handle(false, false))
        .child(chip(c, move || {
            node.with(|n| n.as_ref().map(|n| format!("{} {}", n.label(), n.rect.size_text())))
                .unwrap_or_default()
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Vec<PickNode> {
        vec![PickNode::new("div", Rect::new(0.0, 0.0, 100.0, 100.0)).children(vec![
            PickNode::new("section", Rect::new(0.0, 0.0, 100.0, 50.0)).named("Hero").children(vec![
                PickNode::new("h1", Rect::new(10.0, 10.0, 50.0, 20.0)).named("Headline"),
                PickNode::new("p", Rect::new(10.0, 32.0, 50.0, 10.0)),
            ]),
            PickNode::new("footer", Rect::new(0.0, 60.0, 100.0, 40.0)),
        ])]
    }

    #[test]
    fn the_deepest_element_under_the_point_is_picked() {
        let t = tree();
        assert_eq!(pick_at(&t, 15.0, 15.0), Some(vec![0, 0, 0]));
        assert_eq!(pick_at(&t, 90.0, 55.0), Some(vec![0]));
        assert_eq!(pick_at(&t, 150.0, 15.0), None);
        assert_eq!(
            picked(&t, "0.0.0").map(|e| e.trail),
            Some(vec![
                "div".to_owned(),
                "section Hero".to_owned(),
                "h1 Headline".to_owned()
            ])
        );
        assert_eq!(picked(&t, "0.9"), None);
        assert_eq!(parse_path("0.a"), None);
    }

    #[test]
    fn walking_stays_inside_the_tree() {
        let t = tree();
        assert_eq!(walk(&t, None, Walk::Child), Some(vec![0]));
        assert_eq!(walk(&t, Some(&[0]), Walk::Parent), Some(vec![0]));
        assert_eq!(walk(&t, Some(&[0]), Walk::Child), Some(vec![0, 0]));
        assert_eq!(walk(&t, Some(&[0, 0]), Walk::Sibling(1)), Some(vec![0, 1]));
        assert_eq!(walk(&t, Some(&[0, 1]), Walk::Sibling(1)), Some(vec![0, 1]));
        assert_eq!(walk(&t, Some(&[0, 0]), Walk::Sibling(-1)), Some(vec![0, 0]));
        assert_eq!(walk(&t, Some(&[0, 1]), Walk::Child), Some(vec![0, 1]));
    }

    #[test]
    fn a_deep_path_folds_its_middle() {
        let mut node = PickNode::new("span", Rect::default());
        for _ in 0..6 {
            node = PickNode::new("div", Rect::default()).children(vec![node]);
        }
        let t = vec![node];
        let keys: Vec<String> = crumbs(&t, &[0, 0, 0, 0, 0, 0, 0]).iter().map(Crumb::key).collect();
        assert_eq!(keys, ["0", "fold", "0.0.0.0.0", "0.0.0.0.0.0", "0.0.0.0.0.0.0"]);
        assert_eq!(
            PickNode::name_from(None, Some(" "), Some("cta")),
            Some("cta".to_owned())
        );
    }
}
