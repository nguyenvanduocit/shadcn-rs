//! Leaderboard: ranked models with confidence intervals drawn as whiskers on one shared axis, honest shared ranks, a
//! task filter and the rank change since the last run. A model's rank is one plus the number of models that beat it
//! with no overlap ([`rank_entries`]), so models that cannot be told apart share a rank and a bracket ties them in
//! the rank column. Hovering or focusing a row drops its interval as a band down the plot; models outside it fade
//! (150 ms, at once under reduced motion) and the footer says how many it overlaps. Up to four tasks show as a
//! segmented control (arrow keys move), more as a select; switching tasks swaps rows at once. Each row is focusable
//! and named in full. The plot keeps a left to right axis in right to left layouts.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Element, Icon, Key, NamedKey, Role, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button, native_select, native_select_option};

use super::scores_parts::{OnePress, ScoreKind};
use crate::data::group_number;
use crate::data::parts::{now, px32};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A score with its interval.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct LeaderboardScore {
    /// The point estimate.
    pub score: f64,
    /// The interval's low end.
    pub lo: f64,
    /// The interval's high end.
    pub hi: f64,
}

impl LeaderboardScore {
    /// `score` within `lo..=hi`.
    #[must_use]
    pub fn new(score: f64, lo: f64, hi: f64) -> Self {
        Self { score, lo, hi }
    }

    /// `score` plus or minus `margin`.
    #[must_use]
    pub fn pm(score: f64, margin: f64) -> Self {
        Self::new(score, score - margin.abs(), score + margin.abs())
    }

    fn valid(&self) -> bool {
        self.score.is_finite() && self.lo.is_finite() && self.hi.is_finite()
    }

    /// Whether the two intervals overlap.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        self.lo <= other.hi && other.lo <= self.hi
    }
}

/// One model on the board.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct LeaderboardEntry {
    /// Unique id.
    pub id: String,
    /// The model's name.
    pub model: String,
    /// A line under it.
    pub detail: Option<String>,
    /// Its score per task id.
    pub scores: Vec<(String, LeaderboardScore)>,
    /// Its rank in the last run per task id; a task without one shows New.
    pub previous_rank: Vec<(String, usize)>,
}

impl LeaderboardEntry {
    /// Model `id` named `model`.
    #[must_use]
    pub fn new(id: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            model: model.into(),
            ..Self::default()
        }
    }
    setters!(
        detail: Option<String>,
        scores: Vec<(String, LeaderboardScore)>,
        previous_rank: Vec<(String, usize)>
    );

    /// Its score on `task`.
    #[must_use]
    pub fn score(&self, task: &str) -> Option<LeaderboardScore> {
        self.scores
            .iter()
            .find(|(t, _)| t == task)
            .map(|(_, s)| *s)
            .filter(LeaderboardScore::valid)
    }

    fn previous(&self, task: &str) -> Option<usize> {
        self.previous_rank.iter().find(|(t, _)| t == task).map(|(_, r)| *r)
    }
}

/// A task the board can show.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct LeaderboardTask {
    /// Its key in the entries' scores.
    pub id: String,
    /// Its name.
    pub label: String,
}

impl LeaderboardTask {
    /// Task `id` named `label`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// A ranked model on one task.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RankedEntry {
    /// The entry's id.
    pub id: String,
    /// Its honest rank, from one.
    pub rank: usize,
    /// Its score on the task.
    pub score: LeaderboardScore,
    /// How many other models its interval overlaps.
    pub overlaps: usize,
    /// Whether another model shares its rank.
    pub tied: bool,
}

/// The entries scored on `task`, best first, each ranked one plus the number of models that beat it with no
/// overlap (their low end above its high end).
#[must_use]
pub fn rank_entries(entries: &[LeaderboardEntry], task: &str) -> Vec<RankedEntry> {
    let mut scored: Vec<(&LeaderboardEntry, LeaderboardScore)> =
        entries.iter().filter_map(|e| e.score(task).map(|s| (e, s))).collect();
    scored.sort_by(|a, b| b.1.score.total_cmp(&a.1.score));
    let ranks: Vec<usize> = scored
        .iter()
        .map(|(_, s)| scored.iter().filter(|(_, o)| o.lo > s.hi).count().saturating_add(1))
        .collect();
    scored
        .iter()
        .zip(&ranks)
        .enumerate()
        .map(|(i, ((e, s), &rank))| RankedEntry {
            id: e.id.clone(),
            rank,
            score: *s,
            overlaps: scored
                .iter()
                .enumerate()
                .filter(|(j, (_, o))| *j != i && s.overlaps(o))
                .count(),
            tied: ranks.iter().filter(|r| **r == rank).count() > 1,
        })
        .collect()
}

/// A leaderboard's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct LeaderboardProps {
    /// The models.
    pub entries: Vec<LeaderboardEntry>,
    /// The tasks; the first is the default view.
    pub tasks: Vec<LeaderboardTask>,
    /// The visible task, controlled.
    pub task: Option<String>,
    /// The first visible task when the board keeps it.
    pub default_task: Option<String>,
    /// Told when the reader picks a task.
    pub on_task_change: Option<Callback<String>>,
    /// Percent scores (0 to 1) or ratings.
    pub kind: ScoreKind,
    /// Marks one entry as yours.
    pub highlight_id: Option<String>,
    /// The score column's name; `None` reads `Score` (`Rating` for numbers).
    pub score_label: Option<String>,
    /// The change column's name; `None` reads `Change`.
    pub previous_label: Option<String>,
    /// What the whiskers are, under the board.
    pub footnote: Option<String>,
    /// Static rows at the final height.
    pub loading: bool,
    /// Why the scores failed to load.
    pub error: Option<String>,
    /// Shows a retry beside the error.
    pub on_retry: Option<Callback<()>>,
    /// What the empty board says.
    pub empty_text: Option<String>,
    /// A heading for the loading, empty and error states.
    pub title: Option<String>,
}

impl LeaderboardProps {
    setters!(
        entries: Vec<LeaderboardEntry>,
        tasks: Vec<LeaderboardTask>,
        task: Option<String>,
        default_task: Option<String>,
        kind: ScoreKind,
        highlight_id: Option<String>,
        score_label: Option<String>,
        previous_label: Option<String>,
        footnote: Option<String>,
        loading: bool,
        error: Option<String>,
        empty_text: Option<String>,
        title: Option<String>
    );

    /// Tell `f` the task the reader picks.
    #[must_use]
    pub fn on_task_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_task_change = Some(Callback::new(f));
        self
    }

    /// Show a retry beside the error, calling `f`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    fn entry(&self, id: &str) -> Option<&LeaderboardEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// A score as it reads: `78.1` for a share, `1,287` for a rating.
    fn figure(&self, v: f64) -> String {
        match self.kind {
            ScoreKind::Share => format!("{:.1}", v * 100.0),
            ScoreKind::Number => group_number(v, 0),
        }
    }

    /// The interval's half width as it reads: `±1.7`.
    fn margin(&self, s: &LeaderboardScore) -> String {
        let m = (s.hi - s.lo) / 2.0;
        match self.kind {
            ScoreKind::Share => format!("±{:.1}", m * 100.0),
            ScoreKind::Number => format!("±{}", group_number(m, 0)),
        }
    }
}

/// The axis over the ranked scores: its ends and the ticks between, evenly stepped.
fn axis(ranked: &[RankedEntry], kind: ScoreKind) -> (f64, f64, Vec<f64>) {
    let lo = ranked.iter().map(|r| r.score.lo).fold(f64::INFINITY, f64::min);
    let hi = ranked.iter().map(|r| r.score.hi).fold(f64::NEG_INFINITY, f64::max);
    let (lo, hi) = if lo.is_finite() && hi.is_finite() && hi > lo {
        (lo, hi)
    } else if kind == ScoreKind::Share {
        (0.0, 1.0)
    } else {
        (0.0, 100.0)
    };
    let span = hi - lo;
    let raw = span / 4.0;
    let mag = 10_f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0]
        .iter()
        .map(|m| m * mag)
        .find(|s| *s >= raw)
        .unwrap_or(raw);
    let start = ((lo - span * 0.05) / step).floor() * step;
    let end = ((hi + span * 0.05) / step).ceil() * step;
    let mut ticks = Vec::new();
    let mut t = start;
    while t <= end + step * 0.001 && ticks.len() < 12 {
        ticks.push(t);
        t += step;
    }
    (start, end, ticks)
}

/// What the board reads while ranked on the visible task.
#[derive(Clone, Debug, PartialEq)]
struct Board {
    task: String,
    task_label: String,
    ranked: Vec<RankedEntry>,
    not_run: Vec<String>,
    lo: f64,
    hi: f64,
    ticks: Vec<f64>,
}

impl Board {
    fn at(&self, v: f64) -> f32 {
        if self.hi > self.lo {
            px32(((v - self.lo) / (self.hi - self.lo)).clamp(0.0, 1.0) * 100.0)
        } else {
            0.0
        }
    }
}

/// The change since the last run, in words and its tone.
fn change(prev: Option<usize>, rank: usize) -> (String, Option<bool>, bool) {
    match prev {
        None => ("New".to_owned(), None, true),
        Some(p) if p > rank => (format!("{}", p.abs_diff(rank)), Some(true), false),
        Some(p) if p < rank => (format!("{}", rank.abs_diff(p)), Some(false), false),
        Some(_) => (String::new(), None, false),
    }
}

/// A leaderboard of `props` (a value or a closure; every field may change while mounted).
pub fn leaderboard<M>(props: impl IntoValue<LeaderboardProps, M>) -> Element {
    let source = Rc::new(props.into_value());
    once::component(move || {
        let c = use_chatcn();
        let src = source.clone();
        let data = Computed::new(move || crate::read(&src));
        let own = Signal::new(gui::untracked(|| data.with(|p| p.default_task.clone())));
        let task = Computed::new(move || {
            data.with(|p| {
                let pick = p.task.clone().or_else(|| own.get());
                pick.filter(|t| p.tasks.iter().any(|x| x.id == *t))
                    .or_else(|| p.tasks.first().map(|t| t.id.clone()))
                    .unwrap_or_default()
            })
        });
        let board = Computed::new(move || {
            let t = task.get();
            data.with(|p| {
                let ranked = rank_entries(&p.entries, &t);
                let (lo, hi, ticks) = axis(&ranked, p.kind);
                Board {
                    task_label: p
                        .tasks
                        .iter()
                        .find(|x| x.id == t)
                        .map(|x| x.label.clone())
                        .unwrap_or_default(),
                    not_run: p
                        .entries
                        .iter()
                        .filter(|e| e.score(&t).is_none())
                        .map(|e| e.model.clone())
                        .collect(),
                    task: t,
                    ranked,
                    lo,
                    hi,
                    ticks,
                }
            })
        });
        let hovered: Signal<Option<String>> = Signal::new(None);
        // A pointed row the board no longer shows is dropped.
        let _ = gui::watch(
            move || board.with(|b| b.ranked.iter().map(|r| r.id.clone()).collect::<Vec<_>>()),
            move |ids, _| {
                if hovered.get_untracked().is_some_and(|h| !ids.contains(&h)) {
                    hovered.set(None);
                }
            },
        );
        let s2 = source.clone();
        let pick: Rc<dyn Fn(String)> = Rc::new(move |id: String| {
            let p = now(&s2);
            if p.task.is_none() {
                own.set(Some(id.clone()));
            }
            if let Some(f) = p.on_task_change {
                let _ = f.call(id);
            }
        });
        let state = move || {
            data.with(|p| {
                if p.loading {
                    0
                } else if p.error.is_some() {
                    1
                } else if board.with(|b| b.ranked.is_empty()) {
                    2
                } else {
                    3
                }
            })
        };
        let s3 = source;
        // One retry per error: the next press waits until the error or loading changes.
        let retry = OnePress::new(move || data.with(|p| (p.error.clone(), p.loading)));
        div()
            .named("leaderboard")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .width(pct(100.0))
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Between)
                    .flex_wrap(true)
                    .gap(12.0)
                    .child(summary(c, data, board, state))
                    .child(show(
                        move || data.with(|p| p.tasks.len() > 1) && state() != 2,
                        move || task_control(c, data, task, pick.clone()),
                    )),
            )
            .child(
                show(
                    move || state() == 0,
                    move || {
                        div()
                            .named("leaderboard-loading")
                            .role(Role::ProgressIndicator)
                            .aria_label("Loading scores")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .children((0..6).map(move |_| {
                                div()
                                    .height(41.0)
                                    .padding_y(12.0)
                                    .border_bottom(1.0)
                                    .border_color(move || c.get().border)
                                    .child(div().height(pct(100.0)).radius(6.0).background(move || c.get().fill))
                            }))
                    },
                )
                .or_else(move || {
                    let s3 = s3.clone();
                    show(
                        move || state() == 1,
                        move || {
                            let s3 = s3.clone();
                            div()
                                .named("leaderboard-error")
                                .role(Role::Alert)
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Center)
                                .gap(10.0)
                                .padding(32.0)
                                .radius(move || c.get().radius.xl)
                                .background(move || c.get().card)
                                .text_size(13.0)
                                .text_color(move || c.get().fg_muted)
                                .child(
                                    div()
                                        .icon_size(16.0)
                                        .text_color(move || c.get().status.red.fg)
                                        .child(icon(Icon::CircleAlert).aria_hidden(true)),
                                )
                                .child(text_bound(move || data.with(|p| p.error.clone().unwrap_or_default())))
                                .child(show(
                                    move || data.with(|p| p.on_retry.is_some()),
                                    move || {
                                        let s3 = s3.clone();
                                        button(ButtonVariant::Outline, ButtonSize::Sm)
                                            .named("leaderboard-retry")
                                            .child(icon(Icon::RotateCw).aria_hidden(true))
                                            .child("Load again")
                                            .disabled(move || retry.held())
                                            .on_click(move |_| {
                                                retry.run(|| {
                                                    if let Some(f) = now(&s3).on_retry {
                                                        let _ = f.call(());
                                                    }
                                                });
                                            })
                                    },
                                ))
                        },
                    )
                    .or_else(move || {
                        show(
                            move || state() == 2,
                            move || {
                                div()
                                    .named("leaderboard-empty")
                                    .display(Display::Flex)
                                    .justify_content(Justify::Center)
                                    .padding(40.0)
                                    .radius(move || c.get().radius.xl)
                                    .background(move || c.get().card)
                                    .text_size(13.0)
                                    .text_color(move || c.get().fg_muted)
                                    .child(text_bound(move || {
                                        data.with(|p| p.empty_text.clone()).unwrap_or_else(|| {
                                            let t = board.with(|b| b.task_label.clone());
                                            if t.is_empty() {
                                                "No model has been scored yet.".to_owned()
                                            } else {
                                                format!("No model has been scored on {t} yet.")
                                            }
                                        })
                                    }))
                            },
                        )
                        .or_else(move || table(c, data, board, hovered))
                    })
                }),
            )
            .into_element()
    })
    .into_element()
}

/// The line over the board: how many models and who leads, or the heading in the other states.
fn summary(
    c: ChatcnHandle,
    data: Computed<LeaderboardProps>,
    board: Computed<Board>,
    state: impl Fn() -> u8 + Copy + 'static,
) -> gui::Div {
    let words = move || {
        board.with(|b| {
            let n = b.ranked.len();
            let first = b.ranked.iter().filter(|r| r.rank == 1).count();
            let rest = if first > 1 {
                format!(", {first} tied for first within their intervals")
            } else {
                let lead = b
                    .ranked
                    .first()
                    .and_then(|r| data.with(|p| p.entry(&r.id).map(|e| e.model.clone())))
                    .unwrap_or_default();
                format!(", {lead} leads clear of the rest")
            };
            (format!("{n} {}", if n == 1 { "model" } else { "models" }), rest)
        })
    };
    div()
        .named("leaderboard-summary")
        .display(Display::Flex)
        .text_size(13.0)
        .text_color(move || c.get().fg_muted)
        .child(
            text_bound(move || match state() {
                3 => words().0,
                0 => "Loading scores…".to_owned(),
                _ => data
                    .with(|p| p.title.clone())
                    .unwrap_or_else(|| "Leaderboard".to_owned()),
            })
            .font_weight(move || if state() == 0 { 400 } else { 600 })
            .text_color(move || if state() == 0 { c.get().fg_muted } else { c.get().fg }),
        )
        .child(text_bound(move || if state() == 3 { words().1 } else { String::new() }))
}

/// The task control: a segmented control for up to four tasks (arrow keys move), a select for more.
fn task_control(
    c: ChatcnHandle,
    data: Computed<LeaderboardProps>,
    task: Computed<String>,
    pick: Rc<dyn Fn(String)>,
) -> gui::Div {
    let few = move || data.with(|p| p.tasks.len() <= 4);
    let p2 = pick.clone();
    // Roving focus: only the selected tab is a tab stop, and an arrow key moves focus with the selection.
    let focus_to: Signal<Option<String>> = Signal::new(None);
    div().child(
        show(few, move || {
            let pick = p2.clone();
            div()
                .named("leaderboard-tasks")
                .role(Role::TabList)
                .aria_label("Task")
                .display(Display::Flex)
                .gap(2.0)
                .padding(2.0)
                .radius(move || c.get().radius.lg)
                .background(move || c.get().fill)
                .child(each(
                    move || data.with(|p| p.tasks.iter().map(|t| t.id.clone()).collect::<Vec<_>>()),
                    Clone::clone,
                    move |row| {
                        let id = row.key();
                        let id2 = id.clone();
                        let on = Computed::new(move || task.with(|t| *t == id2));
                        let label = Computed::new(move || {
                            data.with(|p| {
                                p.tasks
                                    .iter()
                                    .find(|t| t.id == id)
                                    .map(|t| t.label.clone())
                                    .unwrap_or_default()
                            })
                        });
                        let i = Interaction::new();
                        let (pa, pb) = (pick.clone(), pick.clone());
                        let me = row.key();
                        let focus = gui::FocusHandle::new();
                        let mine = row.key();
                        let _ = gui::watch(
                            move || focus_to.get(),
                            move |to, _| {
                                if to.as_deref() == Some(mine.as_str()) {
                                    focus_to.set(None);
                                    focus.focus();
                                }
                            },
                        );
                        div()
                            .named("leaderboard-task")
                            .interaction(i)
                            .role(Role::Tab)
                            .focusable()
                            .track_focus(focus)
                            .tab_stop(move || on.get())
                            .aria_selected(move || Some(on.get()))
                            .aria_label(move || Some(label.get()))
                            .padding_x(10.0)
                            .height(26.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .radius(move || c.get().radius.md)
                            .text_size(12.0)
                            .font_weight(500)
                            .cursor(Cursor::Pointer)
                            .text_color(move || if on.get() { c.get().fg } else { c.get().fg_muted })
                            .background(move || on.get().then(|| c.get().bg))
                            .border(1.0)
                            .border_color(move || {
                                if on.get() {
                                    c.get().border
                                } else {
                                    gui::Color::TRANSPARENT
                                }
                            })
                            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_click(move |_| pa(me.clone()))
                            .on_key_down(move |e| {
                                let d: isize = match e.key {
                                    Key::Named(NamedKey::ArrowRight) => 1,
                                    Key::Named(NamedKey::ArrowLeft) => -1,
                                    _ => return false,
                                };
                                let ids: Vec<String> =
                                    gui::untracked(|| data.with(|p| p.tasks.iter().map(|t| t.id.clone()).collect()));
                                let cur = gui::untracked(|| task.get());
                                let at = ids.iter().position(|x| *x == cur).unwrap_or(0);
                                let next = at.saturating_add_signed(d).min(ids.len().saturating_sub(1));
                                if let Some(n) = ids.get(next) {
                                    pb(n.clone());
                                    focus_to.set(Some(n.clone()));
                                }
                                true
                            })
                            .child(text_bound(move || label.get()))
                    },
                ))
        })
        .or_else(move || {
            let pick = pick.clone();
            native_select(move || {
                data.with(|p| {
                    p.tasks
                        .iter()
                        .map(|t| native_select_option(&t.id, &t.label))
                        .collect::<Vec<_>>()
                })
            })
            .value(move || task.get())
            .on_change(move |v: String| pick(v))
            .class(|d, chevron| (d.named("leaderboard-task-select").aria_label("Task"), chevron))
        }),
    )
}

const RANK_W: f32 = 52.0;
const SCORE_W: f32 = 96.0;
const CHANGE_W: f32 = 52.0;

fn table(
    c: ChatcnHandle,
    data: Computed<LeaderboardProps>,
    board: Computed<Board>,
    hovered: Signal<Option<String>>,
) -> gui::Div {
    let band = Computed::new(move || {
        hovered
            .get()
            .and_then(|h| board.with(|b| b.ranked.iter().find(|r| r.id == h).map(|r| r.score)))
    });
    div()
        .named("leaderboard-table")
        .role(Role::Table)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(
            div()
                .role(Role::Row)
                .display(Display::Flex)
                .align_items(Align::Center)
                .height(32.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .text_size(12.0)
                .font_weight(500)
                .text_color(move || c.get().fg_muted)
                .child(text("Rank").role(Role::ColumnHeader).width(RANK_W).padding_left(4.0))
                .child(text("Model").role(Role::ColumnHeader).flex_grow(1.0).min_width(0.0))
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            p.score_label.clone().unwrap_or_else(|| {
                                if p.kind == ScoreKind::Share { "Score" } else { "Rating" }.to_owned()
                            })
                        })
                    })
                    .role(Role::ColumnHeader)
                    .width(SCORE_W)
                    .text_align(TextAlign::Right),
                )
                .child(
                    div()
                        .named("leaderboard-axis")
                        .aria_hidden(true)
                        .position(Position::Relative)
                        .flex_grow(1.4)
                        .min_width(160.0)
                        .height(16.0)
                        .margin_x(16.0)
                        .child(each(
                            move || board.with(|b| b.ticks.iter().map(|t| t.to_bits()).collect::<Vec<_>>()),
                            |t| *t,
                            move |row| {
                                let v = f64::from_bits(row.key());
                                div()
                                    .position(Position::Absolute)
                                    .left(move || pct(board.with(|b| b.at(v))))
                                    .margin_left(-20.0)
                                    .width(40.0)
                                    .text_align(TextAlign::Center)
                                    .font_weight(400)
                                    .tabular_nums(true)
                                    .child(text_bound(move || {
                                        data.with(|p| match p.kind {
                                            ScoreKind::Share => format!("{:.0}%", v * 100.0),
                                            ScoreKind::Number => group_number(v, 0),
                                        })
                                    }))
                            },
                        )),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| p.previous_label.clone())
                            .unwrap_or_else(|| "Change".to_owned())
                    })
                    .role(Role::ColumnHeader)
                    .width(CHANGE_W)
                    .text_align(TextAlign::Right)
                    .padding_right(4.0),
                ),
        )
        .child(each(
            move || board.with(|b| b.ranked.iter().map(|r| r.id.clone()).collect::<Vec<_>>()),
            Clone::clone,
            move |row| body_row(c, data, board, hovered, band, row.key()),
        ))
        .child(
            div()
                .display(Display::Flex)
                .justify_content(Justify::Between)
                .flex_wrap(true)
                .gap(12.0)
                .padding_top(12.0)
                .text_size(12.0)
                .text_color(move || c.get().fg_muted)
                .child(
                    text_bound(move || {
                        let base = data.with(|p| p.footnote.clone()).unwrap_or_else(|| {
                            "Whiskers are 95% intervals. Overlapping models share a rank.".to_owned()
                        });
                        match hovered
                            .get()
                            .and_then(|h| board.with(|b| b.ranked.iter().find(|r| r.id == h).cloned()))
                        {
                            Some(r) => {
                                let name = data
                                    .with(|p| p.entry(&r.id).map(|e| e.model.clone()))
                                    .unwrap_or_default();
                                format!(
                                    "{name} overlaps {} {}.",
                                    r.overlaps,
                                    if r.overlaps == 1 { "model" } else { "models" }
                                )
                            }
                            None => base,
                        }
                    })
                    .named("leaderboard-footer")
                    .role(Role::Status)
                    .aria_live(gui::Live::Polite),
                )
                .child(show(
                    move || board.with(|b| !b.not_run.is_empty()),
                    move || {
                        text_bound(move || board.with(|b| format!("Not run: {}", b.not_run.join(", "))))
                            .named("leaderboard-not-run")
                    },
                )),
        )
}

fn body_row(
    c: ChatcnHandle,
    data: Computed<LeaderboardProps>,
    board: Computed<Board>,
    hovered: Signal<Option<String>>,
    band: Computed<Option<LeaderboardScore>>,
    id: String,
) -> gui::Div {
    let id2 = id.clone();
    let r = Computed::new(move || {
        board.with(|b| {
            let at = b.ranked.iter().position(|r| r.id == id2);
            let me = at.and_then(|i| b.ranked.get(i)).cloned();
            let prev_same = at
                .and_then(|i| i.checked_sub(1))
                .and_then(|i| b.ranked.get(i))
                .zip(me.as_ref())
                .is_some_and(|(p, m)| p.rank == m.rank);
            let next_same = at
                .and_then(|i| b.ranked.get(i.saturating_add(1)))
                .zip(me.as_ref())
                .is_some_and(|(n, m)| n.rank == m.rank);
            let last = at.is_some_and(|i| i.saturating_add(1) == b.ranked.len());
            (me, prev_same, next_same, last)
        })
    });
    let me = move || r.with(|r| r.0.clone());
    let id3 = id.clone();
    let entry = Computed::new(move || data.with(|p| p.entry(&id3).cloned()).unwrap_or_default());
    let mine = Computed::new(move || {
        let id = entry.with(|e| e.id.clone());
        data.with(|p| p.highlight_id.as_deref() == Some(id.as_str()))
    });
    let faded = move || match (band.get(), me()) {
        (Some(b), Some(m)) => !b.overlaps(&m.score),
        _ => false,
    };
    let delta = Computed::new(move || {
        let t = board.with(|b| b.task.clone());
        let rank = me().map_or(0, |m| m.rank);
        entry.with(|e| change(e.previous(&t), rank))
    });
    let i = Interaction::new();
    let id4 = id.clone();
    // Focus shows the row's band as hover does.
    let _ = gui::watch(
        move || i.focused(),
        move |&on, _| {
            if on {
                hovered.set(Some(id.clone()));
            } else if hovered.get_untracked().as_deref() == Some(id.as_str()) {
                hovered.set(None);
            }
        },
    );
    let x = move |v: fn(&LeaderboardScore) -> f64| move || me().map_or(0.0, |m| board.with(|b| b.at(v(&m.score))));
    let fade = |d: gui::Div| {
        if crate::motion::reduced() {
            d
        } else {
            d.transition(Properties::OPACITY)
                .duration_ms(crate::motion::FAST * 1000.0)
        }
    };
    fade(
        div()
            .named("leaderboard-row")
            .interaction(i)
            .role(Role::Row)
            .focusable()
            .aria_label(move || {
                let m = me()?;
                let name = entry.with(|e| e.model.clone());
                let (score, margin) = data.with(|p| (p.figure(m.score.score), p.margin(&m.score)));
                let tie = if m.tied { ", tied" } else { "" };
                let ch = delta.with(|(t, up, new)| match (new, up) {
                    (true, _) => "new".to_owned(),
                    (_, Some(true)) => format!("up {t}"),
                    (_, Some(false)) => format!("down {t}"),
                    _ => "unchanged".to_owned(),
                });
                Some(format!(
                    "Rank {}{tie}, {name}, {score} {margin}, overlaps {}, {ch}",
                    m.rank, m.overlaps
                ))
            })
            .display(Display::Flex)
            .align_items(Align::Center)
            .min_height(56.0)
            .border_bottom(1.0)
            .border_color(move || c.get().border)
            .opacity(move || if faded() { 0.4 } else { 1.0 })
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_hover(move |on| {
                if on {
                    hovered.set(Some(id4.clone()));
                } else if hovered.get_untracked().as_deref() == Some(id4.as_str()) {
                    hovered.set(None);
                }
            })
            .child(rank_cell(c, r))
            .child(
                div()
                    .flex_grow(1.0)
                    .min_width(0.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(2.0)
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .child(
                                text_bound(move || entry.with(|e| e.model.clone()))
                                    .line_clamp(1)
                                    .text_size(13.0)
                                    .font_weight(move || if mine.get() { 600 } else { 500 })
                                    .text_color(move || c.get().fg),
                            )
                            .child(show(
                                move || mine.get(),
                                move || {
                                    text("Yours")
                                        .named("leaderboard-yours")
                                        .padding_x(6.0)
                                        .padding_y(1.0)
                                        .radius(move || c.get().radius.sm)
                                        .text_size(11.0)
                                        .text_color(move || c.get().accent_fg)
                                        .background(move || c.get().accent)
                                },
                            )),
                    )
                    .child(show(
                        move || entry.with(|e| e.detail.is_some()),
                        move || {
                            text_bound(move || entry.with(|e| e.detail.clone().unwrap_or_default()))
                                .line_clamp(1)
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted)
                        },
                    )),
            )
            .child(
                div()
                    .width(SCORE_W)
                    .display(Display::Flex)
                    .justify_content(Justify::End)
                    .align_items(Align::Baseline)
                    .gap(4.0)
                    .tabular_nums(true)
                    .child(
                        text_bound(move || me().map(|m| data.with(|p| p.figure(m.score.score))).unwrap_or_default())
                            .named("leaderboard-score")
                            .text_size(13.0)
                            .font_weight(600)
                            .text_color(move || c.get().fg),
                    )
                    .child(
                        text_bound(move || me().map(|m| data.with(|p| p.margin(&m.score))).unwrap_or_default())
                            .text_size(11.5)
                            .text_color(move || c.get().fg_muted),
                    ),
            )
            .child(
                div()
                    .aria_hidden(true)
                    .position(Position::Relative)
                    .flex_grow(1.4)
                    .min_width(160.0)
                    .height(56.0)
                    .margin_x(16.0)
                    .child(show(
                        move || band.get().is_some(),
                        move || {
                            div()
                                .named("leaderboard-band")
                                .position(Position::Absolute)
                                .top(0.0)
                                .bottom(0.0)
                                .left(move || pct(band.get().map_or(0.0, |s| board.with(|b| b.at(s.lo)))))
                                .width(move || pct(band.get().map_or(0.0, |s| board.with(|b| b.at(s.hi) - b.at(s.lo)))))
                                .background(move || c.get().fill_hover)
                        },
                    ))
                    .child(
                        div()
                            .position(Position::Absolute)
                            .top(pct(50.0))
                            .height(1.0)
                            .left(move || pct(x(|s| s.lo)()))
                            .width(move || pct(x(|s| s.hi)() - x(|s| s.lo)()))
                            .background(move || c.get().fg_muted),
                    )
                    .child(cap(c, x(|s| s.lo)))
                    .child(cap(c, x(|s| s.hi)))
                    .child(
                        div()
                            .named("leaderboard-dot")
                            .position(Position::Absolute)
                            .top(pct(50.0))
                            .margin_top(-4.0)
                            .margin_left(-4.0)
                            .size(8.0)
                            .radius(4.0)
                            .left(move || pct(x(|s| s.score)()))
                            .background(move || if mine.get() { c.get().accent } else { c.get().fg }),
                    ),
            )
            .child(
                div()
                    .named("leaderboard-change")
                    .width(CHANGE_W)
                    .padding_right(4.0)
                    .display(Display::Flex)
                    .justify_content(Justify::End)
                    .align_items(Align::Center)
                    .gap(2.0)
                    .icon_size(11.0)
                    .text_size(12.0)
                    .tabular_nums(true)
                    .text_color(move || {
                        let t = c.get();
                        delta.with(|(_, up, new)| match (new, up) {
                            (true, _) => t.status.blue.fg,
                            (_, Some(true)) => t.status.green.fg,
                            (_, Some(false)) => t.status.red.fg,
                            _ => t.fg_faint,
                        })
                    })
                    .child(gui::component::dynamic_view(
                        move || delta.with(|d| d.1),
                        |up| match *up {
                            Some(true) => icon(Icon::ArrowUp).aria_hidden(true).into_element(),
                            Some(false) => icon(Icon::ArrowDown).aria_hidden(true).into_element(),
                            None => div().into_element(),
                        },
                    ))
                    .child(text_bound(move || {
                        delta.with(|(t, _, new)| {
                            if t.is_empty() && !new {
                                "–".to_owned()
                            } else {
                                t.clone()
                            }
                        })
                    })),
            ),
    )
}

/// A whisker's end cap at `x` percent.
fn cap(c: ChatcnHandle, x: impl Fn() -> f32 + 'static) -> gui::Div {
    div()
        .position(Position::Absolute)
        .top(pct(50.0))
        .margin_top(-4.0)
        .width(1.0)
        .height(8.0)
        .left(move || pct(x()))
        .background(move || c.get().fg_muted)
}

/// The rank cell: the rank on the first row of a group, and a bracket tying the rows of a shared rank.
fn rank_cell(c: ChatcnHandle, r: Computed<(Option<RankedEntry>, bool, bool, bool)>) -> gui::Div {
    let line = move |top: f32, bottom: f32| {
        div()
            .position(Position::Absolute)
            .left(36.0)
            .top(top)
            .bottom(bottom)
            .width(1.0)
            .background(move || c.get().border_strong)
    };
    div()
        .position(Position::Relative)
        .width(RANK_W)
        .flex_shrink(0.0)
        .align_self(Align::Stretch)
        .display(Display::Flex)
        .align_items(Align::Center)
        .padding_left(4.0)
        .child(
            text_bound(move || {
                r.with(|(m, prev_same, _, _)| {
                    if *prev_same {
                        String::new()
                    } else {
                        m.as_ref().map(|m| m.rank.to_string()).unwrap_or_default()
                    }
                })
            })
            .named("leaderboard-rank")
            .text_size(13.0)
            .font_weight(600)
            .tabular_nums(true)
            .text_color(move || c.get().fg),
        )
        .child(show(
            move || r.with(|(_, p, n, _)| *p || *n),
            move || {
                div()
                    .named("leaderboard-tie")
                    .aria_hidden(true)
                    .position(Position::Absolute)
                    .left(0.0)
                    .top(0.0)
                    .bottom(0.0)
                    .right(0.0)
                    .child(show(move || r.with(|(_, p, n, _)| *p && *n), move || line(0.0, 0.0)))
                    .child(show(move || r.with(|(_, p, n, _)| !*p && *n), move || line(28.0, 0.0)))
                    .child(show(move || r.with(|(_, p, n, _)| *p && !*n), move || line(0.0, 28.0)))
            },
        ))
}
