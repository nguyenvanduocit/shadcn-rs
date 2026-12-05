//! A website crawl as a radial tree: the start page in the middle, one ring per depth of links, each page inside
//! the arc of the page that linked it. Fetched pages are filled ink dots, queued ones hollow, fetching ones blue,
//! skips amber diamonds and failures red squares, so the map reads in grayscale too. Beside it: live counts, a bar
//! per depth (fetched, skipped, failed), the skips grouped by reason, and a windowed log that keeps the reason by
//! every page.
//!
//! The crawl is the caller's: it passes one [`CrawlPage`] per page it knows and the crawl's [`CrawlStatus`]. Pause,
//! Resume, Stop and Retry are offered when the app gives their handlers, read from the props when pressed.

use std::collections::{BTreeMap, HashMap};
use std::f32::consts::TAU;
use std::rc::Rc;
use std::time::Duration;

use gui::component::{each, once, show};
use gui::list::{ListRow, ListState, virtual_each_in};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Element, Icon, Key, Live, NamedKey, Role, Signal, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::ingest_parts::{
    Tone, col, count, glyph, narrow, panel, percent, quiet, row, status_word, tone_color, widen,
};
use crate::data::parts::{canvas, fill, stroke};
use crate::theme::use_chatcn;

glyph! {
    /// A circle holding a square: stop.
    circle_stop, CIRCLE_STOP => "circle-stop", r#"<circle cx="12" cy="12" r="10"/><rect x="9" y="9" width="6" height="6" rx="1"/>"#;
    /// A diamond: skipped.
    diamond, DIAMOND => "diamond", r#"<path d="M2.7 10.3a2.41 2.41 0 0 0 0 3.41l7.59 7.59a2.41 2.41 0 0 0 3.41 0l7.59-7.59a2.41 2.41 0 0 0 0-3.41l-7.59-7.59a2.41 2.41 0 0 0-3.41 0Z"/>"#;
}

/// Where one page of the crawl is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CrawlPageState {
    /// Found, not fetched yet.
    #[default]
    Queued,
    /// Being fetched.
    Fetching,
    /// Fetched.
    Fetched,
    /// Left out; `reason` says why.
    Skipped,
    /// Could not be fetched; `reason` says why.
    Failed,
}

impl CrawlPageState {
    fn look(self) -> (Icon, Tone) {
        match self {
            Self::Queued => (Icon::Circle, Tone::Muted),
            Self::Fetching => (Icon::LoaderCircle, Tone::Busy),
            Self::Fetched => (Icon::Check, Tone::Good),
            Self::Skipped => (diamond(), Tone::Warn),
            Self::Failed => (Icon::CircleX, Tone::Bad),
        }
    }
}

/// One page the crawl knows of.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CrawlPage {
    /// Stable id.
    pub id: String,
    /// Its address or path (`/guides/delays`).
    pub url: String,
    /// Links from the start page (0 is the start page).
    pub depth: usize,
    /// The page that linked it; the start page when `None` or unknown.
    pub parent: Option<String>,
    /// Where it is.
    pub state: CrawlPageState,
    /// Why it was skipped or failed.
    pub reason: Option<String>,
    /// When its state last changed, on any clock; the log shows the latest first.
    pub at: Option<Duration>,
}

impl CrawlPage {
    /// A queued page at `depth`.
    #[must_use]
    pub fn new(id: impl Into<String>, url: impl Into<String>, depth: usize) -> Self {
        Self {
            id: id.into(),
            url: url.into(),
            depth,
            parent: None,
            state: CrawlPageState::Queued,
            reason: None,
            at: None,
        }
    }
    setters!(parent: Option<String>, state: CrawlPageState, reason: Option<String>, at: Option<Duration>);
}

/// Where the whole crawl is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CrawlStatus {
    /// Queued, not started.
    Idle,
    /// Running.
    #[default]
    Crawling,
    /// Paused by the user.
    Paused,
    /// Finished.
    Done,
    /// Stopped by an error; `error` says how to fix it.
    Error,
}

/// Every string the crawl shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CrawlProgressLabels {
    /// Status: not started.
    pub idle: String,
    /// Status: running.
    pub crawling: String,
    /// Status: paused.
    pub paused: String,
    /// Status: finished.
    pub done: String,
    /// Status: stopped by an error.
    pub error: String,
    /// The pause button.
    pub pause: String,
    /// The resume button.
    pub resume: String,
    /// The stop button's name.
    pub stop: String,
    /// The retry button.
    pub retry: String,
    /// Count and log word: fetched.
    pub fetched: String,
    /// Count and log word: queued.
    pub queued: String,
    /// Log word: fetching.
    pub fetching: String,
    /// Count and log word: skipped.
    pub skipped: String,
    /// Count and log word: failed.
    pub failed: String,
    /// The depth 0 row.
    pub start: String,
    /// Before a depth number (`Depth 2`).
    pub depth: String,
    /// The skip reasons' heading.
    pub why_skipped: String,
    /// The log's heading.
    pub log: String,
    /// The log before any page.
    pub log_empty: String,
    /// The map's name, before its facts.
    pub map: String,
}

impl Default for CrawlProgressLabels {
    fn default() -> Self {
        Self {
            idle: "Queued".into(),
            crawling: "Crawling".into(),
            paused: "Paused".into(),
            done: "Crawl finished".into(),
            error: "Crawl stopped".into(),
            pause: "Pause crawl".into(),
            resume: "Resume crawl".into(),
            stop: "Stop crawl".into(),
            retry: "Retry crawl".into(),
            fetched: "Fetched".into(),
            queued: "Queued".into(),
            fetching: "Fetching".into(),
            skipped: "Skipped".into(),
            failed: "Failed".into(),
            start: "Start".into(),
            depth: "Depth".into(),
            why_skipped: "Why pages were skipped".into(),
            log: "Crawl log".into(),
            log_empty: "Waiting for the first page.".into(),
            map: "Crawl map".into(),
        }
    }
}

impl CrawlProgressLabels {
    fn status(&self, s: CrawlStatus) -> String {
        match s {
            CrawlStatus::Idle => self.idle.clone(),
            CrawlStatus::Crawling => self.crawling.clone(),
            CrawlStatus::Paused => self.paused.clone(),
            CrawlStatus::Done => self.done.clone(),
            CrawlStatus::Error => self.error.clone(),
        }
    }
    fn state(&self, s: CrawlPageState) -> String {
        match s {
            CrawlPageState::Queued => self.queued.clone(),
            CrawlPageState::Fetching => self.fetching.clone(),
            CrawlPageState::Fetched => self.fetched.clone(),
            CrawlPageState::Skipped => self.skipped.clone(),
            CrawlPageState::Failed => self.failed.clone(),
        }
    }
    fn depth_name(&self, d: usize) -> String {
        if d == 0 {
            self.start.clone()
        } else {
            format!("{} {d}", self.depth)
        }
    }
}

/// The crawl and what the app can do with it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CrawlProgressProps {
    /// Where the crawl started (`docs.example.com`).
    pub root: String,
    /// Every page the crawl knows.
    pub pages: Vec<CrawlPage>,
    /// Where the crawl is.
    pub status: CrawlStatus,
    /// Why it stopped and how to fix it.
    pub error: Option<String>,
    /// Rings to draw; the deepest page when `None`.
    pub max_depth: Option<usize>,
    /// Log lines kept.
    pub log_limit: usize,
    /// Every string.
    pub labels: CrawlProgressLabels,
    /// Adds Pause while crawling.
    pub on_pause: Option<Callback<()>>,
    /// Adds Resume while paused.
    pub on_resume: Option<Callback<()>>,
    /// Adds Stop while crawling or paused.
    pub on_stop: Option<Callback<()>>,
    /// Adds Retry on an error.
    pub on_retry: Option<Callback<()>>,
}

impl Default for CrawlProgressProps {
    fn default() -> Self {
        Self {
            root: String::new(),
            pages: Vec::new(),
            status: CrawlStatus::default(),
            error: None,
            max_depth: None,
            log_limit: 40,
            labels: CrawlProgressLabels::default(),
            on_pause: None,
            on_resume: None,
            on_stop: None,
            on_retry: None,
        }
    }
}

impl CrawlProgressProps {
    setters!(
        root: String, pages: Vec<CrawlPage>, status: CrawlStatus, error: Option<String>, max_depth: Option<usize>,
        log_limit: usize, labels: CrawlProgressLabels,
    );

    /// Pause the crawl; adds Pause while crawling.
    #[must_use]
    pub fn on_pause(mut self, f: impl Fn() + 'static) -> Self {
        self.on_pause = Some(Callback::new(move |()| f()));
        self
    }
    /// Resume the crawl; adds Resume while paused.
    #[must_use]
    pub fn on_resume(mut self, f: impl Fn() + 'static) -> Self {
        self.on_resume = Some(Callback::new(move |()| f()));
        self
    }
    /// Stop the crawl; adds Stop while crawling or paused.
    #[must_use]
    pub fn on_stop(mut self, f: impl Fn() + 'static) -> Self {
        self.on_stop = Some(Callback::new(move |()| f()));
        self
    }
    /// Retry after an error; adds Retry.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// The crawl progress element.
#[must_use]
pub struct CrawlProgress {
    props: Value<CrawlProgressProps>,
}

/// Show a website crawl as it runs.
pub fn crawl_progress<M>(props: impl IntoValue<CrawlProgressProps, M>) -> CrawlProgress {
    CrawlProgress {
        props: props.into_value(),
    }
}

/// One depth's totals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) struct DepthTotals {
    depth: usize,
    total: usize,
    fetched: usize,
    skipped: usize,
    failed: usize,
}

/// What the map draws for one page: its place in polar terms and its state.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placed {
    depth: usize,
    angle: f32,
    parent: Option<(usize, f32)>,
    state: CrawlPageState,
}

/// Everything derived from the pages once per change.
#[derive(Clone, Debug, PartialEq, Default)]
struct Digest {
    counts: [usize; 5],
    depths: Vec<DepthTotals>,
    reasons: Vec<(String, usize)>,
    placed: Vec<Placed>,
    rings: usize,
    /// Every page, whatever its depth.
    total: usize,
    log: Rc<Vec<CrawlPage>>,
}

fn slot(s: CrawlPageState) -> usize {
    match s {
        CrawlPageState::Fetched => 0,
        CrawlPageState::Queued => 1,
        CrawlPageState::Skipped => 2,
        CrawlPageState::Failed => 3,
        CrawlPageState::Fetching => 4,
    }
}

/// Lay pages out on rings: each page takes a share of its parent's arc in proportion to its subtree, and sits in
/// the middle of it. Pages whose parent is missing (or not one ring in) hang off the start page; a cycle cannot
/// form because a parent must be one ring closer.
fn place(pages: &[CrawlPage]) -> Vec<Placed> {
    let mut first: HashMap<&str, usize> = HashMap::new();
    for (i, p) in pages.iter().enumerate() {
        first.entry(p.id.as_str()).or_insert(i);
    }
    let root = pages.iter().position(|p| p.depth == 0);
    let parent_of = |i: usize| -> Option<usize> {
        let p = pages.get(i)?;
        if p.depth == 0 {
            return None;
        }
        p.parent
            .as_deref()
            .and_then(|id| first.get(id).copied())
            .filter(|&j| pages.get(j).is_some_and(|q| q.depth.saturating_add(1) == p.depth))
            .or(root)
    };
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); pages.len()];
    let mut tops = Vec::new();
    for i in 0..pages.len() {
        if first.get(pages.get(i).map_or("", |p| p.id.as_str())) != Some(&i) {
            continue;
        }
        match parent_of(i) {
            Some(j) if j != i => {
                if let Some(c) = children.get_mut(j) {
                    c.push(i);
                }
            }
            _ => tops.push(i),
        }
    }
    // Subtree weights, deepest first (a parent is always one ring in).
    let mut order: Vec<usize> = (0..pages.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(pages.get(i).map_or(0, |p| p.depth)));
    let mut weight = vec![1_usize; pages.len()];
    for &i in &order {
        let w: usize = children
            .get(i)
            .map_or(0, |c| c.iter().map(|&k| weight.get(k).copied().unwrap_or(1)).sum());
        if let Some(slot) = weight.get_mut(i) {
            *slot = w.max(1);
        }
    }
    let mut out: Vec<Option<Placed>> = vec![None; pages.len()];
    // A page, its arc (from, to) and its parent's place (depth, angle).
    type Arc = (usize, f32, f32, Option<(usize, f32)>);
    let mut stack: Vec<Arc> = Vec::new();
    let total: usize = tops.iter().map(|&i| weight.get(i).copied().unwrap_or(1)).sum();
    let mut at = 0.0_f32;
    for &i in &tops {
        let share = TAU * narrow(widen(weight.get(i).copied().unwrap_or(1)) / widen(total.max(1)));
        stack.push((i, at, at + share, None));
        at += share;
    }
    while let Some((i, a0, a1, parent)) = stack.pop() {
        let Some(p) = pages.get(i) else { continue };
        let angle = (a0 + a1) / 2.0;
        if let Some(slot) = out.get_mut(i) {
            *slot = Some(Placed {
                depth: p.depth,
                angle,
                parent,
                state: p.state,
            });
        }
        let kids = children.get(i).cloned().unwrap_or_default();
        let sum: usize = kids.iter().map(|&k| weight.get(k).copied().unwrap_or(1)).sum();
        let mut from = a0;
        for k in kids {
            let share = (a1 - a0) * narrow(widen(weight.get(k).copied().unwrap_or(1)) / widen(sum.max(1)));
            stack.push((k, from, from + share, Some((p.depth, angle))));
            from += share;
        }
    }
    out.into_iter().flatten().collect()
}

fn digest(p: &CrawlProgressProps) -> Digest {
    let mut counts = [0_usize; 5];
    let deepest = p.pages.iter().map(|x| x.depth).max().unwrap_or(0);
    let rings = p.max_depth.unwrap_or(deepest).max(1);
    let mut depths: Vec<DepthTotals> = (0..=rings)
        .map(|depth| DepthTotals {
            depth,
            ..DepthTotals::default()
        })
        .collect();
    let mut reasons: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for (i, page) in p.pages.iter().enumerate() {
        if let Some(c) = counts.get_mut(slot(page.state)) {
            *c = c.saturating_add(1);
        }
        // A page deeper than the rings (a `max_depth` below the deepest page) counts in the outermost ring.
        if let Some(d) = depths.get_mut(page.depth.min(rings)) {
            d.total = d.total.saturating_add(1);
            match page.state {
                CrawlPageState::Fetched => d.fetched = d.fetched.saturating_add(1),
                CrawlPageState::Skipped => d.skipped = d.skipped.saturating_add(1),
                CrawlPageState::Failed => d.failed = d.failed.saturating_add(1),
                _ => {}
            }
        }
        if page.state == CrawlPageState::Skipped {
            let r = page.reason.clone().unwrap_or_else(|| "No reason given".into());
            let e = reasons.entry(r).or_insert((0, i));
            e.0 = e.0.saturating_add(1);
        }
    }
    // Queued pages count as fetched-to-be in the queued total (the counts row shows fetching as queued too).
    counts[1] = counts[1].saturating_add(counts[4]);
    let mut reasons: Vec<(String, (usize, usize))> = reasons.into_iter().collect();
    reasons.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.1.1.cmp(&b.1.1)));
    let mut log: Vec<&CrawlPage> = p.pages.iter().filter(|x| x.state != CrawlPageState::Queued).collect();
    // Fetching first, then the latest change first; pages without a time keep their order at the end.
    log.sort_by(|a, b| {
        (b.state == CrawlPageState::Fetching)
            .cmp(&(a.state == CrawlPageState::Fetching))
            .then(b.at.is_some().cmp(&a.at.is_some()))
            .then(b.at.cmp(&a.at))
    });
    let mut seen = std::collections::HashSet::new();
    let log: Vec<CrawlPage> = log
        .into_iter()
        .filter(|x| seen.insert(x.id.as_str()))
        .take(p.log_limit)
        .cloned()
        .collect();
    Digest {
        counts,
        depths,
        reasons: reasons.into_iter().map(|(r, (n, _))| (r, n)).collect(),
        placed: place(&p.pages),
        rings,
        total: p.pages.len(),
        log: Rc::new(log),
    }
}

const MAP: f32 = 240.0;

/// Picks one handler out of the live props.
type Pick = fn(&CrawlProgressProps) -> Option<Callback<()>>;
const LINE: f32 = 24.0;

impl IntoElement for CrawlProgress {
    fn into_element(self) -> Element {
        let source = self.props;
        once::component(move || {
            let c = use_chatcn();
            let live = source.clone();
            let data = Computed::new(move || crate::read(&live));
            let d = Computed::new(move || data.with(digest));
            let status = move || data.with(|p| p.status);
            let hovered: Signal<Option<usize>> = Signal::new(None);
            let handlers = source;
            let call: Rc<dyn Fn(Pick)> = Rc::new(move |pick| {
                if let Some(f) = gui::untrack(|| pick(&crate::read(&handlers))) {
                    let _called = f.call(());
                }
            });
            let label = move |f: fn(&CrawlProgressLabels) -> String| data.with(|p| f(&p.labels));

            // Header: root, status, controls.
            let (call_a, call_b, call_c) = (call.clone(), call.clone(), call.clone());
            let header = col(8.0)
                .padding_x(16.0)
                .padding_y(12.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(
                    row(8.0)
                        .child(
                            div()
                                .text_color(move || c.get().fg_muted)
                                .child(glyph(Icon::Globe, 16.0)),
                        )
                        .child(
                            text_bound(move || data.with(|p| p.root.clone()))
                                .named("crawl-progress-root")
                                .font_family(move || c.mono())
                                .text_size(14.0)
                                .truncate(true),
                        )
                        .child(
                            status_word(
                                c,
                                "crawl-progress-status",
                                move || match status() {
                                    CrawlStatus::Idle => (Icon::Clock, Tone::Muted),
                                    CrawlStatus::Crawling => (Icon::LoaderCircle, Tone::Muted),
                                    CrawlStatus::Paused => (Icon::Minus, Tone::Muted),
                                    CrawlStatus::Done => (Icon::Check, Tone::Good),
                                    CrawlStatus::Error => (Icon::CircleAlert, Tone::Bad),
                                },
                                move || data.with(|p| p.labels.status(p.status)),
                            )
                            .role(Role::Status)
                            .aria_live(Live::Polite),
                        )
                        .child(div().flex_grow(1.0))
                        .child(show(
                            move || data.with(|p| p.status == CrawlStatus::Crawling && p.on_pause.is_some()),
                            move || {
                                let call = call_a.clone();
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .child(text_bound(move || label(|l| l.pause.clone())))
                                    .into_div()
                                    .named("crawl-progress-pause")
                                    .on_click(move |_| call(|p| p.on_pause.clone()))
                            },
                        ))
                        .child(show(
                            move || data.with(|p| p.status == CrawlStatus::Paused && p.on_resume.is_some()),
                            move || {
                                let call = call_b.clone();
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .child(text_bound(move || label(|l| l.resume.clone())))
                                    .into_div()
                                    .named("crawl-progress-resume")
                                    .on_click(move |_| call(|p| p.on_resume.clone()))
                            },
                        ))
                        .child(show(
                            move || {
                                data.with(|p| {
                                    matches!(p.status, CrawlStatus::Crawling | CrawlStatus::Paused)
                                        && p.on_stop.is_some()
                                })
                            },
                            move || {
                                let call = call_c.clone();
                                button(ButtonVariant::Ghost, ButtonSize::IconSm)
                                    .child(glyph(circle_stop(), 14.0))
                                    .into_div()
                                    .named("crawl-progress-stop")
                                    .hit_slop(8.0)
                                    .aria_label(move || Some(label(|l| l.stop.clone())))
                                    .on_click(move |_| call(|p| p.on_stop.clone()))
                            },
                        ))
                        .child(show(
                            move || data.with(|p| p.status == CrawlStatus::Error && p.on_retry.is_some()),
                            move || {
                                let call = call.clone();
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .child(glyph(Icon::RotateCcw, 14.0))
                                    .child(text_bound(move || label(|l| l.retry.clone())))
                                    .into_div()
                                    .named("crawl-progress-retry")
                                    .on_click(move |_| call(|p| p.on_retry.clone()))
                            },
                        )),
                )
                .child(show(
                    move || data.with(|p| p.status == CrawlStatus::Error && p.error.is_some()),
                    move || {
                        quiet(c, move || data.with(|p| p.error.clone().unwrap_or_default()))
                            .named("crawl-progress-error")
                    },
                ));

            // Counts.
            let cell = move |k: usize, look: (Icon, Tone), word: fn(&CrawlProgressLabels) -> String| {
                col(4.0)
                    .flex_grow(1.0)
                    .flex_basis(0.0)
                    .child(
                        row(6.0)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                            .child(
                                div()
                                    .text_color(move || tone_color(&c.get(), look.1))
                                    .child(glyph(look.0, 13.0)),
                            )
                            .child(text_bound(move || label(word))),
                    )
                    .child(
                        text_bound(move || {
                            d.with(|d| count(u64::try_from(d.counts.get(k).copied().unwrap_or(0)).unwrap_or(0)))
                        })
                        .named("crawl-progress-count")
                        .text_size(18.0)
                        .font_weight(600)
                        .tabular_nums(true),
                    )
            };
            let counts = row(16.0)
                .align_items(Align::Start)
                .padding_x(16.0)
                .padding_y(14.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(cell(0, CrawlPageState::Fetched.look(), |l| l.fetched.clone()))
                .child(cell(1, (Icon::Circle, Tone::Muted), |l| l.queued.clone()))
                .child(cell(2, CrawlPageState::Skipped.look(), |l| l.skipped.clone()))
                .child(cell(3, CrawlPageState::Failed.look(), |l| l.failed.clone()));

            // The map.
            let map = div()
                .named("crawl-progress-map")
                .role(Role::Image)
                .aria_label(move || {
                    let (fetched, total, rings) = d.with(|d| (d.counts[0], d.total, d.rings));
                    Some(format!(
                        "{}, {}% fetched, {rings} {}",
                        label(|l| l.map.clone()),
                        percent(widen(fetched), widen(total)),
                        if rings == 1 { "depth" } else { "depths" }
                    ))
                })
                .size(MAP)
                .flex_shrink(0.0)
                .child(
                    canvas(move || {
                        let t = c.get();
                        let lit = hovered.get();
                        d.with(|d| {
                            let mid = MAP / 2.0;
                            let step = (mid - 8.0) / narrow(widen(d.rings.max(1)));
                            let at = |depth: usize, angle: f32| {
                                // Deeper pages sit on the outermost ring, never off the canvas.
                                let r = step * narrow(widen(depth.min(d.rings.max(1))));
                                (mid + r * angle.sin(), mid - r * angle.cos())
                            };
                            let mut out = Vec::new();
                            for ring in 1..=d.rings {
                                let r = step * narrow(widen(ring));
                                let on = lit == Some(ring);
                                out.push(stroke(
                                    gui::Path::circle(mid, mid, r),
                                    if on { t.fg_muted } else { t.border },
                                    if on { 1.5 } else { 1.0 },
                                    if on { None } else { Some(&[2.0, 3.0]) },
                                ));
                            }
                            for p in &d.placed {
                                if let Some((pd, pa)) = p.parent {
                                    let (x0, y0) = at(pd, pa);
                                    let (x1, y1) = at(p.depth, p.angle);
                                    out.push(stroke(
                                        gui::Path::builder().move_to(x0, y0).line_to(x1, y1),
                                        t.border_strong,
                                        1.0,
                                        None,
                                    ));
                                }
                            }
                            for p in &d.placed {
                                let (x, y) = at(p.depth, p.angle);
                                let big = lit == Some(p.depth);
                                let r = if big { 3.5 } else { 2.5 };
                                out.push(match p.state {
                                    CrawlPageState::Fetched => fill(gui::Path::circle(x, y, r), t.fg),
                                    CrawlPageState::Fetching => fill(gui::Path::circle(x, y, r), t.status.blue.fg),
                                    CrawlPageState::Queued => stroke(gui::Path::circle(x, y, r), t.fg_muted, 1.0, None),
                                    CrawlPageState::Skipped => stroke(
                                        gui::Path::builder()
                                            .move_to(x, y - r - 0.5)
                                            .line_to(x + r + 0.5, y)
                                            .line_to(x, y + r + 0.5)
                                            .line_to(x - r - 0.5, y)
                                            .close(),
                                        t.status.amber.fg,
                                        1.2,
                                        None,
                                    ),
                                    CrawlPageState::Failed => fill(
                                        crate::data::parts::rounded(x - r, y - r, r * 2.0, r * 2.0, 0.5),
                                        t.status.red.fg,
                                    ),
                                });
                            }
                            out
                        })
                    })
                    .position(Position::Absolute)
                    .inset(0.0)
                    .aria_hidden(true)
                    .pass_through(),
                );

            // Depth rows and skip reasons.
            let depths = col(14.0)
                .flex_grow(1.0)
                .child(each(
                    move || d.with(|d| d.depths.clone()),
                    |x| x.depth,
                    move |r| {
                        let depth = r.with_item(|x| x.depth);
                        gui::on_cleanup(move || {
                            if hovered.get_untracked() == Some(depth) {
                                hovered.set(None);
                            }
                        });
                        let share = move |k: fn(&DepthTotals) -> usize| {
                            r.with_item(|x| pct(narrow(widen(k(x)) / widen(x.total.max(1)) * 100.0)))
                        };
                        row(12.0)
                            .named("crawl-progress-depth")
                            .on_hover(move |on| {
                                if on {
                                    hovered.set(Some(depth));
                                } else if hovered.get_untracked() == Some(depth) {
                                    hovered.set(None);
                                }
                            })
                            .child(
                                text_bound(move || data.with(|p| p.labels.depth_name(depth)))
                                    .width(80.0)
                                    .text_size(13.0)
                                    .text_color(move || {
                                        if hovered.get() == Some(depth) {
                                            c.get().fg
                                        } else {
                                            c.get().fg_muted
                                        }
                                    }),
                            )
                            .child(
                                row(0.0)
                                    .aria_hidden(true)
                                    .flex_grow(1.0)
                                    .height(4.0)
                                    .radius(999.0)
                                    .overflow(Overflow::Hidden)
                                    .background(move || c.get().fill)
                                    .child(seg(move || share(|x| x.fetched), move || c.get().fg))
                                    .child(seg(move || share(|x| x.skipped), move || c.get().status.amber.fg))
                                    .child(seg(move || share(|x| x.failed), move || c.get().status.red.fg)),
                            )
                            .child(
                                text_bound(move || r.with_item(|x| format!("{} / {}", x.fetched, x.total)))
                                    .named("crawl-progress-depth-count")
                                    .min_width(48.0)
                                    .text_align(TextAlign::Right)
                                    .text_size(12.0)
                                    .tabular_nums(true),
                            )
                    },
                ))
                .child(show(
                    move || d.with(|d| !d.reasons.is_empty()),
                    move || {
                        col(6.0)
                            .named("crawl-progress-reasons")
                            .padding_top(8.0)
                            .child(quiet(c, move || label(|l| l.why_skipped.clone())).font_weight(500))
                            .child(each(
                                move || d.with(|d| d.reasons.clone()),
                                |(r, _)| r.clone(),
                                move |r| {
                                    row(10.0)
                                        .padding_left(12.0)
                                        .text_size(13.0)
                                        .child(
                                            text_bound(move || r.with_item(|x| x.1.to_string()))
                                                .font_weight(600)
                                                .tabular_nums(true)
                                                .min_width(12.0),
                                        )
                                        .child(
                                            text_bound(move || r.with_item(|x| x.0.clone()))
                                                .text_color(move || c.get().fg_muted)
                                                .truncate(true),
                                        )
                                },
                            ))
                    },
                ));

            // The log: windowed, keyboard scrollable, quiet while crawling.
            let list = ListState::new(LINE);
            list.fit_rows(Some(LINE * 8.0));
            let at = move |i: u64| d.with(|d| usize::try_from(i).ok().and_then(|i| d.log.get(i)).cloned());
            let log = virtual_each_in(
                &list,
                move || d.with(|d| u64::try_from(d.log.len()).unwrap_or(0)),
                move |i| at(i).map_or(i, |p| gui::key_of(&p.id)),
                move |r: ListRow| {
                    let page = move || at(r.index()).unwrap_or_else(|| CrawlPage::new("", "", 0));
                    row(10.0)
                        .named("crawl-progress-line")
                        .height(LINE)
                        .aria_label(move || {
                            let p = page();
                            Some(match &p.reason {
                                Some(why) => format!("{} {}, {why}", data.with(|x| x.labels.state(p.state)), p.url),
                                None => format!("{} {}", data.with(|x| x.labels.state(p.state)), p.url),
                            })
                        })
                        .child(
                            div()
                                .text_color(move || tone_color(&c.get(), page().state.look().1))
                                .child(gui::component::dynamic_view(
                                    move || page().state.look().0,
                                    |g: &Icon| glyph(*g, 14.0),
                                )),
                        )
                        .child(
                            text_bound(move || page().url)
                                .font_family(move || c.mono())
                                .text_size(12.0)
                                .truncate(true)
                                .flex_grow(1.0)
                                .aria_hidden(true),
                        )
                        .child(
                            text_bound(move || {
                                let p = page();
                                match (p.state, &p.reason) {
                                    (_, Some(why)) => why.clone(),
                                    (CrawlPageState::Fetched, None) => data.with(|x| x.labels.depth_name(p.depth)),
                                    _ => String::new(),
                                }
                            })
                            .aria_hidden(true)
                            .text_size(12.0)
                            .flex_shrink(0.0)
                            .text_color(move || {
                                if page().state == CrawlPageState::Failed {
                                    c.get().status.red.fg
                                } else {
                                    c.get().fg_muted
                                }
                            }),
                        )
                },
                move |viewport| {
                    viewport
                        .named("crawl-progress-log")
                        .role(Role::Log)
                        .aria_label(move || Some(label(|l| l.log.clone())))
                        .aria_live(move || {
                            if matches!(status(), CrawlStatus::Crawling) {
                                Live::Off
                            } else {
                                Live::Polite
                            }
                        })
                        .focusable()
                        .on_key_down(move |e| {
                            let top = gui::untrack(|| list.anchor().row);
                            let n = gui::untrack(|| d.with(|d| u64::try_from(d.log.len()).unwrap_or(0)));
                            let next = match e.key {
                                Key::Named(NamedKey::ArrowUp) => top.saturating_sub(1),
                                Key::Named(NamedKey::ArrowDown) => top.saturating_add(1),
                                Key::Named(NamedKey::PageUp) => top.saturating_sub(8),
                                Key::Named(NamedKey::PageDown) => top.saturating_add(8),
                                Key::Named(NamedKey::Home) => 0,
                                Key::Named(NamedKey::End) => n,
                                _ => return false,
                            };
                            list.scroll_to_row(next.min(n.saturating_sub(1)));
                            true
                        })
                },
            );

            panel(c, "crawl-progress")
                .role(Role::Region)
                .aria_label(move || Some(data.with(|p| format!("{} {}", p.labels.crawling, p.root))))
                .radius(move || c.get().radius.xl)
                .child(header)
                .child(counts)
                .child(
                    row(24.0)
                        .align_items(Align::Start)
                        .padding(16.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .child(map)
                        .child(depths),
                )
                .child(
                    col(6.0)
                        .padding_x(16.0)
                        .padding_y(12.0)
                        .child(quiet(c, move || label(|l| l.log.clone())).font_weight(500))
                        .child(show(
                            move || d.with(|d| d.log.is_empty()),
                            move || quiet(c, move || label(|l| l.log_empty.clone())).named("crawl-progress-log-empty"),
                        ))
                        .child(log),
                )
        })
        .into_element()
    }
}

/// One segment of a depth bar, `width` of the track, growing over 300 ms.
fn seg(width: impl Fn() -> gui::style::Length + 'static, color: impl Fn() -> gui::Color + 'static) -> gui::Div {
    let s = div().height(pct(100.0)).flex_shrink(0.0).width(width).background(color);
    if crate::motion::reduced() {
        s
    } else {
        s.transition(Properties::WIDTH).duration_ms(300.0)
    }
}
