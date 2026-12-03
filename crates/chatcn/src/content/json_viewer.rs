//! JSON viewer: a collapsible, searchable tree for tool inputs and outputs. Each row copies its value or its path
//! (JSONPath, `$.labels[0].name`); long strings are cut with a control for the rest; containers with many children
//! page in. Search matches keys and values, highlights them and opens the path to each; Enter and Shift+Enter step
//! through the matches.
//!
//! The tree follows the APG tree view: one tab stop, arrows move and open, Home and End, `C` copies the row's
//! value and `P` its path (heard in a polite live region). Types get quiet hues, and strings keep their quotes, so
//! nothing depends on colour. Nothing animates: rows open and close at once.

use std::collections::{BTreeMap, BTreeSet};

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Div, Element, Icon, NamedKey, Role, Signal, Span, TextField, div, icon, span, text_bound, text_spans};
use shadcn::{ButtonSize, ButtonVariant, button, input};

use crate::Json;
use crate::content::streaming_text::announcer;
use crate::hooks::copy::use_copy;
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// What a JSON viewer shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct JsonViewerProps {
    /// Any JSON value.
    pub data: Value<Json>,
    /// Containers shallower than this start open; 1 by default.
    pub default_expand_depth: usize,
    /// The search it starts with.
    pub default_query: String,
    /// Search, expand all and copy JSON; on by default.
    pub toolbar: Value<bool>,
    /// Strings longer than this are cut; 120 by default.
    pub max_string_length: Value<usize>,
    /// Children shown per container before "Show more"; 100 by default.
    pub page_size: Value<usize>,
    /// The tree's largest height before it scrolls; 360 by default.
    pub max_height: Value<f32>,
    /// The tree's accessible name.
    pub label: Value<String>,
}

impl Default for JsonViewerProps {
    fn default() -> Self {
        Self {
            data: Value::Fixed(Json::Null),
            default_expand_depth: 1,
            default_query: String::new(),
            toolbar: Value::Fixed(true),
            max_string_length: Value::Fixed(120),
            page_size: Value::Fixed(100),
            max_height: Value::Fixed(360.0),
            label: Value::Fixed("JSON".to_owned()),
        }
    }
}

impl JsonViewerProps {
    setters!(default_expand_depth: usize, default_query: String);
    value_setters!(
        /// Set [`data`](Self::data): a value or a closure.
        data: Json,
        /// Set [`toolbar`](Self::toolbar): a value or a closure.
        toolbar: bool,
        /// Set [`max_string_length`](Self::max_string_length): a value or a closure.
        max_string_length: usize,
        /// Set [`page_size`](Self::page_size): a value or a closure.
        page_size: usize,
        /// Set [`max_height`](Self::max_height): a value or a closure.
        max_height: f32,
        /// Set [`label`](Self::label): a value or a closure.
        label: String,
    );
}

/// `key` as a JSONPath step after `parent`: `.name`, `["two words"]`, `[0]`.
#[must_use]
pub fn json_path(parent: &str, key: &PathKey) -> String {
    match key {
        PathKey::Index(i) => format!("{parent}[{i}]"),
        PathKey::Key(k) => {
            let plain = k.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_')
                && k.chars().all(|c| c.is_alphanumeric() || c == '_');
            if plain {
                format!("{parent}.{k}")
            } else {
                format!("{parent}[{}]", Json::String(k.clone()))
            }
        }
    }
}

/// A step in a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathKey {
    /// An object's key.
    Key(String),
    /// An array's index.
    Index(usize),
}

/// What a row is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Kind {
    /// An object or array: open or not, its child count, which.
    Container { open: bool, len: usize, array: bool },
    /// A leaf: its JSON text and type, whole or cut.
    Leaf { text: String, ty: Ty, cut: Option<usize> },
    /// "Show N more" under a paged container.
    More { container: String, left: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ty {
    Str,
    Num,
    Bool,
    Null,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    path: String,
    depth: usize,
    label: Option<String>,
    kind: Kind,
    pos: usize,
    size: usize,
}

/// What the flattening reads.
struct Walk<'a> {
    toggled: &'a BTreeMap<String, bool>,
    default_depth: usize,
    opened_by_search: &'a BTreeSet<String>,
    shown: &'a BTreeMap<String, usize>,
    whole: &'a BTreeSet<String>,
    max_string: usize,
    page: usize,
}

impl Walk<'_> {
    fn open(&self, path: &str, depth: usize) -> bool {
        self.toggled
            .get(path)
            .copied()
            .unwrap_or(depth < self.default_depth || self.opened_by_search.contains(path))
    }
}

/// The visible rows of `v`, depth first.
fn flatten(v: &Json, ctx: &Walk<'_>) -> Vec<Row> {
    let mut out = Vec::new();
    walk(v, "$".to_owned(), 0, None, (1, 1), ctx, &mut out);
    out
}

fn walk(
    v: &Json,
    path: String,
    depth: usize,
    label: Option<String>,
    (pos, size): (usize, usize),
    ctx: &Walk<'_>,
    out: &mut Vec<Row>,
) {
    let children: Option<Vec<(PathKey, &Json)>> = match v {
        Json::Object(m) => Some(m.iter().map(|(k, v)| (PathKey::Key(k.clone()), v)).collect()),
        Json::Array(a) => Some(a.iter().enumerate().map(|(i, v)| (PathKey::Index(i), v)).collect()),
        _ => None,
    };
    let Some(children) = children else {
        let (text, ty) = leaf(v);
        let chars = text.chars().count();
        let cut = (ty == Ty::Str && chars > ctx.max_string.saturating_add(2) && !ctx.whole.contains(&path))
            .then(|| chars.saturating_sub(ctx.max_string));
        out.push(Row {
            path,
            depth,
            label,
            kind: Kind::Leaf { text, ty, cut },
            pos,
            size,
        });
        return;
    };
    let open = ctx.open(&path, depth);
    let len = children.len();
    out.push(Row {
        path: path.clone(),
        depth,
        label,
        kind: Kind::Container {
            open,
            len,
            array: v.is_array(),
        },
        pos,
        size,
    });
    if !open {
        return;
    }
    let shown = ctx.shown.get(&path).copied().unwrap_or(ctx.page).min(len);
    for (i, (key, child)) in children.into_iter().take(shown).enumerate() {
        let label = match &key {
            PathKey::Key(k) => k.clone(),
            PathKey::Index(i) => i.to_string(),
        };
        walk(
            child,
            json_path(&path, &key),
            depth.saturating_add(1),
            Some(label),
            (i.saturating_add(1), len),
            ctx,
            out,
        );
    }
    if shown < len {
        out.push(Row {
            path: format!("{path}#more"),
            depth: depth.saturating_add(1),
            label: None,
            kind: Kind::More {
                container: path,
                left: len.saturating_sub(shown),
            },
            pos: shown.saturating_add(1),
            size: len,
        });
    }
}

fn leaf(v: &Json) -> (String, Ty) {
    match v {
        Json::String(_) => (v.to_string(), Ty::Str),
        Json::Number(n) => (n.to_string(), Ty::Num),
        Json::Bool(b) => (b.to_string(), Ty::Bool),
        _ => ("null".to_owned(), Ty::Null),
    }
}

/// Every path whose key or leaf value contains `query` (case-insensitive), in tree order.
fn matches(v: &Json, query: &str) -> Vec<String> {
    let mut out = Vec::new();
    if query.is_empty() {
        return out;
    }
    let q = query.to_lowercase();
    find(v, "$", None, &q, &mut out);
    out
}

fn find(v: &Json, path: &str, key: Option<&str>, q: &str, out: &mut Vec<String>) {
    let key_hit = key.is_some_and(|k| k.to_lowercase().contains(q));
    match v {
        Json::Object(m) => {
            if key_hit {
                out.push(path.to_owned());
            }
            for (k, c) in m {
                find(c, &json_path(path, &PathKey::Key(k.clone())), Some(k), q, out);
            }
        }
        Json::Array(a) => {
            if key_hit {
                out.push(path.to_owned());
            }
            for (i, c) in a.iter().enumerate() {
                find(c, &json_path(path, &PathKey::Index(i)), None, q, out);
            }
        }
        leafv => {
            if key_hit || leaf(leafv).0.to_lowercase().contains(q) {
                out.push(path.to_owned());
            }
        }
    }
}

/// The ancestors of `paths` (each container a match sits in), which search opens.
fn ancestors(v: &Json, paths: &[String]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let wanted: BTreeSet<&str> = paths.iter().map(String::as_str).collect();
    collect_ancestors(v, "$", &wanted, &mut Vec::new(), &mut out);
    out
}

fn collect_ancestors(
    v: &Json,
    path: &str,
    wanted: &BTreeSet<&str>,
    stack: &mut Vec<String>,
    out: &mut BTreeSet<String>,
) {
    if wanted.contains(path) {
        out.extend(stack.iter().cloned());
    }
    let children: Vec<(PathKey, &Json)> = match v {
        Json::Object(m) => m.iter().map(|(k, v)| (PathKey::Key(k.clone()), v)).collect(),
        Json::Array(a) => a.iter().enumerate().map(|(i, v)| (PathKey::Index(i), v)).collect(),
        _ => return,
    };
    stack.push(path.to_owned());
    for (k, c) in children {
        collect_ancestors(c, &json_path(path, &k), wanted, stack, out);
    }
    stack.pop();
}

/// The containers from the root to `target`, each with the index of the child the way goes through.
fn chain_to(v: &Json, target: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut cur = v;
    let mut path = "$".to_owned();
    while path != target {
        let children: Vec<(PathKey, &Json)> = match cur {
            Json::Object(m) => m.iter().map(|(k, v)| (PathKey::Key(k.clone()), v)).collect(),
            Json::Array(a) => a.iter().enumerate().map(|(i, v)| (PathKey::Index(i), v)).collect(),
            _ => return Vec::new(),
        };
        let next = children.into_iter().enumerate().find_map(|(i, (k, c))| {
            let p = json_path(&path, &k);
            // The child is the target or an ancestor of it (its path then goes on with `.` or `[`).
            let on_way = target == p
                || target
                    .strip_prefix(p.as_str())
                    .is_some_and(|r| r.starts_with(['.', '[']));
            on_way.then_some((i, p, c))
        });
        let Some((i, p, c)) = next else {
            return Vec::new();
        };
        out.push((path, i));
        path = p;
        cur = c;
    }
    out
}

/// Every container's path.
fn containers(v: &Json, path: &str, out: &mut BTreeMap<String, bool>, open: bool) {
    let children: Vec<(PathKey, &Json)> = match v {
        Json::Object(m) => m.iter().map(|(k, v)| (PathKey::Key(k.clone()), v)).collect(),
        Json::Array(a) => a.iter().enumerate().map(|(i, v)| (PathKey::Index(i), v)).collect(),
        _ => return,
    };
    out.insert(path.to_owned(), open);
    for (k, c) in children {
        containers(c, &json_path(path, &k), out, open);
    }
}

/// The value at JSONPath `path`, for a copy.
fn value_at<'a>(v: &'a Json, path: &str) -> Option<&'a Json> {
    let mut cur = v;
    let mut rest = path.strip_prefix('$')?;
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('.') {
            let end = r.find(['.', '[']).unwrap_or(r.len());
            let (k, tail) = r.split_at(end);
            cur = cur.get(k)?;
            rest = tail;
        } else {
            let r = rest.strip_prefix('[')?;
            if r.starts_with('"') {
                // A quoted key: read the JSON string, then step past it and its `]`.
                let mut quoted = serde_json::Deserializer::from_str(r).into_iter::<Json>();
                let key = quoted.next()?.ok()?.as_str()?.to_owned();
                let used = quoted.byte_offset();
                cur = cur.get(key.as_str())?;
                rest = r.get(used.saturating_add(1)..)?;
            } else {
                let close = r.find(']')?;
                let i: usize = r.get(..close)?.parse().ok()?;
                cur = cur.get(i)?;
                rest = r.get(close.saturating_add(1)..)?;
            }
        }
    }
    Some(cur)
}

/// A JSON viewer.
#[must_use]
pub fn json_viewer(props: JsonViewerProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let JsonViewerProps {
            data,
            default_expand_depth,
            default_query,
            toolbar,
            max_string_length,
            page_size,
            max_height,
            label,
        } = props;
        let data = gui::Computed::new(move || crate::read(&data));
        let toggled: Signal<BTreeMap<String, bool>> = Signal::new(BTreeMap::new());
        let shown: Signal<BTreeMap<String, usize>> = Signal::new(BTreeMap::new());
        let whole: Signal<BTreeSet<String>> = Signal::new(BTreeSet::new());
        let field = TextField::new(default_query);
        let query = gui::Computed::new(move || field.text().trim().to_owned());
        let hits = gui::Computed::new(move || data.with(|d| matches(d, &query.get())));
        let opened = gui::Computed::new(move || data.with(|d| hits.with(|h| ancestors(d, h))));
        // The match stepped to; none until Enter first steps (then the first match, not the second).
        let hit: Signal<Option<usize>> = Signal::new(None);
        let page = gui::Computed::new(move || crate::read(&page_size).max(1));
        let rows = gui::Computed::new(move || {
            let (t, s, w, o) = (toggled.get(), shown.get(), whole.get(), opened.get());
            let ctx = Walk {
                toggled: &t,
                default_depth: default_expand_depth,
                opened_by_search: &o,
                shown: &s,
                whole: &w,
                max_string: crate::read(&max_string_length),
                page: page.get(),
            };
            data.with(|d| flatten(d, &ctx))
        });
        let active: Signal<String> = Signal::new("$".to_owned());
        let copier = use_copy();
        let heard = Signal::new(String::new());
        let copy_of = move |path: String, what: char| {
            let value = data.with_untracked(|d| value_at(d, &path).cloned());
            if what == 'p' {
                copier.copy(path.clone());
                heard.set(format!("Copied path {path}"));
            } else if let Some(v) = value {
                copier.copy(serde_json::to_string_pretty(&v).unwrap_or_default());
                heard.set(format!("Copied value of {path}"));
            }
        };
        let toggle = move |path: &str| {
            let now = rows.with_untracked(|r| {
                r.iter().find(|row| row.path == path).and_then(|row| match row.kind {
                    Kind::Container { open, .. } => Some(open),
                    _ => None,
                })
            });
            if let Some(open) = now {
                toggled.update(|t| {
                    t.insert(path.to_owned(), !open);
                });
            }
        };
        let activate = move |row: &Row| match &row.kind {
            Kind::Container { .. } => toggle(&row.path),
            Kind::Leaf { cut: Some(_), .. } => whole.update(|w| {
                w.insert(row.path.clone());
            }),
            Kind::Leaf { .. } => {}
            Kind::More { container, .. } => {
                let page = page.get_untracked();
                shown.update(|s| {
                    let n = s.get(container).copied().unwrap_or(page);
                    s.insert(container.clone(), n.saturating_add(page));
                });
            }
        };
        let step_hit = move |by: isize| {
            let n = hits.with_untracked(Vec::len);
            if n == 0 {
                return;
            }
            let next = match hit.get_untracked() {
                None if by < 0 => n.saturating_sub(1),
                None => 0,
                Some(at) => at
                    .checked_add_signed(by)
                    .map_or(n.saturating_sub(1), |v| v.checked_rem(n).unwrap_or(0)),
            };
            hit.set(Some(next));
            if let Some(p) = hits.with_untracked(|h| h.get(next).cloned()) {
                // Every container on the way pages far enough to show the match.
                let page_now = page.get_untracked();
                let steps = data.with_untracked(|d| chain_to(d, &p));
                shown.update(|s| {
                    for (container, index) in steps {
                        let need = index.saturating_add(1);
                        let at = s.get(&container).copied().unwrap_or(page_now);
                        if at < need {
                            s.insert(container, need);
                        }
                    }
                });
                active.set(p);
            }
        };
        let on_tree_key = move |ev: &gui::KeyEvent| -> bool {
            let all = rows.get_untracked();
            let at = active
                .with_untracked(|a| all.iter().position(|r| &r.path == a))
                .unwrap_or(0);
            let go = |i: usize| {
                if let Some(r) = all.get(i) {
                    active.set(r.path.clone());
                }
            };
            let Some(row) = all.get(at) else {
                return false;
            };
            if ev.is(NamedKey::ArrowDown) {
                go(at.saturating_add(1).min(all.len().saturating_sub(1)));
            } else if ev.is(NamedKey::ArrowUp) {
                go(at.saturating_sub(1));
            } else if ev.is(NamedKey::Home) {
                go(0);
            } else if ev.is(NamedKey::End) {
                go(all.len().saturating_sub(1));
            } else if ev.is(NamedKey::ArrowRight) {
                match row.kind {
                    Kind::Container { open: false, .. } => toggle(&row.path),
                    Kind::Container { open: true, len, .. } if len > 0 => go(at.saturating_add(1)),
                    _ => {}
                }
            } else if ev.is(NamedKey::ArrowLeft) {
                if matches!(row.kind, Kind::Container { open: true, .. }) {
                    toggle(&row.path);
                } else if let Some(parent) = all.get(..at).and_then(|before| {
                    before
                        .iter()
                        .rposition(|r| r.depth < row.depth && matches!(r.kind, Kind::Container { .. }))
                }) {
                    go(parent);
                }
            } else if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                activate(row);
            } else {
                match ev.text.as_deref() {
                    Some("c" | "C") => copy_of(row.path.clone(), 'c'),
                    Some("p" | "P") => copy_of(row.path.clone(), 'p'),
                    _ => return false,
                }
            }
            true
        };
        let tree_label = label;
        let tree = div()
            .named("json-viewer-tree")
            .role(Role::Tree)
            .aria_label(move || Some(crate::read(&tree_label)))
            .focusable()
            .on_key_down(on_tree_key)
            .max_height(move || Length::Px(crate::read(&max_height)))
            .overflow_y(Overflow::Scroll)
            .overflow_x(Overflow::Hidden)
            .padding_y(6.0)
            .font_family(move || c.mono())
            .text_size(12.5)
            .line_height(LineHeight::Px(22.0))
            .child(each(
                move || rows.get(),
                |r: &Row| r.path.clone(),
                move |row| row_view(c, row, active, query, activate, copy_of),
            ));
        let all_open = move |open: bool| {
            let mut all = BTreeMap::new();
            data.with_untracked(|d| containers(d, "$", &mut all, open));
            toggled.set(all);
        };
        let bar = show(
            move || crate::read(&toolbar),
            move || {
                div()
                    .named("json-viewer-toolbar")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .padding(6.0)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .child(
                        div()
                            .flex_grow(1.0)
                            .on_key_down(move |ev| {
                                if ev.is(NamedKey::Enter) {
                                    step_hit(if ev.modifiers.shift { -1 } else { 1 });
                                    true
                                } else if ev.is(NamedKey::Escape) {
                                    field.set_text("");
                                    true
                                } else {
                                    false
                                }
                            })
                            .child(
                                input()
                                    .field(field)
                                    .placeholder("Search keys and values")
                                    .named("json-viewer-search")
                                    .height(28.0),
                            ),
                    )
                    .child(
                        text_bound(move || {
                            let n = hits.with(Vec::len);
                            if query.with(String::is_empty) {
                                String::new()
                            } else if n == 0 {
                                "No matches".to_owned()
                            } else {
                                format!(
                                    "{} of {n}",
                                    hit.get().unwrap_or(0).min(n.saturating_sub(1)).saturating_add(1)
                                )
                            }
                        })
                        .named("json-viewer-count")
                        .tabular_nums(true)
                        .text_size(12.0)
                        .nowrap(true)
                        .text_color(move || c.get().fg_muted),
                    )
                    .child(tool(
                        c,
                        "json-viewer-expand",
                        "Expand all",
                        Icon::ChevronsUpDown,
                        move || all_open(true),
                    ))
                    .child(tool(
                        c,
                        "json-viewer-collapse",
                        "Collapse all",
                        Icon::Minus,
                        move || all_open(false),
                    ))
                    .child(tool(c, "json-viewer-copy", "Copy JSON", Icon::Copy, move || {
                        copier.copy(data.with_untracked(|d| serde_json::to_string_pretty(d).unwrap_or_default()));
                        heard.set("Copied JSON".to_owned());
                    }))
            },
        );
        let _hits_reset = gui::watch(move || query.get(), move |_, _| hit.set(None));
        div()
            .named("json-viewer")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .border(1.0)
            .border_color(move || c.get().border)
            .radius(move || c.get().radius.lg)
            .background(move || c.get().card)
            .overflow(Overflow::Hidden)
            .child(bar)
            .child(tree)
            .child(announcer("json-viewer-status", move || {
                Some(heard.get()).filter(|h| !h.is_empty())
            }))
    })
    .into_element()
}

fn tool(c: ChatcnHandle, name: &'static str, label: &'static str, glyph: Icon, f: impl Fn() + 'static) -> Div {
    button(ButtonVariant::Ghost, ButtonSize::IconXs)
        .named(name)
        .into_div()
        .aria_label(label.to_owned())
        .text_color(move || c.get().fg_subtle)
        .child(icon(glyph).size(14.0))
        .on_click(move |_| f())
}

/// `text` as spans, the parts matching `query` on the amber tint.
fn marked(t: ChatcnTokens, text: &str, query: &str, color: gui::Color) -> Vec<Span> {
    if query.is_empty() {
        return vec![span(text.to_owned()).text_color(color)];
    }
    let lower = text.to_lowercase();
    let q = query.to_lowercase();
    let mut out = Vec::new();
    let mut at = 0_usize;
    while let Some(found) = lower.get(at..).and_then(|rest| rest.find(&q)) {
        let start = at.saturating_add(found);
        let end = start.saturating_add(q.len());
        if lower.len() != text.len() {
            break;
        }
        if let Some(before) = text.get(at..start) {
            out.push(span(before.to_owned()).text_color(color));
        }
        if let Some(hit) = text.get(start..end) {
            out.push(span(hit.to_owned()).text_color(t.fg).background(t.status.amber.bg));
        }
        at = end;
    }
    out.push(span(text.get(at..).unwrap_or_default().to_owned()).text_color(color));
    out
}

fn row_view(
    c: ChatcnHandle,
    row: gui::component::Row<Row, String>,
    active: Signal<String>,
    query: gui::Computed<String>,
    activate: impl Fn(&Row) + Copy + 'static,
    copy_of: impl Fn(String, char) + Copy + 'static,
) -> Div {
    let path = row.key();
    let is_active = {
        let path = path.clone();
        move || active.with(|a| a == &path)
    };
    let active_for_actions = is_active.clone();
    let click_path = path.clone();
    let (copy_value_path, copy_path_path) = (path.clone(), path);
    div()
        .named("json-viewer-row")
        .role(Role::TreeItem)
        .aria_level(move || row.with_item(|r| r.depth.saturating_add(1)))
        .aria_pos_in_set(move || row.with_item(|r| r.pos), move || row.with_item(|r| r.size))
        .aria_expanded(move || {
            row.with_item(|r| match r.kind {
                Kind::Container { open, .. } => Some(open),
                _ => None,
            })
        })
        .aria_selected({
            let is_active = is_active.clone();
            move || Some(is_active())
        })
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .padding_right(8.0)
        .padding_left(move || 8.0 + 14.0 * f32::from(u16::try_from(row.with_item(|r| r.depth)).unwrap_or(u16::MAX)))
        .background(move || is_active().then(|| c.get().fill))
        .cursor(Cursor::Pointer)
        .on_click(move |_| {
            active.set(click_path.clone());
            let r = row.item_untracked();
            if matches!(r.kind, Kind::Container { .. } | Kind::More { .. }) {
                activate(&r);
            }
        })
        .child(
            div()
                .size(12.0)
                .flex_shrink(0.0)
                .text_color(move || c.get().fg_subtle)
                .child(show(
                    move || row.with_item(|r| matches!(r.kind, Kind::Container { .. })),
                    move || {
                        icon(Icon::ChevronRight).size(12.0).rotate(move || {
                            if row.with_item(|r| matches!(r.kind, Kind::Container { open: true, .. })) {
                                90.0
                            } else {
                                0.0
                            }
                        })
                    },
                )),
        )
        .child(
            text_spans(move || {
                let t = c.get();
                let q = query.get();
                row.with_item(|r| {
                    let mut out = Vec::new();
                    if let Some(l) = &r.label {
                        out.extend(marked(t, l, &q, t.fg));
                        out.push(span(": ").text_color(t.fg_subtle));
                    }
                    match &r.kind {
                        Kind::Container { open, len, array } => {
                            let (o, cl) = if *array { ('[', ']') } else { ('{', '}') };
                            let what = if *array { "items" } else { "keys" };
                            out.push(
                                span(if *open {
                                    format!("{o}")
                                } else {
                                    format!("{o}…{cl} {len} {what}")
                                })
                                .text_color(t.fg_subtle),
                            );
                        }
                        Kind::Leaf { text, ty, cut } => {
                            let color = match ty {
                                Ty::Str => t.status.green.fg,
                                Ty::Num => t.status.blue.fg,
                                Ty::Bool => t.status.purple.fg,
                                Ty::Null => t.fg_subtle,
                            };
                            let shown = match cut {
                                Some(left) => {
                                    let keep = text.chars().count().saturating_sub(*left);
                                    text.chars().take(keep).collect::<String>()
                                }
                                None => text.clone(),
                            };
                            out.extend(marked(t, &shown, &q, color));
                            if let Some(left) = cut {
                                out.push(span(format!("… {left} more")).text_color(t.fg_muted).underline(true));
                            }
                        }
                        Kind::More { left, .. } => {
                            out.push(span(format!("Show {left} more")).text_color(t.fg_muted).underline(true));
                        }
                    }
                    out
                })
            })
            .min_width(0.0)
            .flex_grow(1.0)
            .truncate(true)
            .nowrap(true),
        )
        .child(show(active_for_actions, move || {
            let (vp, pp) = (copy_value_path.clone(), copy_path_path.clone());
            div()
                .named("json-viewer-row-actions")
                .display(Display::Flex)
                .gap(2.0)
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::IconXs)
                        .named("json-viewer-copy-value")
                        .into_div()
                        .aria_label("Copy value".to_owned())
                        .text_color(move || c.get().fg_subtle)
                        .child(icon(Icon::Copy).size(12.0))
                        .on_click(move |_| copy_of(vp.clone(), 'c')),
                )
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::IconXs)
                        .named("json-viewer-copy-path")
                        .into_div()
                        .aria_label("Copy path".to_owned())
                        .text_color(move || c.get().fg_subtle)
                        .child(icon(Icon::Route).size(12.0))
                        .on_click(move |_| copy_of(pp.clone(), 'p')),
                )
        }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn paths_are_jsonpath_and_resolve() {
        let v = json!({ "labels": [{ "name": "bug" }], "two words": 1 });
        assert_eq!(json_path("$.labels", &PathKey::Index(0)), "$.labels[0]");
        assert_eq!(json_path("$", &PathKey::Key("two words".into())), "$[\"two words\"]");
        assert_eq!(value_at(&v, "$.labels[0].name"), Some(&json!("bug")));
        assert_eq!(value_at(&v, "$[\"two words\"]"), Some(&json!(1)));
    }

    #[test]
    fn search_finds_keys_and_values_and_opens_their_ancestors() {
        let v = json!({ "pr": { "title": "Fix login", "labels": ["auth"] } });
        let hits = matches(&v, "auth");
        assert_eq!(hits, vec!["$.pr.labels[0]".to_owned()]);
        let open = ancestors(&v, &hits);
        assert!(open.contains("$.pr") && open.contains("$.pr.labels") && open.contains("$"));
    }
}
