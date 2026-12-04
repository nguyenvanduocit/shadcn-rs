//! File tree: the files an agent touched as a tree. Folders first, change markers (letters or dots), churn
//! counts, indentation guides, a dot on a collapsed folder with changes inside, deleted files struck in place,
//! and files that arrive after mount holding a fill that fades once. Above 500 visible rows it draws only what
//! is on screen; keys still reach every row (the tree scrolls the target into view, then focuses it).
//!
//! A tree of tree items with level, place in set, expanded and selected; one tab stop. Down and Up move; Right
//! opens a folder or steps into it; Left closes or steps out; Home and End; Enter opens a file or toggles a
//! folder; Space selects; `*` opens every folder at this level; letters type ahead (one letter repeated cycles).
//! A marker is heard as its word, churn as "48 lines added, 0 removed". The chevron turns over 150 ms when
//! clicked and at once from the keyboard; children appear without a height animation.

use std::collections::BTreeSet;
use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{each, once, show};
use gui::list::{ListState, virtual_each};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Animation, Bind, Callback, Computed, Div, Element, FocusHandle, Icon, Key, Model, NamedKey, Role, Signal, div,
    icon, key_of, text_bound,
};

use crate::code::glyphs;
use crate::code::parts::{FileStatus, bar};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A file or a folder.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct FileTreeNode {
    /// Its name; paths are names joined by `/`.
    pub name: String,
    /// A folder's children (even none); `None` for a file.
    pub children: Option<Vec<FileTreeNode>>,
    /// What changed.
    pub status: Option<FileStatus>,
    /// Lines added and removed.
    pub churn: Option<(usize, usize)>,
    /// Shown but not selectable or openable.
    pub disabled: bool,
}

impl FileTreeNode {
    setters!(
        status: Option<FileStatus>,
        churn: Option<(usize, usize)>,
        disabled: bool,
    );

    /// A file.
    #[must_use]
    pub fn file(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// A folder of `children`.
    #[must_use]
    pub fn folder(name: impl Into<String>, children: Vec<FileTreeNode>) -> Self {
        Self {
            name: name.into(),
            children: Some(children),
            ..Self::default()
        }
    }

    /// Whether this or anything inside has a status.
    #[must_use]
    pub fn changed(&self) -> bool {
        self.status.is_some() || self.children.iter().flatten().any(FileTreeNode::changed)
    }
}

/// How a change shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TreeMarkers {
    /// A, M, D, R.
    #[default]
    Letter,
    /// A small dot: quieter, for narrow panels.
    Dot,
}

/// When rows outside the view are not drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Virtualize {
    /// Above 500 visible rows.
    #[default]
    Auto,
    /// Always.
    On,
    /// Never.
    Off,
}

/// Visible rows above which [`Virtualize::Auto`] windows the tree.
pub const VIRTUALIZE_ABOVE: usize = 500;

/// One visible row of a tree.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct TreeRow {
    /// Its path.
    pub path: String,
    /// Its name.
    pub name: String,
    /// Its depth, from 0.
    pub depth: usize,
    /// A folder.
    pub folder: bool,
    /// An open folder.
    pub open: bool,
    /// Its place among its siblings, from 1.
    pub position: usize,
    /// How many siblings, itself included.
    pub siblings: usize,
    /// Its parent's path.
    pub parent: Option<String>,
    /// Its status.
    pub status: Option<FileStatus>,
    /// Its churn.
    pub churn: Option<(usize, usize)>,
    /// Not selectable.
    pub disabled: bool,
    /// A collapsed folder with changes inside.
    pub changed_inside: bool,
}

/// `nodes` sorted as editors do: folders first, then by name, case aside.
fn sorted(nodes: &[FileTreeNode]) -> Vec<&FileTreeNode> {
    let mut v: Vec<&FileTreeNode> = nodes.iter().collect();
    v.sort_by(|a, b| {
        b.children
            .is_some()
            .cmp(&a.children.is_some())
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    v
}

/// The visible rows of `nodes` with `expanded` folders open.
#[must_use]
pub fn flatten_tree(nodes: &[FileTreeNode], expanded: &BTreeSet<String>) -> Vec<TreeRow> {
    let mut out = Vec::new();
    walk(nodes, None, 0, expanded, &mut out);
    out
}

fn walk(
    nodes: &[FileTreeNode],
    parent: Option<&str>,
    depth: usize,
    expanded: &BTreeSet<String>,
    out: &mut Vec<TreeRow>,
) {
    let list = sorted(nodes);
    let siblings = list.len();
    for (i, n) in list.into_iter().enumerate() {
        let path = match parent {
            Some(p) => format!("{p}/{}", n.name),
            None => n.name.clone(),
        };
        let open = n.children.is_some() && expanded.contains(&path);
        out.push(TreeRow {
            path: path.clone(),
            name: n.name.clone(),
            depth,
            folder: n.children.is_some(),
            open,
            position: i.saturating_add(1),
            siblings,
            parent: parent.map(str::to_owned),
            status: n.status,
            churn: n.churn,
            disabled: n.disabled,
            changed_inside: n.children.is_some() && !open && n.changed(),
        });
        if open && let Some(children) = &n.children {
            walk(children, Some(&path), depth.saturating_add(1), expanded, out);
        }
    }
}

/// Every folder's path.
#[must_use]
pub fn folder_paths(nodes: &[FileTreeNode]) -> Vec<String> {
    fn go(nodes: &[FileTreeNode], parent: Option<&str>, out: &mut Vec<String>) {
        for n in nodes {
            let path = parent.map_or_else(|| n.name.clone(), |p| format!("{p}/{}", n.name));
            if let Some(c) = &n.children {
                out.push(path.clone());
                go(c, Some(&path), out);
            }
        }
    }
    let mut out = Vec::new();
    go(nodes, None, &mut out);
    out
}

/// Every path, folders and files.
fn all_paths(nodes: &[FileTreeNode]) -> BTreeSet<String> {
    fn go(nodes: &[FileTreeNode], parent: Option<&str>, out: &mut BTreeSet<String>) {
        for n in nodes {
            let path = parent.map_or_else(|| n.name.clone(), |p| format!("{p}/{}", n.name));
            if let Some(c) = &n.children {
                go(c, Some(&path), out);
            }
            out.insert(path);
        }
    }
    let mut out = BTreeSet::new();
    go(nodes, None, &mut out);
    out
}

/// The glyph other file lists use for `name`, so they match the tree.
#[must_use]
pub fn file_icon_for(name: &str) -> Icon {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "rs" | "py" | "go" | "rb" | "java" | "kt" | "swift" | "c"
        | "h" | "cpp" | "cs" | "php" | "vue" | "svelte" | "sh" | "css" | "html" | "sql" => Icon::FileCode,
        "json" | "yaml" | "yml" | "toml" | "lock" => Icon::Braces,
        "md" | "mdx" | "txt" | "rst" => Icon::FileText,
        _ => Icon::File,
    }
}

/// What a file tree shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct FileTreeProps {
    /// The top-level nodes.
    pub nodes: Vec<FileTreeNode>,
    /// Letters or dots. Letters by default.
    pub markers: TreeMarkers,
    /// `+12 −3` on files with churn. On by default.
    pub show_churn: bool,
    /// When to draw only what is on screen.
    pub virtualize: Virtualize,
    /// The scroll height; 480 when windowed.
    pub max_height: Option<f32>,
    /// Skeleton rows in the final layout.
    pub loading: bool,
    /// Shown with no nodes.
    pub empty_text: String,
    /// The accessible name. Files by default.
    pub label: String,
}

impl Default for FileTreeProps {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            markers: TreeMarkers::Letter,
            show_churn: true,
            virtualize: Virtualize::Auto,
            max_height: None,
            loading: false,
            empty_text: "No files".to_owned(),
            label: "Files".to_owned(),
        }
    }
}

impl FileTreeProps {
    setters!(
        nodes: Vec<FileTreeNode>,
        markers: TreeMarkers,
        show_churn: bool,
        virtualize: Virtualize,
        max_height: Option<f32>,
        loading: bool,
        empty_text: String,
        label: String,
    );

    /// A tree of `nodes`.
    #[must_use]
    pub fn new(nodes: Vec<FileTreeNode>) -> Self {
        Self {
            nodes,
            ..Self::default()
        }
    }
}

/// A file tree being built.
#[must_use]
pub struct FileTree {
    props: Value<FileTreeProps>,
    expanded: Bind<Vec<String>>,
    expand_all: bool,
    selected: Bind<Option<String>>,
    on_open: Option<Callback<String>>,
}

/// A file tree showing `props` (a value, or a closure); its open folders and selection are its own until bound.
pub fn file_tree<M>(props: impl IntoValue<FileTreeProps, M>) -> FileTree {
    FileTree {
        props: props.into_value(),
        expanded: Bind::default_value(Vec::new()),
        expand_all: false,
        selected: Bind::default_value(None),
        on_open: None,
    }
}

impl FileTree {
    /// The open folders are the caller's, both ways.
    pub fn expanded(mut self, model: impl Into<Model<Vec<String>>>) -> Self {
        self.expanded = self.expanded.with_model(model);
        self
    }

    /// The folders open at first, kept by the tree.
    pub fn default_expanded(mut self, paths: Vec<String>) -> Self {
        self.expanded = self.expanded.with_default(paths);
        self
    }

    /// Every folder open at first.
    pub fn default_expanded_all(mut self) -> Self {
        self.expand_all = true;
        self
    }

    /// Hears every change of the open folders.
    pub fn on_expanded_change(mut self, f: impl Into<Callback<Vec<String>>>) -> Self {
        self.expanded = self.expanded.on_change(f);
        self
    }

    /// The selected path is the caller's, both ways.
    pub fn selected(mut self, model: impl Into<Model<Option<String>>>) -> Self {
        self.selected = self.selected.with_model(model);
        self
    }

    /// The path selected at first.
    pub fn default_selected(mut self, path: Option<String>) -> Self {
        self.selected = self.selected.with_default(path);
        self
    }

    /// Hears every change of selection.
    pub fn on_selected_change(mut self, f: impl Into<Callback<Option<String>>>) -> Self {
        self.selected = self.selected.on_change(f);
        self
    }

    /// Hears a file opened (a click or Enter), with its path.
    pub fn on_open(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open = Some(Callback::new(f));
        self
    }
}

/// The tree's state behind its rows. `Copy`.
#[derive(Clone, Copy)]
struct Tree {
    c: ChatcnHandle,
    data: Computed<FileTreeProps>,
    rows: Computed<Vec<TreeRow>>,
    expanded: once::UseModel<Vec<String>>,
    selected: once::UseModel<Option<String>>,
    open: Signal<Option<Callback<String>>>,
    /// The row holding the tab stop.
    active: Signal<Option<String>>,
    /// A row to focus: it focuses itself (at mount too, when it scrolls into view).
    want: Signal<Option<String>>,
    /// The last move came from the keyboard: the chevron turns at once.
    by_key: Signal<bool>,
    /// Paths that arrived after mount and have not flashed yet.
    fresh: Signal<BTreeSet<String>>,
    typed: Signal<String>,
    typed_timer: Signal<Option<TimerId>>,
    list: ListState,
}

impl Tree {
    fn row(self, path: &str) -> Option<TreeRow> {
        self.rows.with_untracked(|r| r.iter().find(|r| r.path == path).cloned())
    }

    fn index(self, path: &str) -> Option<usize> {
        self.rows.with_untracked(|r| r.iter().position(|r| r.path == path))
    }

    fn focus_row(self, path: &str) {
        self.active.set(Some(path.to_owned()));
        if let Some(i) = self.index(path) {
            self.list.scroll_into_view(u64::try_from(i).unwrap_or(0));
        }
        self.want.set(Some(path.to_owned()));
    }

    fn focus_at(self, i: usize) {
        if let Some(p) = self.rows.with_untracked(|r| r.get(i).map(|r| r.path.clone())) {
            self.focus_row(&p);
        }
    }

    fn set_open(self, path: &str, open: bool) {
        let mut e = self.expanded.get_untracked().unwrap_or_default();
        let has = e.iter().any(|p| p == path);
        if open && !has {
            e.push(path.to_owned());
        } else if !open && has {
            e.retain(|p| p != path);
        } else {
            return;
        }
        self.expanded.set(e);
    }

    fn select(self, path: &str) {
        if self.row(path).is_some_and(|r| !r.disabled) {
            self.selected.set(Some(path.to_owned()));
        }
    }

    fn activate(self, path: &str) {
        let Some(r) = self.row(path) else {
            return;
        };
        if r.disabled {
            return;
        }
        if r.folder {
            self.set_open(path, !r.open);
        } else {
            self.selected.set(Some(path.to_owned()));
            if let Some(f) = self.open.get_untracked() {
                let _ = f.call(path.to_owned());
            }
        }
    }

    /// The row holding the tab stop: the active one, else its nearest visible ancestor, else the selection,
    /// else the first.
    fn tab_stop(self) -> Option<String> {
        let paths: Vec<String> = self.rows.with(|r| r.iter().map(|r| r.path.clone()).collect());
        let visible = |p: &str| paths.iter().any(|q| q == p);
        if let Some(mut a) = self.active.get() {
            loop {
                if visible(&a) {
                    return Some(a);
                }
                match a.rfind('/') {
                    Some(at) => a.truncate(at),
                    None => break,
                }
            }
        }
        self.selected
            .get()
            .flatten()
            .filter(|s| visible(s))
            .or_else(|| paths.first().cloned())
    }

    /// Typeahead: the next visible row after `from` whose name starts with what was typed (one letter repeated
    /// cycles through the rows starting with it).
    fn type_ahead(self, from: &str, ch: &str) {
        if let Some(t) = self.typed_timer.get_untracked() {
            clock::cancel(t);
        }
        let mut typed = self.typed.get_untracked();
        typed.push_str(&ch.to_lowercase());
        let repeat = typed.chars().all(|c| typed.starts_with(c));
        let needle = if repeat { ch.to_lowercase() } else { typed.clone() };
        self.typed.set(typed);
        let typed = self.typed;
        self.typed_timer
            .set(Some(clock::after(Duration::from_millis(500), move || {
                typed.set(String::new())
            })));
        let rows = self.rows.get_untracked();
        let at = rows.iter().position(|r| r.path == from).unwrap_or(0);
        let n = rows.len();
        let start = if repeat { at.saturating_add(1) } else { at };
        let hit = (0..n)
            .map(|k| start.saturating_add(k).checked_rem(n.max(1)).unwrap_or(0))
            .find(|i| rows.get(*i).is_some_and(|r| r.name.to_lowercase().starts_with(&needle)));
        if let Some(i) = hit {
            self.focus_at(i);
        }
    }

    fn key(self, path: &str, ev: &gui::KeyEvent) -> bool {
        let Some(r) = self.row(path) else {
            return false;
        };
        let Some(at) = self.index(path) else {
            return false;
        };
        let last = self.rows.with_untracked(Vec::len).saturating_sub(1);
        self.by_key.set(true);
        if ev.is(NamedKey::ArrowDown) {
            self.focus_at(at.saturating_add(1).min(last));
        } else if ev.is(NamedKey::ArrowUp) {
            self.focus_at(at.saturating_sub(1));
        } else if ev.is(NamedKey::Home) {
            self.focus_at(0);
        } else if ev.is(NamedKey::End) {
            self.focus_at(last);
        } else if ev.is(NamedKey::ArrowRight) {
            if r.folder && !r.open {
                self.set_open(path, true);
            } else if r.folder {
                self.focus_at(at.saturating_add(1).min(last));
            }
        } else if ev.is(NamedKey::ArrowLeft) {
            if r.folder && r.open {
                self.set_open(path, false);
            } else if let Some(p) = &r.parent {
                self.focus_row(p);
            }
        } else if ev.is(NamedKey::Enter) {
            self.activate(path);
        } else if ev.is(NamedKey::Space) {
            self.select(path);
        } else if let Key::Character(ch) = &ev.key {
            let m = ev.modifiers;
            if m.control || m.alt || m.command {
                return false;
            }
            if ch.as_str() == "*" {
                let siblings: Vec<String> = self.rows.with_untracked(|rows| {
                    rows.iter()
                        .filter(|x| x.parent == r.parent && x.folder)
                        .map(|x| x.path.clone())
                        .collect()
                });
                let mut e = self.expanded.get_untracked().unwrap_or_default();
                for s in siblings {
                    if !e.contains(&s) {
                        e.push(s);
                    }
                }
                self.expanded.set(e);
            } else if ch.chars().all(char::is_alphanumeric) && !ch.is_empty() {
                self.type_ahead(path, ch);
            } else {
                return false;
            }
        } else {
            return false;
        }
        true
    }
}

impl IntoElement for FileTree {
    fn into_element(self) -> Element {
        let Self {
            props,
            expanded,
            expand_all,
            selected,
            on_open,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let expanded = if expand_all {
                let all = data.with_untracked(|p| folder_paths(&p.nodes));
                once::use_model(expanded.with_default(all))
            } else {
                once::use_model(expanded)
            };
            let rows = Computed::new(move || {
                let open: BTreeSet<String> = expanded.get().unwrap_or_default().into_iter().collect();
                data.with(|p| flatten_tree(&p.nodes, &open))
            });
            let fresh = Signal::new(BTreeSet::new());
            let paths = move || data.with(|p| all_paths(&p.nodes));
            let _arrivals = gui::watch(paths, move |now, before| {
                let new: Vec<String> = now.difference(before).cloned().collect();
                // A path that left before its row showed is forgotten, not kept to flash on a later return.
                let gone = fresh.with_untracked(|f| !f.is_subset(now));
                if !new.is_empty() || gone {
                    fresh.update(|f| {
                        f.retain(|p| now.contains(p));
                        f.extend(new);
                    });
                }
            });
            let t = Tree {
                c,
                data,
                rows,
                expanded,
                selected: once::use_model(selected),
                open: Signal::new(on_open),
                active: Signal::new(None),
                want: Signal::new(None),
                by_key: Signal::new(false),
                fresh,
                typed: Signal::new(String::new()),
                typed_timer: Signal::new(None),
                list: ListState::new(28.0),
            };
            let windowed = move || match data.with(|p| p.virtualize) {
                Virtualize::On => true,
                Virtualize::Off => false,
                Virtualize::Auto => rows.with(Vec::len) > VIRTUALIZE_ABOVE,
            };
            div().named("file-tree").text_color(move || c.get().fg).child(
                show(move || data.with(|p| p.loading), move || skeleton(c)).or_else(move || {
                    show(
                        move || data.with(|p| p.nodes.is_empty()),
                        move || {
                            text_bound(move || data.with(|p| p.empty_text.clone()))
                                .named("file-tree-empty")
                                .padding(12.0)
                                .text_size(13.0)
                                .text_color(move || c.get().fg_muted)
                        },
                    )
                    .or_else(move || {
                        let tree = move || {
                            div()
                                .named("file-tree-tree")
                                .role(Role::Tree)
                                .aria_label(move || Some(data.with(|p| p.label.clone())))
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                        };
                        show(windowed, move || {
                            tree()
                                .height(move || data.with(|p| p.max_height).unwrap_or(480.0))
                                .child(
                                    virtual_each(
                                        &t.list,
                                        move || u64::try_from(rows.with(Vec::len)).unwrap_or(0),
                                        move |i| {
                                            rows.with(|r| {
                                                usize::try_from(i)
                                                    .ok()
                                                    .and_then(|i| r.get(i))
                                                    .map_or(0, |r| key_of(&r.path))
                                            })
                                        },
                                        move |row| {
                                            let item = Computed::new(move || {
                                                let i = usize::try_from(row.index()).unwrap_or(usize::MAX);
                                                rows.with(|r| r.get(i).cloned().unwrap_or_default())
                                            });
                                            once::component(move || tree_row(t, item)).into_element()
                                        },
                                    )
                                    .flex_grow(1.0)
                                    .min_height(0.0),
                                )
                        })
                        .or_else(move || {
                            tree()
                                .max_height(move || data.with(|p| p.max_height).unwrap_or(f32::INFINITY))
                                .overflow_y(Overflow::Scroll)
                                .child(each(
                                    move || rows.get(),
                                    |r: &TreeRow| r.path.clone(),
                                    move |row| {
                                        let item = Computed::new(move || row.with_item(Clone::clone));
                                        once::component(move || tree_row(t, item)).into_element()
                                    },
                                ))
                        })
                    })
                }),
            )
        })
        .into_element()
    }
}

/// A depth as layout takes it (a tree deeper than `u16` is drawn at that depth).
fn px(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

/// The fill a new file holds, then fades, once: opacity only.
fn flash() -> Animation {
    Animation::new(
        vec![
            Keyframe::new(0.0, Pose::default().opacity(Some(1.0))),
            Keyframe::new(0.4, Pose::default().opacity(Some(1.0))),
        ],
        0.5,
        motion::EASE_OUT,
    )
}

/// One row: guides, chevron, glyph, name, the changed dot, churn and the marker.
fn tree_row(t: Tree, row: Computed<TreeRow>) -> Div {
    let c = t.c;
    let path = Computed::new(move || row.with(|r| r.path.clone()));
    let is = move |p: &Option<String>| path.with(|me| p.as_deref() == Some(me.as_str()));
    let selected = move || {
        t.selected
            .get()
            .flatten()
            .as_ref()
            .is_some_and(|s| path.with(|me| s == me))
    };
    let stop = move || is(&t.tab_stop());
    let focus = FocusHandle::new();
    let wanted = move || t.want.with(|w| is(w));
    // A row that mounts already wanted (scrolled into view by a key) focuses once laid out.
    if gui::untrack(wanted) {
        gui::component::after_layout(move || {
            focus.focus();
            t.want.set(None);
        });
    }
    let _w = gui::watch(wanted, move |hit, _| {
        if *hit {
            focus.focus();
            t.want.set(None);
        }
    });
    let is_fresh = path.with_untracked(|p| t.fresh.with_untracked(|f| f.contains(p)));
    if is_fresh {
        let p = path.get_untracked();
        gui::component::after_layout(move || {
            t.fresh.update(|f| {
                f.remove(&p);
            });
        });
    }
    let i = Interaction::new();
    let depth = move || row.with(|r| r.depth);
    let status = move || row.with(|r| r.status);
    let deleted = move || status() == Some(FileStatus::Deleted);
    let guides = div()
        .aria_hidden(true)
        .position(Position::Absolute)
        .top(0.0)
        .bottom(0.0)
        .left(0.0)
        .child(each(
            move || (0..depth()).collect::<Vec<usize>>(),
            |d| *d,
            move |g| {
                let d = g.key();
                div()
                    .position(Position::Absolute)
                    .top(0.0)
                    .bottom(0.0)
                    .left(15.0 + 14.0 * px(d))
                    .width(1.0)
                    .background(move || c.get().border)
            },
        ));
    div()
        .named("file-tree-row")
        .role(Role::TreeItem)
        .interaction(i)
        .track_focus(focus)
        .focusable()
        .tab_stop(stop)
        .aria_level(move || depth().saturating_add(1))
        .aria_pos_in_set(move || row.with(|r| r.position), move || row.with(|r| r.siblings))
        .aria_expanded(move || row.with(|r| r.folder.then_some(r.open)))
        .aria_selected(move || Some(selected()))
        .unavailable(move || row.with(|r| r.disabled))
        .aria_label(move || {
            row.with(|r| {
                let mut s = r.name.clone();
                if let Some(st) = r.status {
                    s.push_str(&format!(", {}", st.word()));
                }
                if let Some((a, d)) = r.churn {
                    s.push_str(&format!(", {a} lines added, {d} removed"));
                }
                if r.changed_inside {
                    s.push_str(", has changes");
                }
                Some(s)
            })
        })
        .position(Position::Relative)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .height(28.0)
        .flex_shrink(0.0)
        .padding_left(move || 8.0 + 14.0 * px(depth()))
        .padding_right(8.0)
        .radius(move || c.get().radius.sm)
        .text_size(13.0)
        .cursor(Cursor::Pointer)
        .background(move || {
            if selected() {
                Some(c.get().fill_active)
            } else {
                i.hovered().then(|| c.get().fill)
            }
        })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| {
            t.by_key.set(false);
            let p = path.get_untracked();
            t.active.set(Some(p.clone()));
            if row.with_untracked(|r| r.folder) {
                t.select(&p);
            }
            t.activate(&p);
        })
        .on_key_down(move |ev| {
            let p = path.get_untracked();
            t.key(&p, ev)
        })
        .child(guides)
        .child(show(
            move || is_fresh,
            move || {
                div()
                    .named("file-tree-flash")
                    .aria_hidden(true)
                    .position(Position::Absolute)
                    .inset(0.0)
                    .radius(move || c.get().radius.sm)
                    .opacity(0.0)
                    .background(move || c.get().status.green.bg)
                    .animation(flash())
                    .pass_through()
            },
        ))
        .child(
            div()
                .size(14.0)
                .flex_shrink(0.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .child(show(
                    move || row.with(|r| r.folder),
                    move || {
                        gui::icon(Icon::ChevronRight)
                            .named("file-tree-chevron")
                            .size(14.0)
                            .aria_hidden(true)
                            .text_color(move || c.get().fg_subtle)
                            .rotate(move || if row.with(|r| r.open) { 90.0 } else { 0.0 })
                            .transition(Properties::TRANSFORM)
                            .duration_ms(move || if t.by_key.get() { 0.0 } else { motion::FAST * 1000.0 })
                            .ease(motion::EASE_OUT)
                    },
                )),
        )
        .child(
            div()
                .aria_hidden(true)
                .icon_size(14.0)
                .flex_shrink(0.0)
                .text_color(move || c.get().fg_subtle)
                .child(gui::component::dynamic_view(
                    move || row.with(|r| (r.folder, r.open, r.name.clone())),
                    |(folder, open, name)| match (folder, open) {
                        (true, true) => icon(glyphs::folder_open()).into_element(),
                        (true, false) => icon(Icon::Folder).into_element(),
                        _ => icon(file_icon_for(name)).into_element(),
                    },
                )),
        )
        .child(
            text_bound(move || row.with(|r| r.name.clone()))
                .named("file-tree-name")
                .aria_hidden(true)
                .nowrap(true)
                .truncate(true)
                .min_width(0.0)
                .flex_grow(1.0)
                .line_through(deleted)
                .text_color(move || {
                    if deleted() || row.with(|r| r.disabled) {
                        c.get().fg_subtle
                    } else {
                        c.get().fg
                    }
                }),
        )
        .child(show(
            move || row.with(|r| r.changed_inside),
            move || {
                div()
                    .named("file-tree-changed")
                    .aria_hidden(true)
                    .size(6.0)
                    .radius(999.0)
                    .background(move || c.get().status.amber.fg)
            },
        ))
        .child(show(
            move || t.data.with(|p| p.show_churn) && row.with(|r| r.churn.is_some() && !r.folder),
            move || {
                gui::text_spans(move || {
                    let tk = c.get();
                    let (a, d) = row.with(|r| r.churn.unwrap_or_default());
                    vec![
                        gui::span(format!("+{a}")).text_color(tk.status.green.fg),
                        gui::span(" "),
                        gui::span(format!("\u{2212}{d}")).text_color(tk.status.red.fg),
                    ]
                })
                .named("file-tree-churn")
                .aria_hidden(true)
                .font_family(move || c.mono())
                .text_size(11.0)
                .tabular_nums(true)
                .nowrap(true)
            },
        ))
        .child(show(
            move || status().is_some() && !row.with(|r| r.folder),
            move || marker(t, move || status().unwrap_or_default()),
        ))
}

/// A change marker: its letter, or a dot, in the status tint.
fn marker(t: Tree, status: impl Fn() -> FileStatus + Copy + 'static) -> Div {
    let c = t.c;
    let dot = move || t.data.with(|p| p.markers) == TreeMarkers::Dot;
    div()
        .named("file-tree-marker")
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .width(14.0)
        .flex_shrink(0.0)
        .child(
            show(dot, move || {
                div()
                    .size(6.0)
                    .radius(999.0)
                    .background(move || status().tone(&c.get()).fg)
            })
            .or_else(move || {
                text_bound(move || status().letter().to_owned())
                    .font_family(move || c.mono())
                    .text_size(11.0)
                    .font_weight(600)
                    .text_color(move || status().tone(&c.get()).fg)
            }),
        )
}

fn skeleton(c: ChatcnHandle) -> Div {
    [(0.0, 96.0), (14.0, 120.0), (14.0, 80.0), (28.0, 132.0), (0.0, 88.0)]
        .into_iter()
        .fold(
            div()
                .named("file-tree-loading")
                .role(Role::Status)
                .aria_label("Loading files")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column),
            move |list, (indent, w)| {
                list.child(
                    div()
                        .named("file-tree-skeleton")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .height(28.0)
                        .padding_left(8.0 + indent)
                        .child(
                            shadcn::skeleton()
                                .size(14.0)
                                .radius(3.0)
                                .background(move || c.get().fill),
                        )
                        .child(bar(c, w)),
                )
            },
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_sort_first_and_only_open_folders_show_children() {
        let nodes = vec![
            FileTreeNode::file("package.json"),
            FileTreeNode::folder("src", vec![FileTreeNode::file("b.ts"), FileTreeNode::file("A.ts")]),
        ];
        let closed = flatten_tree(&nodes, &BTreeSet::new());
        assert_eq!(
            closed.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
            ["src", "package.json"]
        );
        let open: BTreeSet<String> = ["src".to_owned()].into();
        let rows = flatten_tree(&nodes, &open);
        assert_eq!(
            rows.iter()
                .map(|r| (r.path.as_str(), r.depth, r.position, r.siblings))
                .collect::<Vec<_>>(),
            [
                ("src", 0, 1, 2),
                ("src/A.ts", 1, 1, 2),
                ("src/b.ts", 1, 2, 2),
                ("package.json", 0, 2, 2)
            ]
        );
        assert_eq!(file_icon_for("x.tsx"), Icon::FileCode);
    }
}
