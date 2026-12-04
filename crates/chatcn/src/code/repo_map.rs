//! Repo map: the repository as a treemap by lines of code or by churn. Every file the agent changed is outlined
//! and lettered A, M, D or R (a deleted name is struck), and files it only read are marked as read. Folders sum
//! their files; the layout is squarified so tiles stay near square, folders open in place while they have room,
//! and choosing one zooms into it.
//!
//! One tile takes focus at a time: arrows move to the nearest tile that way, Enter or Space opens a folder or
//! selects a file, Backspace or Escape goes back up. Every tile names its full path, its size or churn and what
//! the agent did, in words, and the footer says the hovered or focused tile. Tiles are placed in shares of the
//! map, so they follow its width without measuring it; `width` is only the shape the squarifier aims for.

use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, FocusHandle, Icon, Live, Model, NamedKey, Role, Signal, div, icon, text,
    text_bound,
};

use crate::code::FileStatus;
use crate::code::parts::{bar, card, outline, pressed};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What the agent did to a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Touched {
    /// Changed it.
    Changed(FileStatus),
    /// Only read it.
    Read,
}

impl Touched {
    /// In words.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Changed(FileStatus::Added) => "added by the agent",
            Self::Changed(FileStatus::Modified) => "modified by the agent",
            Self::Changed(FileStatus::Deleted) => "deleted by the agent",
            Self::Changed(FileStatus::Renamed) => "renamed by the agent",
            Self::Read => "read by the agent",
        }
    }
}

/// A file or folder of the repository.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct RepoNode {
    /// Its name.
    pub name: String,
    /// Its children: a folder has some.
    pub children: Vec<RepoNode>,
    /// Lines of code (files).
    pub size: u64,
    /// Commits in the window (files).
    pub churn: u64,
    /// What the agent did.
    pub touched: Option<Touched>,
}

impl RepoNode {
    /// A file of `size` lines and `churn` commits.
    #[must_use]
    pub fn file(name: impl Into<String>, size: u64, churn: u64) -> Self {
        Self {
            name: name.into(),
            size,
            churn,
            ..Self::default()
        }
    }

    /// A folder of `children`.
    #[must_use]
    pub fn folder(name: impl Into<String>, children: Vec<RepoNode>) -> Self {
        Self {
            name: name.into(),
            children,
            ..Self::default()
        }
    }

    /// The same, touched.
    #[must_use]
    pub fn touched(mut self, t: Touched) -> Self {
        self.touched = Some(t);
        self
    }

    fn is_folder(&self) -> bool {
        !self.children.is_empty()
    }

    /// Its weight by `metric`: a folder sums its files.
    #[must_use]
    pub fn weight(&self, metric: RepoMetric) -> u64 {
        if self.is_folder() {
            self.children
                .iter()
                .fold(0_u64, |t, c| t.saturating_add(c.weight(metric)))
        } else {
            match metric {
                RepoMetric::Size => self.size,
                RepoMetric::Churn => self.churn,
            }
        }
    }

    /// The node at `path` under this one.
    #[must_use]
    pub fn at(&self, path: &[String]) -> Option<&RepoNode> {
        path.iter()
            .try_fold(self, |n, seg| n.children.iter().find(|c| &c.name == seg))
    }
}

/// What a tile's area stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RepoMetric {
    /// Lines of code.
    #[default]
    Size,
    /// Commits in the window.
    Churn,
}

/// One tile of the map: its path, where it sits (in ten-thousandths of the map) and what it is.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct RepoTile {
    /// Its full path.
    pub path: String,
    /// Its name.
    pub name: String,
    /// Left, top, width and height in ten-thousandths of the map.
    pub rect: [u32; 4],
    /// A folder (open in place or closed).
    pub folder: bool,
    /// An open folder: its children are tiles too.
    pub open: bool,
    /// Its weight by the metric.
    pub weight: u64,
    /// What the agent did.
    pub touched: Option<Touched>,
    /// How deep it sits under the shown folder.
    pub depth: usize,
}

/// `v` as a float, without a lossy cast lint.
fn fl(v: u64) -> f32 {
    let chunk = |shift: u32| f32::from(u16::try_from((v >> shift) & 0xffff).unwrap_or(0));
    chunk(48) * 281_474_976_710_656.0 + chunk(32) * 4_294_967_296.0 + chunk(16) * 65_536.0 + chunk(0)
}

/// A share of the map, 0 to 1, in ten-thousandths.
fn tenk(v: f32) -> u32 {
    let v = (v.clamp(0.0, 1.0) * 10_000.0).round();
    // Find the integer by halving: no float-to-int cast.
    let (mut lo, mut hi) = (0_u32, 10_000_u32);
    while lo < hi {
        let mid = lo.saturating_add(hi).saturating_add(1) / 2;
        if f32::from(u16::try_from(mid).unwrap_or(u16::MAX)) <= v {
            lo = mid;
        } else {
            hi = mid.saturating_sub(1);
        }
    }
    lo
}

/// Squarified rectangles for `weights` in `(x, y, w, h)`: rows laid along the shorter side, each kept while it
/// makes its worst aspect ratio better.
fn squarify(weights: &[f32], rect: (f32, f32, f32, f32)) -> Vec<(f32, f32, f32, f32)> {
    let total: f32 = weights.iter().sum();
    let (mut x, mut y, mut w, mut h) = rect;
    if total <= 0.0 || w <= 0.0 || h <= 0.0 {
        return vec![(x, y, 0.0, 0.0); weights.len()];
    }
    let scale = w * h / total;
    let areas: Vec<f32> = weights.iter().map(|v| v * scale).collect();
    let worst = |row: &[f32], side: f32| {
        let s: f32 = row.iter().sum();
        let max = row.iter().copied().fold(0.0_f32, f32::max);
        let min = row.iter().copied().fold(f32::INFINITY, f32::min);
        if s <= 0.0 || min <= 0.0 {
            return f32::INFINITY;
        }
        (side * side * max / (s * s)).max(s * s / (side * side * min))
    };
    let mut out = Vec::with_capacity(areas.len());
    let mut i = 0_usize;
    while i < areas.len() {
        let side = w.min(h);
        let mut end = i.saturating_add(1);
        while end < areas.len() {
            let now = areas.get(i..end).unwrap_or(&[]);
            let next = areas.get(i..end.saturating_add(1)).unwrap_or(&[]);
            if worst(next, side) <= worst(now, side) {
                end = end.saturating_add(1);
            } else {
                break;
            }
        }
        let row = areas.get(i..end).unwrap_or(&[]);
        let s: f32 = row.iter().sum();
        if w >= h {
            // A column at the left.
            let cw = if h > 0.0 { s / h } else { 0.0 };
            let mut cy = y;
            for a in row {
                let ch = if cw > 0.0 { a / cw } else { 0.0 };
                out.push((x, cy, cw, ch));
                cy += ch;
            }
            x += cw;
            w -= cw;
        } else {
            // A row at the top.
            let rh = if w > 0.0 { s / w } else { 0.0 };
            let mut cx = x;
            for a in row {
                let cw = if rh > 0.0 { a / rh } else { 0.0 };
                out.push((cx, y, cw, rh));
                cx += cw;
            }
            y += rh;
            h -= rh;
        }
        i = end;
    }
    out
}

/// The tiles of `root` at `path`, laid in a `width`×`height` px shape by `metric`. A folder opens in place
/// while its tile is at least 120×64 px and it sits less than three levels down.
#[must_use]
pub fn repo_tiles(root: &RepoNode, path: &[String], metric: RepoMetric, width: f32, height: f32) -> Vec<RepoTile> {
    let Some(shown) = root.at(path) else {
        return Vec::new();
    };
    let base = path.join("/");
    let mut out = Vec::new();
    lay(
        shown,
        &base,
        (0.0, 0.0, width, height),
        metric,
        width,
        height,
        0,
        &mut out,
    );
    out
}

#[expect(clippy::too_many_arguments, reason = "one recursive step of the layout")]
fn lay(
    node: &RepoNode,
    prefix: &str,
    rect: (f32, f32, f32, f32),
    metric: RepoMetric,
    width: f32,
    height: f32,
    depth: usize,
    out: &mut Vec<RepoTile>,
) {
    let mut kids: Vec<&RepoNode> = node.children.iter().filter(|c| c.weight(metric) > 0).collect();
    kids.sort_by_key(|c| std::cmp::Reverse(c.weight(metric)));
    let weights: Vec<f32> = kids.iter().map(|c| fl(c.weight(metric))).collect();
    for (kid, (x, y, w, h)) in kids.iter().zip(squarify(&weights, rect)) {
        let path = if prefix.is_empty() {
            kid.name.clone()
        } else {
            format!("{prefix}/{}", kid.name)
        };
        let open = kid.is_folder() && w >= 120.0 && h >= 64.0 && depth < 2;
        out.push(RepoTile {
            path: path.clone(),
            name: kid.name.clone(),
            rect: [tenk(x / width), tenk(y / height), tenk(w / width), tenk(h / height)],
            folder: kid.is_folder(),
            open,
            weight: kid.weight(metric),
            touched: kid.touched,
            depth,
        });
        if open {
            let inset = 3.0;
            lay(
                kid,
                &path,
                (
                    x + inset,
                    y + 20.0,
                    (w - inset * 2.0).max(0.0),
                    (h - 20.0 - inset).max(0.0),
                ),
                metric,
                width,
                height,
                depth.saturating_add(1),
                out,
            );
        }
    }
}

/// What a repo map shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RepoMapProps {
    /// The repository.
    pub root: RepoNode,
    /// What churn counts, in words.
    pub churn_label: String,
    /// The map's height.
    pub height: f32,
    /// The width the squarifier aims for.
    pub width: f32,
    /// Not loaded: a skeleton.
    pub loading: bool,
    /// Why the map could not load and how to fix it.
    pub error: Option<String>,
}

impl Default for RepoMapProps {
    fn default() -> Self {
        Self {
            root: RepoNode::default(),
            churn_label: "commits in 90 days".to_owned(),
            height: 420.0,
            width: 640.0,
            loading: false,
            error: None,
        }
    }
}

impl RepoMapProps {
    setters!(
        root: RepoNode,
        churn_label: String,
        height: f32,
        width: f32,
        loading: bool,
        error: Option<String>,
    );

    /// A map of `root`.
    #[must_use]
    pub fn new(root: RepoNode) -> Self {
        Self {
            root,
            ..Self::default()
        }
    }
}

/// A repo map being built.
#[must_use]
pub struct RepoMap {
    props: Value<RepoMapProps>,
    metric: Bind<RepoMetric>,
    path: Bind<Vec<String>>,
    on_select: Option<Callback<String>>,
    on_retry: Option<Callback<()>>,
}

/// A repo map of `props` (a value, or a closure that reads the tree as it changes).
pub fn repo_map<M>(props: impl IntoValue<RepoMapProps, M>) -> RepoMap {
    RepoMap {
        props: props.into_value(),
        metric: Bind::default(),
        path: Bind::default(),
        on_select: None,
        on_retry: None,
    }
}

impl RepoMap {
    /// The metric is the caller's, both ways.
    pub fn metric(mut self, model: impl Into<Model<RepoMetric>>) -> Self {
        self.metric = self.metric.with_model(model);
        self
    }

    /// The metric at first.
    pub fn default_metric(mut self, m: RepoMetric) -> Self {
        self.metric = self.metric.with_default(m);
        self
    }

    /// Hears the metric change.
    pub fn on_metric_change(mut self, f: impl Into<Callback<RepoMetric>>) -> Self {
        self.metric = self.metric.on_change(f);
        self
    }

    /// The folder shown is the caller's, both ways.
    pub fn path(mut self, model: impl Into<Model<Vec<String>>>) -> Self {
        self.path = self.path.with_model(model);
        self
    }

    /// The folder shown at first.
    pub fn default_path(mut self, path: Vec<String>) -> Self {
        self.path = self.path.with_default(path);
        self
    }

    /// Hears the folder change.
    pub fn on_path_change(mut self, f: impl Into<Callback<Vec<String>>>) -> Self {
        self.path = self.path.on_change(f);
        self
    }

    /// Hears a file chosen, with its full path.
    pub fn on_select(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_select = Some(Callback::new(f));
        self
    }

    /// Shows Try again beside an error.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// The map's state behind its tiles. `Copy`.
#[derive(Clone, Copy)]
struct Map {
    c: ChatcnHandle,
    data: Computed<RepoMapProps>,
    metric: once::UseModel<RepoMetric>,
    path: once::UseModel<Vec<String>>,
    tiles: Computed<Vec<RepoTile>>,
    /// The tile last focused or moved to.
    focused: Signal<Option<String>>,
    /// The tile that holds the tab stop: the last focused while it is shown, else the first.
    stop: Computed<Option<String>>,
    /// The tile that has focus now, for the footer.
    focus_in: Signal<Option<String>>,
    /// The hovered tile, for the footer.
    hovered: Signal<Option<String>>,
    /// A tile to focus: it focuses itself.
    want: Signal<Option<String>>,
}

impl Map {
    fn words(self, t: &RepoTile) -> String {
        let metric = self.metric.get().unwrap_or_default();
        let amount = match metric {
            RepoMetric::Size => format!("{} lines", crate::agents::parts::format_count(t.weight)),
            RepoMetric::Churn => format!("{} {}", t.weight, self.data.with(|p| p.churn_label.clone())),
        };
        let mut s = format!("{}{}, {amount}", t.path, if t.folder { "/" } else { "" });
        if let Some(w) = t.touched {
            s.push_str(&format!(", {}", w.words()));
        }
        s
    }

    fn enter(self, path: &str, on_select: Option<&Callback<String>>) {
        let folder = self
            .tiles
            .with_untracked(|ts| ts.iter().any(|t| t.path == path && t.folder));
        if folder {
            self.path.set(path.split('/').map(str::to_owned).collect());
            // Focus follows into the folder: its first tile.
            let first = self.tiles.with_untracked(|ts| ts.first().map(|t| t.path.clone()));
            self.focused.set(first.clone());
            self.want.set(first);
        } else if let Some(f) = on_select {
            let _ = f.call(path.to_owned());
        }
    }

    fn back(self) -> bool {
        let mut now = self.path.get_untracked().unwrap_or_default();
        if now.is_empty() {
            return false;
        }
        // Focus comes back to the folder it left.
        let left = now.join("/");
        now.pop();
        self.path.set(now);
        self.focused.set(Some(left.clone()));
        self.want.set(Some(left));
        true
    }

    /// The nearest tile from `from` in the direction of `key`.
    fn nearest(self, from: &str, key: NamedKey) -> Option<String> {
        self.tiles.with_untracked(|ts| {
            let center = |t: &RepoTile| {
                let [x, y, w, h] = t.rect.map(|v| f32::from(u16::try_from(v).unwrap_or(u16::MAX)));
                (x + w / 2.0, y + h / 2.0)
            };
            let me = ts.iter().find(|t| t.path == from)?;
            let (mx, my) = center(me);
            ts.iter()
                .filter(|t| t.path != from)
                .filter_map(|t| {
                    let (x, y) = center(t);
                    let (dx, dy) = (x - mx, y - my);
                    let (along, across) = match key {
                        NamedKey::ArrowRight => (dx, dy),
                        NamedKey::ArrowLeft => (-dx, dy),
                        NamedKey::ArrowDown => (dy, dx),
                        _ => (-dy, dx),
                    };
                    (along > 1.0).then(|| (along + across.abs() * 2.0, t.path.clone()))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, p)| p)
        })
    }
}

impl IntoElement for RepoMap {
    fn into_element(self) -> Element {
        let Self {
            props,
            metric,
            path,
            on_select,
            on_retry,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let metric = once::use_model(metric);
            let path = once::use_model(path);
            let tiles = Computed::new(move || {
                let m = metric.get().unwrap_or_default();
                let at = path.get().unwrap_or_default();
                data.with(|p| repo_tiles(&p.root, &at, m, p.width, p.height))
            });
            let focused: Signal<Option<String>> = Signal::new(None);
            let stop = Computed::new(move || {
                tiles.with(|ts| {
                    focused
                        .get()
                        .filter(|f| ts.iter().any(|t| &t.path == f))
                        .or_else(|| ts.first().map(|t| t.path.clone()))
                })
            });
            let map = Map {
                c,
                data,
                metric,
                path,
                tiles,
                focused,
                stop,
                focus_in: Signal::new(None),
                hovered: Signal::new(None),
                want: Signal::new(None),
            };
            let said = move || {
                let target = map.hovered.get().or_else(|| map.focus_in.get());
                target
                    .and_then(|p| tiles.with(|ts| ts.iter().find(|t| t.path == p).map(|t| map.words(t))))
                    .unwrap_or_default()
            };
            let crumbs = move || {
                let at = path.get().unwrap_or_default();
                let root = data.with(|p| p.root.name.clone());
                std::iter::once(root).chain(at).collect::<Vec<_>>().join(" / ")
            };
            let select = on_select.clone();
            card(c, "repo-map")
                .child(
                    div()
                        .named("repo-map-header")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .padding_x(12.0)
                        .height(44.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .child(show(
                            move || path.with(|p| !p.is_empty()).unwrap_or(false),
                            move || {
                                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::IconXs)
                                    .named("repo-map-up")
                                    .into_div()
                                    .aria_label("Back to the parent folder")
                                    .child(icon(Icon::ArrowLeft).size(14.0))
                                    .on_click(move |_| {
                                        let _ = map.back();
                                    })
                            },
                        ))
                        .child(
                            text_bound(crumbs)
                                .named("repo-map-path")
                                .font_family(move || c.mono())
                                .text_size(12.0)
                                .flex_grow(1.0)
                                .truncate(true)
                                .nowrap(true),
                        )
                        .child(
                            div()
                                .role(Role::Group)
                                .aria_label("Size by")
                                .display(Display::Flex)
                                .gap(2.0)
                                .padding(2.0)
                                .radius(move || c.get().radius.md)
                                .border(1.0)
                                .border_color(move || c.get().border)
                                .child(metric_button(map, "repo-map-size", "Lines", RepoMetric::Size))
                                .child(metric_button(map, "repo-map-churn", "Churn", RepoMetric::Churn)),
                        ),
                )
                .child(
                    show(
                        move || data.with(|p| p.loading),
                        move || {
                            div()
                                .named("repo-map-skeleton")
                                .aria_label("Loading the map")
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(10.0)
                                .padding(16.0)
                                .height(move || data.with(|p| p.height))
                                .child(bar(c, 240.0))
                                .child(
                                    shadcn::skeleton()
                                        .flex_grow(1.0)
                                        .radius(move || c.get().radius.md)
                                        .background(move || c.get().fill),
                                )
                        },
                    )
                    .or_else(move || {
                        let retry = on_retry.clone();
                        let select = select.clone();
                        show(
                            move || data.with(|p| p.error.is_some()),
                            move || {
                                let retry = retry.clone();
                                let has = retry.is_some();
                                div()
                                    .named("repo-map-error")
                                    .role(Role::Alert)
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(8.0)
                                    .padding(16.0)
                                    .text_size(13.0)
                                    .child(
                                        icon(Icon::CircleAlert)
                                            .size(14.0)
                                            .text_color(move || c.get().status.red.fg),
                                    )
                                    .child(
                                        text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                                            .flex_grow(1.0),
                                    )
                                    .child(show(
                                        move || has,
                                        move || {
                                            let retry = retry.clone();
                                            outline("repo-map-retry")
                                                .aria_label("Try again")
                                                .child(text("Try again"))
                                                .on_click(move |_| {
                                                    if let Some(f) = &retry {
                                                        let _ = f.call(());
                                                    }
                                                })
                                        },
                                    ))
                            },
                        )
                        .or_else(move || {
                            let select = select.clone();
                            // Off the tree, not the tiles: a show over a Computed that re-runs to an equal value
                            // stalls its branch (GUI-SHOW-DEDUP).
                            show(
                                move || {
                                    let at = path.get().unwrap_or_default();
                                    let m = metric.get().unwrap_or_default();
                                    data.with(|p| p.root.at(&at).is_none_or(|n| n.weight(m) == 0))
                                },
                                move || {
                                    text("No files to map")
                                        .named("repo-map-empty")
                                        .padding(24.0)
                                        .text_size(13.0)
                                        .text_color(move || c.get().fg_muted)
                                },
                            )
                            .or_else(move || {
                                let select = select.clone();
                                div()
                                    .named("repo-map-tiles")
                                    .role(Role::Group)
                                    .aria_label(move || Some(format!("Map of {}", crumbs())))
                                    .position(Position::Relative)
                                    .margin(8.0)
                                    .height(move || data.with(|p| p.height))
                                    .animation(motion::fade_in(if motion::reduced() { 0.12 } else { 0.18 }))
                                    .child(each(
                                        move || tiles.get(),
                                        |t: &RepoTile| t.path.clone(),
                                        move |row| {
                                            let select = select.clone();
                                            once::component(move || tile(map, row, select)).into_element()
                                        },
                                    ))
                            })
                        })
                    }),
                )
                .child(
                    div()
                        .named("repo-map-footer")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(move || Some(said()).filter(|s| !s.is_empty()))
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(12.0)
                        .padding_x(12.0)
                        .height(32.0)
                        .border_top(1.0)
                        .border_color(move || c.get().border)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                        .child(
                            text_bound(move || {
                                let s = said();
                                if s.is_empty() {
                                    "Hover or focus a tile".to_owned()
                                } else {
                                    s
                                }
                            })
                            .aria_hidden(true)
                            .truncate(true)
                            .nowrap(true)
                            .flex_grow(1.0),
                        ),
                )
        })
        .into_element()
    }
}

fn metric_button(map: Map, name: &'static str, label: &'static str, m: RepoMetric) -> Div {
    let c = map.c;
    let on = move || map.metric.get().unwrap_or_default() == m;
    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Xs)
        .named(name)
        .into_div()
        .aria_label(label)
        .aria_pressed(move || pressed(on()))
        .background(move || on().then(|| c.get().fill_active))
        .on_click(move |_| map.metric.set(m))
        .child(text(label))
}

fn tile(map: Map, row: Row<RepoTile, String>, on_select: Option<Callback<String>>) -> Div {
    let c = map.c;
    let key = Signal::new(row.key());
    let i = Interaction::new();
    let focus = FocusHandle::new();
    let is_stop = move || key.with_untracked(|k| map.stop.with(|s| s.as_deref() == Some(k.as_str())));
    let wanted = move || key.with_untracked(|k| map.want.with(|w| w.as_deref() == Some(k.as_str())));
    let _w = gui::watch(wanted, move |hit, _| {
        if *hit {
            focus.focus();
            map.want.set(None);
        }
    });
    // A tile asked for before it existed (a zoom, a step back) takes focus once it is in.
    gui::on_mounted(move || {
        if gui::untrack(wanted) {
            focus.focus();
            map.want.set(None);
        }
    });
    let _f = gui::watch(
        move || focus.is_focused(),
        move |on, _| {
            let k = key.get_untracked();
            if *on {
                map.focused.set(Some(k.clone()));
                map.focus_in.set(Some(k));
            } else if map.focus_in.with_untracked(|f| f.as_deref() == Some(k.as_str())) {
                map.focus_in.set(None);
            }
        },
    );
    let at = move |k: usize| {
        row.with_item(|t| {
            let v = t.rect.get(k).copied().unwrap_or(0);
            pct(f32::from(u16::try_from(v).unwrap_or(u16::MAX)) / 100.0)
        })
    };
    let touched = move || row.with_item(|t| t.touched);
    let open = move || row.with_item(|t| t.open);
    let enter_select = on_select.clone();
    div()
        .named("repo-map-tile")
        .role(Role::Button)
        .interaction(i)
        .track_focus(focus)
        .focusable()
        .tab_stop(is_stop)
        .aria_label(move || Some(row.with_item(|t| map.words(t))))
        .position(Position::Absolute)
        .left(move || at(0))
        .top(move || at(1))
        .width(move || at(2))
        .height(move || at(3))
        .padding(1.5)
        .on_hover(move |h| {
            if h {
                map.hovered.set(Some(key.get_untracked()));
            } else if map
                .hovered
                .with_untracked(|v| v.as_deref() == Some(key.get_untracked().as_str()))
            {
                map.hovered.set(None);
            }
        })
        .on_click(move |_| {
            map.focused.set(Some(key.get_untracked()));
            map.enter(&key.get_untracked(), on_select.as_ref());
        })
        .on_key_down(move |ev| {
            let k = key.get_untracked();
            if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                map.enter(&k, enter_select.as_ref());
                return true;
            }
            if ev.is(NamedKey::Backspace) || ev.is(NamedKey::Escape) {
                return map.back();
            }
            for n in [
                NamedKey::ArrowLeft,
                NamedKey::ArrowRight,
                NamedKey::ArrowUp,
                NamedKey::ArrowDown,
            ] {
                if ev.is(n) {
                    if let Some(next) = map.nearest(&k, n) {
                        map.focused.set(Some(next.clone()));
                        map.want.set(Some(next));
                    }
                    return true;
                }
            }
            false
        })
        .child(
            div()
                .width(pct(100.0))
                .height(pct(100.0))
                .position(Position::Relative)
                .overflow(Overflow::Hidden)
                .radius(move || c.get().radius.sm)
                .border(move || match touched() {
                    Some(Touched::Changed(_)) => 1.5,
                    Some(Touched::Read) => 1.0,
                    None => 1.0,
                })
                .border_color(move || {
                    let t = c.get();
                    match touched() {
                        Some(Touched::Changed(s)) => s.tone(&t).fg,
                        Some(Touched::Read) => t.fg_subtle,
                        None => t.border,
                    }
                })
                .background(move || {
                    let t = c.get();
                    if open() {
                        t.inset
                    } else if i.hovered() {
                        t.fill_hover
                    } else {
                        match touched() {
                            Some(Touched::Changed(s)) => s.tone(&t).bg,
                            _ => t.fill,
                        }
                    }
                })
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .cursor(Cursor::Pointer)
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(4.0)
                .padding_x(5.0)
                .padding_y(3.0)
                .text_size(11.0)
                .child(show(
                    move || row.with_item(|t| t.folder),
                    move || {
                        icon(Icon::Folder)
                            .size(11.0)
                            .aria_hidden(true)
                            .text_color(move || c.get().fg_subtle)
                    },
                ))
                .child(
                    text_bound(move || row.with_item(|t| t.name.clone()))
                        .aria_hidden(true)
                        .font_family(move || c.mono())
                        .line_through(move || touched() == Some(Touched::Changed(FileStatus::Deleted)))
                        .text_color(move || if open() { c.get().fg_muted } else { c.get().fg })
                        .truncate(true)
                        .nowrap(true)
                        .min_width(0.0)
                        .flex_grow(1.0),
                )
                .child(show(
                    move || matches!(touched(), Some(Touched::Changed(_))),
                    move || {
                        text_bound(move || match touched() {
                            Some(Touched::Changed(s)) => s.letter().to_owned(),
                            _ => String::new(),
                        })
                        .named("repo-map-letter")
                        .aria_hidden(true)
                        .font_family(move || c.mono())
                        .font_weight(600)
                        .text_color(move || match touched() {
                            Some(Touched::Changed(s)) => s.tone(&c.get()).fg,
                            _ => c.get().fg,
                        })
                    },
                ))
                .child(show(
                    move || touched() == Some(Touched::Read),
                    move || {
                        icon(Icon::Eye)
                            .named("repo-map-read")
                            .size(11.0)
                            .aria_hidden(true)
                            .text_color(move || c.get().fg_subtle)
                    },
                )),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squarified_tiles_cover_the_map_and_stay_near_square() {
        let rects = squarify(&[6.0, 6.0, 4.0, 3.0, 2.0, 2.0, 1.0], (0.0, 0.0, 600.0, 400.0));
        let area: f32 = rects.iter().map(|r| r.2 * r.3).sum();
        assert!((area - 240_000.0).abs() < 1.0, "{area}");
        let worst = rects.iter().map(|r| (r.2 / r.3).max(r.3 / r.2)).fold(0.0_f32, f32::max);
        assert!(worst < 3.0, "aspect {worst}");
        assert_eq!(tenk(0.5), 5_000);
        assert_eq!(tenk(1.0), 10_000);
        assert!((fl(5_000_000_000) - 5.0e9).abs() < 1.0e3);
    }

    #[test]
    fn folders_sum_their_files_and_open_in_place_while_they_have_room() {
        let root = RepoNode::folder(
            "repo",
            vec![
                RepoNode::folder(
                    "src",
                    vec![RepoNode::file("a.ts", 400, 3), RepoNode::file("b.ts", 200, 9)],
                ),
                RepoNode::file("README.md", 100, 1),
            ],
        );
        assert_eq!(root.weight(RepoMetric::Size), 700);
        assert_eq!(root.weight(RepoMetric::Churn), 13);
        let tiles = repo_tiles(&root, &[], RepoMetric::Size, 640.0, 420.0);
        let src = tiles.iter().find(|t| t.path == "src").expect("src");
        assert!(src.open);
        assert!(tiles.iter().any(|t| t.path == "src/a.ts" && t.depth == 1));
        let zoomed = repo_tiles(&root, &["src".to_owned()], RepoMetric::Size, 640.0, 420.0);
        assert_eq!(zoomed.len(), 2);
        assert!(zoomed.iter().all(|t| t.path.starts_with("src/")));
    }
}
