//! The generated app's element tree, synced with the preview selection: hide, lock, rename and drag to reorder or
//! nest, with indent guides, a drop line and the full tree keyboard model.

use std::rc::Rc;

use gui::component::once::{component, use_model};
use gui::component::{dynamic_view, each, show};
use gui::list::{ListRow, ListState, virtual_each};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, DragPhase, Element, FocusHandle, Icon, Interaction, Key, NamedKey, Role, Signal,
    TextField, div, text, text_bound,
};

use super::glyphs;
use super::parts::{Latest, announcer, glyph, icon_button, row, text_button};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// What a layer is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LayerKind {
    /// A page or frame.
    #[default]
    Frame,
    /// A section.
    Section,
    /// A stack of children.
    Stack,
    /// A grid of children.
    Grid,
    /// A heading.
    Heading,
    /// Text.
    Text,
    /// An image.
    Image,
    /// A button.
    Button,
    /// An instance of a component.
    Component,
}

impl LayerKind {
    fn glyph(self) -> Icon {
        match self {
            Self::Frame => glyphs::hash(),
            Self::Section | Self::Stack => Icon::PanelLeft,
            Self::Grid => Icon::Table,
            Self::Heading => glyphs::heading(),
            Self::Text => glyphs::text_type(),
            Self::Image => Icon::Image,
            Self::Button => Icon::Square,
            Self::Component => Icon::Frame,
        }
    }

    /// The kind in words.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Frame => "frame",
            Self::Section => "section",
            Self::Stack => "stack",
            Self::Grid => "grid",
            Self::Heading => "heading",
            Self::Text => "text",
            Self::Image => "image",
            Self::Button => "button",
            Self::Component => "component",
        }
    }
}

/// One layer of the tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LayerNode {
    /// Stable id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it is.
    pub kind: LayerKind,
    /// Its tag, when it is an element.
    pub tag: Option<String>,
    /// Its children.
    pub children: Vec<LayerNode>,
    /// Hidden in the preview (its children dim with it).
    pub hidden: bool,
    /// Locked: it cannot be dragged or renamed.
    pub locked: bool,
}

impl LayerNode {
    /// A layer `id` named `name` of `kind`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, kind: LayerKind) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind,
            ..Self::default()
        }
    }

    /// Give it children.
    #[must_use]
    pub fn children(mut self, children: Vec<LayerNode>) -> Self {
        self.children = children;
        self
    }

    /// Hide it.
    #[must_use]
    pub const fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    /// Lock it.
    #[must_use]
    pub const fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }
}

/// What changed, so it can be written back to code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayerChange {
    /// `id` moved to `index` under `parent` (`None`: the top level).
    Move {
        /// The layer.
        id: String,
        /// Its new parent.
        parent: Option<String>,
        /// Its place among its new siblings.
        index: usize,
    },
    /// `id` got a new name.
    Rename {
        /// The layer.
        id: String,
        /// Its name.
        name: String,
    },
    /// `id` was hidden or shown.
    Visibility {
        /// The layer.
        id: String,
        /// Hidden now.
        hidden: bool,
    },
    /// `id` was locked or unlocked.
    Lock {
        /// The layer.
        id: String,
        /// Locked now.
        locked: bool,
    },
}

/// The layer `id`.
#[must_use]
pub fn find_layer<'a>(layers: &'a [LayerNode], id: &str) -> Option<&'a LayerNode> {
    layers.iter().find_map(|l| {
        if l.id == id {
            Some(l)
        } else {
            find_layer(&l.children, id)
        }
    })
}

/// `layers` with `f` applied to the layer `id`.
#[must_use]
pub fn update_layer(layers: &[LayerNode], id: &str, f: &dyn Fn(&mut LayerNode)) -> Vec<LayerNode> {
    layers
        .iter()
        .map(|l| {
            let mut l = l.clone();
            if l.id == id {
                f(&mut l);
            } else {
                l.children = update_layer(&l.children, id, f);
            }
            l
        })
        .collect()
}

fn take(layers: &mut Vec<LayerNode>, id: &str) -> Option<LayerNode> {
    if let Some(i) = layers.iter().position(|l| l.id == id) {
        return Some(layers.remove(i));
    }
    layers.iter_mut().find_map(|l| take(&mut l.children, id))
}

fn children_of<'a>(layers: &'a mut Vec<LayerNode>, parent: Option<&str>) -> Option<&'a mut Vec<LayerNode>> {
    match parent {
        None => Some(layers),
        Some(p) => layers.iter_mut().find_map(|l| {
            if l.id == p {
                Some(&mut l.children)
            } else {
                children_of(&mut l.children, Some(p))
            }
        }),
    }
}

/// `layers` with `id` moved to `index` under `parent`; none when the move is impossible (no such layer or parent,
/// or a layer into its own subtree). `index` counts the new siblings without the moved layer.
#[must_use]
pub fn move_layer(layers: &[LayerNode], id: &str, parent: Option<&str>, index: usize) -> Option<Vec<LayerNode>> {
    let moving = find_layer(layers, id)?;
    if parent.is_some_and(|p| p == id || find_layer(&moving.children, p).is_some()) {
        return None;
    }
    let mut next = layers.to_vec();
    let node = take(&mut next, id)?;
    let siblings = children_of(&mut next, parent)?;
    let at = index.min(siblings.len());
    siblings.insert(at, node);
    Some(next)
}

/// A visible row of the tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Flat {
    id: String,
    depth: usize,
    parent: Option<String>,
    index: usize,
    siblings: usize,
    has_children: bool,
    dimmed: bool,
}

fn flatten(layers: &[LayerNode], expanded: &[String]) -> Vec<Flat> {
    fn go(
        out: &mut Vec<Flat>,
        layers: &[LayerNode],
        expanded: &[String],
        depth: usize,
        parent: Option<&str>,
        dim: bool,
    ) {
        for (i, l) in layers.iter().enumerate() {
            let dimmed = dim || l.hidden;
            out.push(Flat {
                id: l.id.clone(),
                depth,
                parent: parent.map(str::to_owned),
                index: i,
                siblings: layers.len(),
                has_children: !l.children.is_empty(),
                dimmed,
            });
            if expanded.contains(&l.id) {
                go(out, &l.children, expanded, depth.saturating_add(1), Some(&l.id), dimmed);
            }
        }
    }
    let mut out = Vec::new();
    go(&mut out, layers, expanded, 0, None, false);
    out
}

/// The ids from the top down to the parent of `id`.
fn ancestors(layers: &[LayerNode], id: &str) -> Vec<String> {
    fn go(layers: &[LayerNode], id: &str, trail: &mut Vec<String>) -> bool {
        for l in layers {
            if l.id == id {
                return true;
            }
            trail.push(l.id.clone());
            if go(&l.children, id, trail) {
                return true;
            }
            trail.pop();
        }
        false
    }
    let mut trail = Vec::new();
    go(layers, id, &mut trail);
    trail
}

fn count(layers: &[LayerNode]) -> usize {
    layers.iter().map(|l| count(&l.children).saturating_add(1)).sum()
}

/// The panel's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct LayersPanelProps {
    /// No drag, rename, hide or lock.
    pub read_only: bool,
    /// The tree is on its way.
    pub loading: bool,
    /// The tree could not be read.
    pub error: Option<String>,
    /// What an empty tree says.
    pub empty_state: String,
    /// Its height; the list scrolls past it.
    pub max_height: Option<f32>,
    /// Hears every change with what happened.
    pub on_layers_change: Option<Callback<(Vec<LayerNode>, LayerChange)>>,
    /// Hears the layer the pointer is over, to outline it in the preview.
    pub on_hover_change: Option<Callback<Option<String>>>,
    /// Hears Retry.
    pub on_retry: Option<Callback<()>>,
}

impl Default for LayersPanelProps {
    fn default() -> Self {
        Self {
            read_only: false,
            loading: false,
            error: None,
            empty_state: "No layers yet. Generate a page to see its elements here.".to_owned(),
            max_height: None,
            on_layers_change: None,
            on_hover_change: None,
            on_retry: None,
        }
    }
}

impl LayersPanelProps {
    setters!(read_only: bool, loading: bool, error: Option<String>, empty_state: String, max_height: Option<f32>);

    /// Hear every change with what happened.
    #[must_use]
    pub fn on_layers_change(mut self, f: impl Fn(Vec<LayerNode>, LayerChange) + 'static) -> Self {
        self.on_layers_change = Some(Callback::new(move |(l, c)| f(l, c)));
        self
    }

    /// Hear the hovered layer.
    #[must_use]
    pub fn on_hover_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.on_hover_change = Some(Callback::new(f));
        self
    }

    /// Hear Retry.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// A builder for the panel.
#[must_use]
pub struct LayersPanel {
    props: Value<LayersPanelProps>,
    layers: Bind<Vec<LayerNode>>,
    selected: Bind<Option<String>>,
    expanded: Bind<Vec<String>>,
}

/// The layers panel.
pub fn layers_panel<M>(props: impl IntoValue<LayersPanelProps, M>) -> LayersPanel {
    LayersPanel {
        props: props.into_value(),
        layers: Bind::default().with_default(Vec::new()),
        selected: Bind::default().with_default(None),
        expanded: Bind::default().with_default(Vec::new()),
    }
}

impl LayersPanel {
    bind_setters!(layers: Vec<LayerNode>, layers_model, layers, default_layers, on_layers_value);
    bind_setters!(selected: Option<String>, selected_model, selected_id, default_selected_id, on_selected_id_change);
    bind_setters!(expanded: Vec<String>, expanded_model, expanded, default_expanded, on_expanded_change);
}

/// Where a drag would drop: before, after or into a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drop {
    Before,
    After,
    Into,
}

const ROW: f32 = 28.0;

/// What the rows read and write, `Copy`.
/// A layer drag: the layer, the pointer's start, and its drop once past the slop.
type LayerDrag = (String, f32, Option<(usize, Drop)>);

#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<LayersPanelProps>,
    latest: Latest<LayersPanelProps>,
    layers: gui::component::once::UseModel<Vec<LayerNode>>,
    selected: gui::component::once::UseModel<Option<String>>,
    expanded: gui::component::once::UseModel<Vec<String>>,
    rows: Computed<Vec<Flat>>,
    renaming: Signal<Option<String>>,
    said: Signal<Option<String>>,
    /// A row to focus once it is built and laid out (a key moved to it, perhaps out of view).
    want: Signal<Option<String>>,
    /// The windowed rows: only those in view (and the focused one) are built.
    list: ListState,
    /// The drag: the layer, where it started, and its drop when past the slop.
    drag: Signal<Option<LayerDrag>>,
    list_top: Signal<f32>,
    /// The reading direction: Right and Left swap in right-to-left.
    direction: ::primitives::direction::ReadDirection,
}

impl Cx {
    fn layer(self, id: &str) -> Option<LayerNode> {
        self.layers.with(|l| find_layer(l, id).cloned()).flatten()
    }

    fn editable(self, id: &str) -> bool {
        !self.data.with(|p| p.read_only) && self.layer(id).is_some_and(|l| !l.locked)
    }

    fn change(self, next: Vec<LayerNode>, what: LayerChange, words: String) {
        self.layers.set(next.clone());
        self.said.set(Some(words));
        if let Some(cb) = self.latest.now(|p| p.on_layers_change.clone()) {
            cb.call((next, what));
        }
    }

    fn select(self, id: Option<String>) {
        if self.selected.get_untracked().flatten() != id {
            self.selected.set(id);
        }
    }

    fn set_open(self, id: &str, open: bool) {
        let Some(mut e) = self.expanded.get_untracked() else {
            return;
        };
        let has = e.iter().any(|x| x == id);
        if open && !has {
            e.push(id.to_owned());
        } else if !open && has {
            e.retain(|x| x != id);
        } else {
            return;
        }
        self.expanded.set(e);
    }

    fn toggle(self, id: &str, what: fn(&LayerNode) -> bool) {
        if gui::untrack(|| self.data.with(|p| p.read_only)) {
            return;
        }
        let Some(layers) = self.layers.get_untracked() else {
            return;
        };
        let Some(l) = find_layer(&layers, id) else { return };
        let name = l.name.clone();
        let hidden_toggle = what(&LayerNode::default().hidden(true));
        if hidden_toggle {
            let hidden = !l.hidden;
            let next = update_layer(&layers, id, &|l| l.hidden = hidden);
            let words = format!("{name} {}", if hidden { "hidden" } else { "shown" });
            self.change(
                next,
                LayerChange::Visibility {
                    id: id.to_owned(),
                    hidden,
                },
                words,
            );
        } else {
            let locked = !l.locked;
            let next = update_layer(&layers, id, &|l| l.locked = locked);
            let words = format!("{name} {}", if locked { "locked" } else { "unlocked" });
            self.change(
                next,
                LayerChange::Lock {
                    id: id.to_owned(),
                    locked,
                },
                words,
            );
        }
    }

    fn rename(self, id: &str, name: String) {
        let name = name.trim().to_owned();
        self.renaming.set(None);
        if name.is_empty() || !gui::untrack(|| self.editable(id)) {
            return;
        }
        let Some(layers) = self.layers.get_untracked() else {
            return;
        };
        if find_layer(&layers, id).is_some_and(|l| l.name == name) {
            return;
        }
        let n = name.clone();
        let next = update_layer(&layers, id, &move |l| l.name.clone_from(&n));
        let words = format!("Renamed to {name}");
        self.change(
            next,
            LayerChange::Rename {
                id: id.to_owned(),
                name,
            },
            words,
        );
    }

    /// Move `id` to `index` under `parent` and say where.
    fn place(self, id: &str, parent: Option<String>, index: usize) {
        if !gui::untrack(|| self.editable(id)) {
            return;
        }
        let Some(layers) = self.layers.get_untracked() else {
            return;
        };
        let Some(next) = move_layer(&layers, id, parent.as_deref(), index) else {
            return;
        };
        if next == layers {
            return;
        }
        let name = find_layer(&layers, id).map(|l| l.name.clone()).unwrap_or_default();
        let under = parent
            .as_deref()
            .and_then(|p| find_layer(&next, p).map(|l| l.name.clone()))
            .unwrap_or_else(|| "the top".to_owned());
        let words = format!("{name} moved to position {} in {under}", index.saturating_add(1));
        if let Some(p) = &parent {
            self.set_open(p, true);
        }
        self.change(
            next,
            LayerChange::Move {
                id: id.to_owned(),
                parent,
                index,
            },
            words,
        );
    }

    /// Scroll `id`'s row into view and focus it once it is built.
    fn focus_row(self, id: &str) {
        if let Some(k) = self.rows.with_untracked(|r| r.iter().position(|f| f.id == id)) {
            self.list.scroll_into_view(u64::try_from(k).unwrap_or(u64::MAX));
        }
        self.want.set(Some(id.to_owned()));
    }

    /// Where the pointer at window `y` would drop: hit-tested in the rows' own space, the scroll added, and held to
    /// the rows in view (above or below the list, the first or last row shown).
    fn drop_at(self, y: f32) -> Option<(usize, Drop)> {
        let rows = self.rows.get_untracked();
        if rows.is_empty() {
            return None;
        }
        let seen = self.list.viewport_height().max(1.0);
        let scrolled = crate::observability::parts::narrow(self.list.view_top());
        let rel = (y - self.list_top.get_untracked()).clamp(0.0, seen - 0.5) + scrolled;
        let mut k = 0_usize;
        let mut top = 0.0_f32;
        while top + ROW <= rel && k.saturating_add(1) < rows.len() {
            top += ROW;
            k = k.saturating_add(1);
        }
        let within = (rel - top).clamp(0.0, ROW);
        let d = if within < ROW * 0.25 {
            Drop::Before
        } else if within > ROW * 0.75 {
            Drop::After
        } else {
            Drop::Into
        };
        Some((k, d))
    }

    /// Finish a drag onto `(k, d)`.
    fn finish(self, id: &str, k: usize, d: Drop) {
        let rows = self.rows.get_untracked();
        let Some(target) = rows.get(k) else { return };
        if target.id == id {
            return;
        }
        let (parent, index) = match d {
            Drop::Into => (Some(target.id.clone()), 0),
            Drop::Before | Drop::After => {
                // Count the siblings before the target without the dragged layer.
                let layers = self.layers.get_untracked().unwrap_or_default();
                let siblings: Vec<String> = match &target.parent {
                    Some(p) => find_layer(&layers, p).map(|l| l.children.iter().map(|c| c.id.clone()).collect()),
                    None => Some(layers.iter().map(|c| c.id.clone()).collect()),
                }
                .unwrap_or_default();
                let before = siblings
                    .iter()
                    .take_while(|s| **s != target.id)
                    .filter(|s| **s != id)
                    .count();
                (
                    target.parent.clone(),
                    if d == Drop::After {
                        before.saturating_add(1)
                    } else {
                        before
                    },
                )
            }
        };
        self.place(id, parent, index);
    }
}

impl IntoElement for LayersPanel {
    fn into_element(self) -> Element {
        let Self {
            props,
            layers,
            selected,
            expanded,
        } = self;
        component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || read(&props));
            let layers = use_model(layers);
            let selected = use_model(selected);
            let expanded = use_model(expanded);
            let rows = Computed::new(move || {
                let e = expanded.get().unwrap_or_default();
                layers.with(|l| flatten(l, &e)).unwrap_or_default()
            });
            let cx = Cx {
                c,
                data,
                latest,
                layers,
                selected,
                expanded,
                rows,
                renaming: Signal::new(None),
                said: Signal::new(None),
                want: Signal::new(None),
                list: ListState::new(ROW),
                drag: Signal::new(None),
                list_top: Signal::new(0.0),
                direction: ::primitives::direction::use_direction(None),
            };
            // Selecting a nested layer opens its parents, whoever selected it.
            let _open_parents = gui::watch(
                move || selected.get().flatten(),
                move |id: &Option<String>, _| {
                    if let Some(id) = id {
                        let up = gui::untrack(|| layers.with(|l| ancestors(l, id))).unwrap_or_default();
                        let Some(mut e) = expanded.get_untracked() else { return };
                        let before = e.len();
                        for a in up {
                            if !e.contains(&a) {
                                e.push(a);
                            }
                        }
                        if e.len() != before {
                            expanded.set(e);
                        }
                    }
                },
            );
            // The tree's one tab stop (the selected row, else the first) stays built while scrolled away.
            cx.list.active_from(move || {
                let sel = selected.get().flatten();
                let k = sel.and_then(|id| rows.with(|r| r.iter().position(|f| f.id == id)));
                u64::try_from(k.unwrap_or(0)).ok()
            });
            // A layer selected anywhere (the preview, a key) scrolls into view once its parents are open.
            let _reveal = gui::watch(
                move || selected.get().flatten(),
                move |id: &Option<String>, _| {
                    if let Some(k) = id
                        .as_ref()
                        .and_then(|id| rows.with_untracked(|r| r.iter().position(|f| f.id == *id)))
                    {
                        cx.list.scroll_into_view(u64::try_from(k).unwrap_or(u64::MAX));
                    }
                },
            );
            let total = Computed::new(move || layers.with(|l| count(l)).unwrap_or(0));
            let state = Computed::new(move || {
                if data.with(|p| p.loading) {
                    0_u8
                } else if data.with(|p| p.error.is_some()) {
                    1
                } else if total.get() == 0 {
                    2
                } else {
                    3
                }
            });
            div()
                .named("layers-panel")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .position(Position::Relative)
                .min_width(0.0)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .text_color(move || c.get().fg)
                .text_size(13.0)
                .overflow(Overflow::Hidden)
                .child(
                    row(8.0)
                        .height(40.0)
                        .padding_x(12.0)
                        .child(glyph(Icon::Layers, 14.0).text_color(move || c.get().fg_muted))
                        .child(text("Layers").font_weight(600).flex_grow(1.0))
                        .child(
                            text_bound(move || total.get().to_string())
                                .text_size(11.0)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_subtle),
                        ),
                )
                .child(dynamic_view(
                    move || state.get(),
                    move |s: &u8| match s {
                        0 => div()
                            .named("layers-panel-loading")
                            .role(Role::Status)
                            .aria_label("Loading layers")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(6.0)
                            .padding(12.0)
                            .children((0..5_u8).map(|k| {
                                shadcn::skeleton()
                                    .height(16.0)
                                    .margin_left(f32::from(k % 3) * 14.0)
                                    .width(pct(70.0))
                            })),
                        1 => row(8.0)
                            .named("layers-panel-error")
                            .role(Role::Alert)
                            .padding(12.0)
                            .text_size(12.0)
                            .text_color(move || c.get().status.red.fg)
                            .child(glyph(Icon::CircleAlert, 13.0))
                            .child(
                                text_bound(move || data.with(|p| p.error.clone()).unwrap_or_default()).flex_grow(1.0),
                            )
                            .child(text_button(
                                c,
                                "layers-panel-retry",
                                || "Retry".to_owned(),
                                None,
                                false,
                                move || {
                                    if let Some(cb) = latest.now(|p| p.on_retry.clone()) {
                                        cb.call(());
                                    }
                                },
                            )),
                        2 => div()
                            .named("layers-panel-empty")
                            .padding(16.0)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                            .child(text_bound(move || data.with(|p| p.empty_state.clone()))),
                        _ => tree(cx),
                    },
                ))
                .child(announcer("layers-panel-live", move || cx.said.get()))
        })
        .into_element()
    }
}

fn tree(cx: Cx) -> Div {
    let c = cx.c;
    // The line is drawn where `drop_at` hit-tested: in the rows' space, less the scroll.
    let line_y = move || {
        cx.drag.with(|d| d.as_ref().and_then(|(_, _, at)| *at)).map(|(k, d)| {
            let scrolled = crate::observability::parts::narrow(cx.list.view_top());
            let top = crate::observability::parts::narrow(crate::observability::parts::fd(k)) * ROW - scrolled;
            match d {
                Drop::Before => top,
                Drop::After => top + ROW,
                Drop::Into => top + ROW / 2.0,
            }
        })
    };
    div()
        .named("layers-panel-tree")
        .role(Role::Tree)
        .aria_label("Layers")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .position(Position::Relative)
        .padding_bottom(6.0)
        .on_measured(move |gui::Placed { bounds: b, .. }| {
            if (cx.list_top.get_untracked() - b.y).abs() > 0.5 {
                cx.list_top.set(b.y);
            }
        })
        .on_hover(move |on| {
            if !on && let Some(cb) = cx.latest.now(|p| p.on_hover_change.clone()) {
                cb.call(None);
            }
        })
        .child({
            // Sized by its rows up to the max height; without one it shows them all. Rows are a fixed height.
            cx.list.fit_rows(Some(
                gui::untrack(|| cx.data.with(|p| p.max_height)).unwrap_or(f32::MAX),
            ));
            virtual_each(
                &cx.list,
                move || u64::try_from(cx.rows.with(Vec::len)).unwrap_or(u64::MAX),
                move |i| {
                    cx.rows.with(|r| {
                        usize::try_from(i)
                            .ok()
                            .and_then(|i| r.get(i))
                            .map_or(0, |f| gui::key_of(&f.id))
                    })
                },
                move |row| layer_row(cx, row),
            )
        })
        .child(show(
            move || line_y().is_some(),
            move || {
                div()
                    .named("layers-panel-drop")
                    .aria_hidden(true)
                    .pass_through()
                    .position(Position::Absolute)
                    .left(12.0)
                    .right(8.0)
                    .top(move || line_y().unwrap_or(0.0) - 1.0)
                    .height(2.0)
                    .radius(1.0)
                    .background(move || Some(c.get().accent))
            },
        ))
}

fn layer_row(cx: Cx, row_of: ListRow) -> Div {
    let c = cx.c;
    // A row's key is its layer's id: the id is fixed for the row's life, read once as it is built.
    let at = usize::try_from(row_of.index_untracked()).unwrap_or(usize::MAX);
    let id = Rc::new(
        cx.rows
            .with_untracked(|r| r.get(at).map(|f| f.id.clone()))
            .unwrap_or_default(),
    );
    let item = Computed::new(move || {
        let k = usize::try_from(row_of.index()).unwrap_or(usize::MAX);
        cx.rows.with(|r| r.get(k).cloned()).unwrap_or_default()
    });
    let me = {
        let id = id.clone();
        Computed::new(move || cx.layer(&id).unwrap_or_default())
    };
    let i = Interaction::new();
    let focus = FocusHandle::new();
    let is_sel = {
        let id = id.clone();
        move || cx.selected.get().flatten().as_deref() == Some(id.as_str())
    };
    let open = {
        let id = id.clone();
        move || cx.expanded.with(|e| e.contains(&id)).unwrap_or(false)
    };
    // Keys move focus with the selection: the row a key went to focuses itself, at once or as it is built.
    let wanted = {
        let id = id.clone();
        move || cx.want.with(|w| w.as_deref() == Some(id.as_str()))
    };
    if gui::untrack(&wanted) {
        gui::component::after_layout(move || {
            focus.focus();
            cx.want.set(None);
        });
    }
    let _focus = gui::watch(wanted, move |hit: &bool, _| {
        if *hit {
            focus.focus();
            cx.want.set(None);
        }
    });
    let first = move || row_of.index() == 0;
    let tab = {
        let is_sel = is_sel.clone();
        move || is_sel() || (first() && cx.selected.get().flatten().is_none())
    };
    let depth = move || item.with(|f| f.depth);
    let label = {
        let open = open.clone();
        move || {
            let l = me.get();
            let mut s = format!("{}, {}", l.name, l.kind.word());
            if item.with(|f| f.dimmed) {
                s.push_str(", hidden");
            }
            if l.locked {
                s.push_str(", locked");
            }
            if item.with(|f| f.has_children) && !open() {
                s.push_str(", collapsed");
            }
            s
        }
    };
    let keys = {
        let id = id.clone();
        let open = open.clone();
        move |ev: &gui::KeyEvent| -> bool {
            let rows = cx.rows.get_untracked();
            let at = rows.iter().position(|f| f.id == *id).unwrap_or(0);
            let rtl = cx.direction.get() == gui::Direction::Rtl;
            let go = |k: usize| {
                if let Some(f) = rows.get(k) {
                    cx.select(Some(f.id.clone()));
                    cx.focus_row(&f.id);
                }
            };
            let me_flat = rows.get(at).cloned();
            if cx.renaming.with_untracked(|r| r.as_deref() == Some(id.as_str())) {
                return false;
            }
            if ev.modifiers.primary()
                && ev.modifiers.shift
                && let Key::Character(ch) = &ev.key
            {
                if ch.eq_ignore_ascii_case("h") {
                    cx.toggle(&id, |l| l.hidden);
                    return true;
                }
                if ch.eq_ignore_ascii_case("l") {
                    cx.toggle(&id, |l| l.locked);
                    return true;
                }
            }
            if ev.modifiers.alt
                && let Some(f) = &me_flat
            {
                if ev.is(NamedKey::ArrowUp) && f.index > 0 {
                    cx.place(&id, f.parent.clone(), f.index.saturating_sub(1));
                    cx.focus_row(&id);
                    return true;
                }
                if ev.is(NamedKey::ArrowDown) && f.index.saturating_add(1) < f.siblings {
                    cx.place(&id, f.parent.clone(), f.index.saturating_add(1));
                    cx.focus_row(&id);
                    return true;
                }
            }
            let (fwd, back) = if rtl {
                (NamedKey::ArrowLeft, NamedKey::ArrowRight)
            } else {
                (NamedKey::ArrowRight, NamedKey::ArrowLeft)
            };
            match &ev.key {
                Key::Named(NamedKey::ArrowDown) => go(at.saturating_add(1)),
                Key::Named(NamedKey::ArrowUp) => go(at.saturating_sub(1)),
                Key::Named(NamedKey::Home) => go(0),
                Key::Named(NamedKey::End) => go(rows.len().saturating_sub(1)),
                Key::Named(NamedKey::F2) => {
                    if gui::untrack(|| cx.editable(&id)) {
                        cx.renaming.set(Some((*id).clone()));
                    }
                }
                Key::Named(NamedKey::Escape) if cx.drag.with_untracked(Option::is_some) => {
                    cx.drag.set(None);
                    cx.said.set(Some("Drag cancelled".to_owned()));
                }
                Key::Named(k) if *k == fwd => {
                    if me_flat.as_ref().is_some_and(|f| f.has_children) {
                        if gui::untrack(&open) {
                            go(at.saturating_add(1));
                        } else {
                            cx.set_open(&id, true);
                        }
                    }
                }
                Key::Named(k) if *k == back => {
                    if gui::untrack(&open) {
                        cx.set_open(&id, false);
                    } else if let Some(p) = me_flat.and_then(|f| f.parent) {
                        cx.select(Some(p.clone()));
                        cx.focus_row(&p);
                    }
                }
                _ => return false,
            }
            true
        }
    };
    let id_click = id.clone();
    let id_hover = id.clone();
    let id_drag = id.clone();
    let id_chev = id.clone();
    let id_name = id.clone();
    let sel_bg = is_sel.clone();
    let sel_actions = is_sel.clone();
    let sel_aria = is_sel;
    let open_aria = open.clone();
    let open_rot = open;
    row(4.0)
        .named("layers-panel-row")
        .interaction(i)
        .role(Role::TreeItem)
        .track_focus(focus)
        .tab_stop(tab)
        .aria_label(move || Some(label()))
        .aria_level(move || depth().saturating_add(1))
        .aria_selected(move || Some(sel_aria()))
        .aria_expanded(move || item.with(|f| f.has_children).then(&open_aria))
        .aria_pos_in_set(
            move || item.with(|f| f.index.saturating_add(1)),
            move || item.with(|f| f.siblings),
        )
        .height(ROW)
        .margin_x(4.0)
        .padding_right(6.0)
        .radius(move || c.get().radius.sm)
        .cursor(Cursor::Pointer)
        .opacity(move || if item.with(|f| f.dimmed) { 0.45 } else { 1.0 })
        .background(move || {
            if sel_bg() {
                Some(c.get().fill_active)
            } else {
                i.hovered().then(|| c.get().fill_hover)
            }
        })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| cx.select(Some((*id_click).clone())))
        .on_hover(move |on| {
            if on && let Some(cb) = cx.latest.now(|p| p.on_hover_change.clone()) {
                cb.call(Some((*id_hover).clone()));
            }
        })
        .on_key_down(keys)
        .on_drag(move |e| match e.phase {
            DragPhase::Start => {
                if gui::untrack(|| cx.editable(&id_drag)) {
                    cx.drag.set(Some(((*id_drag).clone(), e.y, None)));
                }
            }
            DragPhase::Move => {
                let Some((d_id, y0, at)) = cx.drag.get_untracked() else {
                    return;
                };
                if at.is_none() && (e.y - y0).abs() <= ::primitives::carousel::CLICK_SLOP {
                    return;
                }
                // A drag, not a click: its release selects nothing.
                gui::interact::claim_press();
                let next = cx.drop_at(e.y).or(Some((0, Drop::Before)));
                if next != at {
                    cx.drag.set(Some((d_id, y0, next)));
                }
            }
            DragPhase::End => {
                let d = cx.drag.get_untracked();
                cx.drag.set(None);
                if let Some((d_id, _, Some((k, drop)))) = d {
                    cx.finish(&d_id, k, drop);
                }
            }
            DragPhase::Cancel => cx.drag.set(None),
        })
        // Indent guides, one per level.
        .child(
            row(0.0)
                .aria_hidden(true)
                .height(pct(100.0))
                .flex_shrink(0.0)
                .padding_left(6.0)
                .child(each(
                    move || (0..depth()).collect::<Vec<usize>>(),
                    |k| *k,
                    move |_| {
                        div()
                            .width(14.0)
                            .height(pct(100.0))
                            .margin_left(6.0)
                            .border_left(1.0)
                            .border_color(move || c.get().border)
                    },
                )),
        )
        .child(
            div()
                .aria_hidden(true)
                .size(16.0)
                .flex_shrink(0.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .text_color(move || c.get().fg_subtle)
                .on_click(move |_| {
                    if item.with(|f| f.has_children) {
                        let now = gui::untrack(|| cx.expanded.with(|e| e.contains(&id_chev))).unwrap_or(false);
                        cx.set_open(&id_chev, !now);
                    }
                })
                .child(show(
                    move || item.with(|f| f.has_children),
                    move || {
                        let open_rot = open_rot.clone();
                        glyph(Icon::ChevronRight, 12.0)
                            .rotate(move || if open_rot() { 90.0 } else { 0.0 })
                            .transition(Properties::TRANSFORM)
                            .duration_ms(motion::FAST * 1000.0)
                    },
                )),
        )
        .child(dynamic_view(
            move || me.with(|l| l.kind),
            move |k: &LayerKind| {
                glyph(k.glyph(), 13.0).text_color(move || {
                    if me.with(|l| l.kind == LayerKind::Component) {
                        c.get().status.purple.fg
                    } else {
                        c.get().fg_subtle
                    }
                })
            },
        ))
        .child(dynamic_view(
            move || cx.renaming.with(|r| r.as_deref() == Some(id_name.as_str())),
            move |editing: &bool| {
                if *editing {
                    rename_field(cx, me)
                } else {
                    div().flex_grow(1.0).min_width(0.0).child(
                        text_bound(move || me.with(|l| l.name.clone()))
                            .truncate(true)
                            .font_weight(move || if item.with(|f| f.has_children) { 600 } else { 400 }),
                    )
                }
            },
        ))
        .child(show(
            move || !cx.data.with(|p| p.read_only),
            move || {
                let sel_actions = sel_actions.clone();
                let id = id.clone();
                let id2 = id.clone();
                row(2.0)
                    .opacity(move || {
                        let l = me.get();
                        if i.hovered() || i.focus_visible() || sel_actions() || l.locked || l.hidden {
                            1.0
                        } else {
                            0.0
                        }
                    })
                    .transition(Properties::OPACITY)
                    .duration_ms(motion::FAST * 1000.0)
                    .child(
                        icon_button(
                            c,
                            "layers-panel-lock",
                            move || {
                                let l = me.get();
                                format!("{} {}", if l.locked { "Unlock" } else { "Lock" }, l.name)
                            },
                            glyphs::lock(),
                            move || cx.toggle(&id, |l| l.locked),
                        )
                        // The tree is one tab stop (its roving row); the keyboard reaches these as Cmd+Shift+L and H.
                        .tab_stop(false)
                        .size(20.0),
                    )
                    .child(
                        icon_button(
                            c,
                            "layers-panel-eye",
                            move || {
                                let l = me.get();
                                format!("{} {}", if l.hidden { "Show" } else { "Hide" }, l.name)
                            },
                            Icon::Eye,
                            move || cx.toggle(&id2, |l| l.hidden),
                        )
                        .tab_stop(false)
                        .size(20.0),
                    )
            },
        ))
}

/// The rename field: its draft lives in this branch; Enter saves, Escape cancels.
fn rename_field(cx: Cx, me: Computed<LayerNode>) -> Div {
    let field = TextField::new(gui::untrack(|| me.with(|l| l.name.clone())));
    let focus = FocusHandle::new();
    gui::on_mounted(move || focus.focus());
    div()
        .flex_grow(1.0)
        .min_width(0.0)
        .child(shadcn::input().field(field).named("layers-panel-rename").map(move |t| {
            t.aria_label("Layer name")
                .track_focus(focus)
                .height(22.0)
                .text_size(13.0)
                .on_key_down(move |ev| {
                    let id = gui::untrack(|| me.with(|l| l.id.clone()));
                    if ev.is(NamedKey::Enter) {
                        cx.rename(&id, field.text());
                        true
                    } else if ev.is(NamedKey::Escape) {
                        cx.renaming.set(None);
                        true
                    } else {
                        false
                    }
                })
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Vec<LayerNode> {
        vec![LayerNode::new("home", "Home", LayerKind::Frame).children(vec![
            LayerNode::new("hero", "Hero", LayerKind::Section).children(vec![
                LayerNode::new("h1", "Headline", LayerKind::Heading),
                LayerNode::new("p", "Intro", LayerKind::Text),
            ]),
            LayerNode::new("grid", "Class grid", LayerKind::Grid),
        ])]
    }

    #[test]
    fn moving_reorders_and_nests_and_refuses_a_cycle() {
        let t = tree();
        let next = move_layer(&t, "p", Some("hero"), 0).expect("moved");
        let hero = find_layer(&next, "hero").expect("hero");
        assert_eq!(
            hero.children.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["p", "h1"]
        );
        let nested = move_layer(&t, "grid", Some("hero"), 9).expect("nested");
        assert_eq!(find_layer(&nested, "hero").map(|h| h.children.len()), Some(3));
        assert_eq!(
            move_layer(&t, "home", Some("h1"), 0),
            None,
            "never into its own subtree"
        );
        assert_eq!(move_layer(&t, "nope", None, 0), None);
    }

    #[test]
    fn rows_flatten_under_open_parents_and_dim_under_hidden_ones() {
        let t = update_layer(&tree(), "hero", &|l| l.hidden = true);
        let rows = flatten(&t, &["home".to_owned(), "hero".to_owned()]);
        let ids: Vec<&str> = rows.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["home", "hero", "h1", "p", "grid"]);
        assert!(rows[2].dimmed && !rows[4].dimmed);
        assert_eq!(rows[2].depth, 2);
        assert_eq!(ancestors(&t, "p"), ["home", "hero"]);
        assert_eq!(flatten(&t, &[]).len(), 1);
    }
}
