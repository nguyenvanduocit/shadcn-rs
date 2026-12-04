//! PR review: the surface a pull request is reviewed on. The header names the pull request, its branches and its
//! size; a summary, its highlights and the risk say what changed; comments follow by file, most severe first, each
//! with its rationale and a suggested fix as removed and added lines, and Apply suggestion, Resolve and Dismiss. Fix
//! all applies every open suggestion in one commit once the review is done.
//!
//! While the review runs, comments stream in and a status line names the file being read; only that label
//! shimmers. J and K move between comments. Each comment is an article named by its title; severity is a word with
//! its own glyph; suggestions read Removed and Added line by line; failures are alerts with the fix. A settled
//! comment folds to its title in place, so the list never slides under the pointer.

use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, FocusHandle, Icon, Model, NamedKey, Role, Signal, div, icon, text,
    text_bound,
};
use shadcn::ShimmerExt;

use crate::agents::diff_lines;
use crate::code::inline_hunk_review::{Edge, line_list};
use crate::code::parts::{Once, bar, card, counts, ghost, is_letter, once_per, outline, path_text, short_sha};
use crate::code::{FixPhase, PrAuthor, PrStats, ReviewSeverity, glyphs};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a comment is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PrCommentStatus {
    /// Waiting on a decision.
    #[default]
    Open,
    /// Its suggestion was applied.
    Applied,
    /// Resolved by hand.
    Resolved,
    /// Dismissed.
    Dismissed,
}

impl PrCommentStatus {
    /// Its word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Applied => "Applied",
            Self::Resolved => "Resolved",
            Self::Dismissed => "Dismissed",
        }
    }
}

/// One finding of the review.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PrComment {
    /// Stable id.
    pub id: String,
    /// How much it matters.
    pub severity: ReviewSeverity,
    /// The file.
    pub path: String,
    /// Its first line.
    pub line: usize,
    /// What is wrong, in a line.
    pub title: String,
    /// Why, and what to do.
    pub body: String,
    /// The lines as they are.
    pub code: String,
    /// The lines as they should be.
    pub suggestion: Option<String>,
    /// Where it is.
    pub status: PrCommentStatus,
}

impl PrComment {
    /// Comment `id` of `severity` on `path` at `line`.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        severity: ReviewSeverity,
        path: impl Into<String>,
        line: usize,
        title: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            severity,
            path: path.into(),
            line,
            title: title.into(),
            ..Self::default()
        }
    }

    setters!(body: String, code: String, suggestion: Option<String>, status: PrCommentStatus,);

    fn fixable(&self) -> bool {
        self.status == PrCommentStatus::Open && self.suggestion.is_some()
    }
}

/// Where the review is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ReviewPhase {
    /// Reading files; comments stream in.
    Reviewing,
    /// Finished.
    #[default]
    Done,
    /// Stopped.
    Failed,
}

/// How risky the change is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RiskLevel {
    /// Low.
    Low,
    /// Medium.
    Medium,
    /// High.
    High,
}

/// The risk and why.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PrRisk {
    /// How risky.
    pub level: RiskLevel,
    /// Why.
    pub reason: String,
}

impl PrRisk {
    /// `level` because of `reason`.
    #[must_use]
    pub fn new(level: RiskLevel, reason: impl Into<String>) -> Self {
        Self {
            level,
            reason: reason.into(),
        }
    }
}

/// Fix all's progress.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PrFix {
    /// Where it is.
    pub phase: FixPhase,
    /// Suggestions applied.
    pub done: usize,
    /// Suggestions to apply.
    pub total: usize,
    /// The commit made.
    pub commit: Option<String>,
    /// Why it stopped and what to do.
    pub error: Option<String>,
}

impl PrFix {
    /// `done` of `total` in `phase`.
    #[must_use]
    pub fn new(phase: FixPhase, done: usize, total: usize) -> Self {
        Self {
            phase,
            done,
            total,
            commit: None,
            error: None,
        }
    }

    setters!(commit: Option<String>, error: Option<String>,);
}

/// Which comments show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SeverityFilter {
    /// Every one.
    #[default]
    All,
    /// One severity.
    Only(ReviewSeverity),
}

/// What a PR review shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PullRequestReviewProps {
    /// The pull request's title.
    pub title: String,
    /// Its number.
    pub number: u64,
    /// `owner/name`.
    pub repo: String,
    /// The branch it merges.
    pub branch: String,
    /// The branch it merges into.
    pub base_branch: String,
    /// Who opened it.
    pub author: Option<PrAuthor>,
    /// Its size.
    pub stats: Option<PrStats>,
    /// What it changes.
    pub summary: String,
    /// Its main points.
    pub highlights: Vec<String>,
    /// How risky it is.
    pub risk: Option<PrRisk>,
    /// The findings.
    pub comments: Vec<PrComment>,
    /// Where the review is.
    pub phase: ReviewPhase,
    /// The file being read while reviewing.
    pub progress: Option<String>,
    /// Why the review stopped and what to do.
    pub error: Option<String>,
    /// Fix all's progress.
    pub fix: Option<PrFix>,
    /// Not loaded: a skeleton.
    pub loading: bool,
}

impl PullRequestReviewProps {
    setters!(
        title: String,
        number: u64,
        repo: String,
        branch: String,
        base_branch: String,
        author: Option<PrAuthor>,
        stats: Option<PrStats>,
        summary: String,
        highlights: Vec<String>,
        risk: Option<PrRisk>,
        comments: Vec<PrComment>,
        phase: ReviewPhase,
        progress: Option<String>,
        error: Option<String>,
        fix: Option<PrFix>,
        loading: bool,
    );

    /// A review of pull request `number`, `title`.
    #[must_use]
    pub fn new(title: impl Into<String>, number: u64) -> Self {
        Self {
            title: title.into(),
            number,
            ..Self::default()
        }
    }
}

/// The comments shown under `filter`, by file in first-seen order, most severe first in each, then by line.
#[must_use]
pub fn comments_by_file(comments: &[PrComment], filter: SeverityFilter) -> Vec<(String, Vec<PrComment>)> {
    let mut files: Vec<(String, Vec<PrComment>)> = Vec::new();
    for c in comments {
        if let SeverityFilter::Only(s) = filter
            && c.severity != s
        {
            continue;
        }
        match files.iter_mut().find(|(p, _)| p == &c.path) {
            Some((_, list)) => list.push(c.clone()),
            None => files.push((c.path.clone(), vec![c.clone()])),
        }
    }
    let rank = |s: ReviewSeverity| match s {
        ReviewSeverity::Critical => 0_u8,
        ReviewSeverity::Warning => 1,
        ReviewSeverity::Suggestion => 2,
        ReviewSeverity::Nit => 3,
    };
    for (_, list) in &mut files {
        list.sort_by_key(|c| (rank(c.severity), c.line));
    }
    files
}

/// A PR review being built.
#[must_use]
pub struct PullRequestReview {
    props: Value<PullRequestReviewProps>,
    filter: Bind<SeverityFilter>,
    hands: Hands,
}

#[derive(Clone, Default)]
struct Hands {
    apply: Option<Callback<String>>,
    resolve: Option<Callback<String>>,
    dismiss: Option<Callback<String>>,
    fix_all: Option<Callback<Vec<String>>>,
    file: Option<Callback<(String, usize)>>,
    retry: Option<Callback<()>>,
}

impl Hands {
    fn call(f: Option<&Callback<String>>, id: String, sent: Once) {
        if let Some(f) = f
            && sent.take()
        {
            let _ = f.call(id);
        }
    }
}

/// A PR review of `props` (a value, or a closure that reads the review as it streams).
pub fn pr_review<M>(props: impl IntoValue<PullRequestReviewProps, M>) -> PullRequestReview {
    PullRequestReview {
        props: props.into_value(),
        filter: Bind::default(),
        hands: Hands::default(),
    }
}

impl PullRequestReview {
    /// The filter is the caller's, both ways.
    pub fn filter(mut self, model: impl Into<Model<SeverityFilter>>) -> Self {
        self.filter = self.filter.with_model(model);
        self
    }

    /// The filter at first.
    pub fn default_filter(mut self, f: SeverityFilter) -> Self {
        self.filter = self.filter.with_default(f);
        self
    }

    /// Hears the filter change.
    pub fn on_filter_change(mut self, f: impl Into<Callback<SeverityFilter>>) -> Self {
        self.filter = self.filter.on_change(f);
        self
    }

    /// Hears Apply suggestion, with the comment's id.
    pub fn on_apply(mut self, f: impl Fn(String) + 'static) -> Self {
        self.hands.apply = Some(Callback::new(f));
        self
    }

    /// Hears Resolve, with the comment's id.
    pub fn on_resolve(mut self, f: impl Fn(String) + 'static) -> Self {
        self.hands.resolve = Some(Callback::new(f));
        self
    }

    /// Hears Dismiss, with the comment's id.
    pub fn on_dismiss(mut self, f: impl Fn(String) + 'static) -> Self {
        self.hands.dismiss = Some(Callback::new(f));
        self
    }

    /// Hears Fix all, with the ids of every open comment that has a suggestion.
    pub fn on_fix_all(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.hands.fix_all = Some(Callback::new(f));
        self
    }

    /// Makes each line reference a link; hears the path and line.
    pub fn on_file_select(mut self, f: impl Fn(String, usize) + 'static) -> Self {
        self.hands.file = Some(Callback::new(move |(p, l)| f(p, l)));
        self
    }

    /// Shows Try again beside a stopped review.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.hands.retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// The review's state behind its comments. `Copy`.
#[derive(Clone, Copy)]
struct Review {
    c: ChatcnHandle,
    data: Computed<PullRequestReviewProps>,
    filter: once::UseModel<SeverityFilter>,
    /// The comment that holds the tab stop.
    current: Signal<Option<String>>,
    /// A comment to focus: it focuses itself.
    want: Signal<Option<String>>,
}

impl Review {
    fn shown_ids(self) -> Vec<String> {
        let f = self.filter.get_untracked().unwrap_or_default();
        self.data.with_untracked(|p| {
            comments_by_file(&p.comments, f)
                .into_iter()
                .flat_map(|(_, list)| list.into_iter().map(|c| c.id))
                .collect()
        })
    }

    fn step(self, forward: bool) {
        let ids = self.shown_ids();
        let now = self.current.get_untracked();
        let at = now.and_then(|n| ids.iter().position(|i| i == &n));
        let to = match (at, forward) {
            (None, _) => 0,
            (Some(i), true) => i.saturating_add(1).min(ids.len().saturating_sub(1)),
            (Some(i), false) => i.saturating_sub(1),
        };
        if let Some(id) = ids.get(to) {
            self.current.set(Some(id.clone()));
            self.want.set(Some(id.clone()));
        }
    }

    fn fixable(self) -> Vec<String> {
        self.data.with(|p| {
            p.comments
                .iter()
                .filter(|c| c.fixable())
                .map(|c| c.id.clone())
                .collect()
        })
    }

    fn is_stop(self, id: &str) -> bool {
        match self.current.get() {
            Some(cur) => cur == id,
            None => {
                let f = self.filter.get().unwrap_or_default();
                self.data.with(|p| {
                    comments_by_file(&p.comments, f)
                        .first()
                        .and_then(|(_, l)| l.first())
                        .is_some_and(|c| c.id == id)
                })
            }
        }
    }
}

impl IntoElement for PullRequestReview {
    fn into_element(self) -> Element {
        let Self { props, filter, hands } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let r = Review {
                c,
                data,
                filter: once::use_model(filter),
                current: Signal::new(None),
                want: Signal::new(None),
            };
            let (retry, list_hands, fix_hands) = (hands.retry.clone(), hands.clone(), hands);
            card(c, "pr-review").child(header(r)).child(
                show(
                    move || data.with(|p| p.loading),
                    move || {
                        div()
                            .named("pr-review-skeleton")
                            .aria_label("Loading the review")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(10.0)
                            .padding(18.0)
                            .child(bar(c, 420.0))
                            .child(bar(c, 360.0))
                            .child(bar(c, 240.0))
                    },
                )
                .or_else(move || {
                    let retry = retry.clone();
                    let list_hands = list_hands.clone();
                    let fix_hands = fix_hands.clone();
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .child(summary(r))
                        .child(show(
                            move || data.with(|p| p.phase == ReviewPhase::Failed),
                            move || {
                                let retry = retry.clone();
                                let has = retry.is_some();
                                div()
                                    .named("pr-review-error")
                                    .role(Role::Alert)
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(8.0)
                                    .padding_x(18.0)
                                    .padding_y(12.0)
                                    .border_bottom(1.0)
                                    .border_color(move || c.get().border)
                                    .text_size(13.0)
                                    .child(
                                        icon(Icon::CircleAlert)
                                            .size(14.0)
                                            .text_color(move || c.get().status.red.fg),
                                    )
                                    .child(
                                        text_bound(move || {
                                            data.with(|p| {
                                                p.error.clone().unwrap_or_else(|| "The review stopped.".to_owned())
                                            })
                                        })
                                        .flex_grow(1.0),
                                    )
                                    .child(show(
                                        move || has,
                                        move || {
                                            let retry = retry.clone();
                                            outline("pr-review-retry")
                                                .aria_label("Try the review again")
                                                .on_click(move |_| {
                                                    if let Some(f) = &retry {
                                                        let _ = f.call(());
                                                    }
                                                })
                                                .child(text("Try again"))
                                        },
                                    ))
                            },
                        ))
                        .child(toolbar(r, fix_hands))
                        .child(list(r, list_hands))
                }),
            )
        })
        .into_element()
    }
}

fn header(r: Review) -> Div {
    let c = r.c;
    let data = r.data;
    div()
        .named("pr-review-header")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .padding_x(18.0)
        .padding_y(14.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .child(
                    icon(glyphs::git_pull_request())
                        .size(16.0)
                        .aria_hidden(true)
                        .text_color(move || c.get().status.green.fg),
                )
                .child(
                    text_bound(move || data.with(|p| p.title.clone()))
                        .named("pr-review-title")
                        .role(Role::Heading)
                        .aria_label(move || data.with(|p| Some(format!("{} #{}", p.title, p.number))))
                        .text_size(16.0)
                        .font_weight(600),
                )
                .child(
                    text_bound(move || data.with(|p| format!("#{}", p.number)))
                        .aria_hidden(true)
                        .text_size(16.0)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(
            div()
                .named("pr-review-meta")
                .display(Display::Flex)
                .align_items(Align::Center)
                .flex_wrap(true)
                .gap(10.0)
                .padding_left(24.0)
                .text_size(12.0)
                .text_color(move || c.get().fg_muted)
                .child(show(
                    move || data.with(|p| p.author.is_some()),
                    move || {
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(4.0)
                            .child(show(
                                move || data.with(|p| p.author.as_ref().is_some_and(|a| a.agent)),
                                || icon(Icon::Bot).size(12.0).aria_hidden(true),
                            ))
                            .child(text_bound(move || {
                                data.with(|p| {
                                    p.author
                                        .as_ref()
                                        .map(|a| {
                                            if a.agent {
                                                format!("{} (agent)", a.name)
                                            } else {
                                                a.name.clone()
                                            }
                                        })
                                        .unwrap_or_default()
                                })
                            }))
                    },
                ))
                .child(show(
                    move || data.with(|p| !p.branch.is_empty()),
                    move || {
                        text_bound(move || data.with(|p| format!("{} \u{2190} {}", p.base_branch, p.branch)))
                            .named("pr-review-branches")
                            .aria_label(move || data.with(|p| Some(format!("{} into {}", p.branch, p.base_branch))))
                            .font_family(move || c.mono())
                    },
                ))
                .child(show(
                    move || data.with(|p| !p.repo.is_empty()),
                    move || text_bound(move || data.with(|p| p.repo.clone())).font_family(move || c.mono()),
                ))
                .child(show(
                    move || data.with(|p| p.stats.is_some()),
                    move || {
                        let stats = move || data.with(|p| p.stats.unwrap_or_default());
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .child(text_bound(move || {
                                let n = stats().files;
                                format!("{n} {}", if n == 1 { "file" } else { "files" })
                            }))
                            .child(counts(c, move || {
                                let s = stats();
                                (s.additions, s.deletions)
                            }))
                    },
                )),
        )
}

fn summary(r: Review) -> Div {
    let c = r.c;
    let data = r.data;
    div()
        .named("pr-review-summary")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .padding_x(18.0)
        .padding_y(14.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(show(
            move || data.with(|p| !p.summary.is_empty()),
            move || {
                text_bound(move || data.with(|p| p.summary.clone()))
                    .text_size(14.0)
                    .line_height(22.0)
                    .max_width(620.0)
            },
        ))
        .child(
            div()
                .role(Role::List)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .child(each(
                    move || data.with(|p| p.highlights.clone()),
                    Clone::clone,
                    move |row| {
                        div()
                            .role(Role::ListItem)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(10.0)
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted)
                            .child(
                                div()
                                    .size(4.0)
                                    .radius(2.0)
                                    .flex_shrink(0.0)
                                    .background(move || c.get().fg_subtle),
                            )
                            .child(text_bound(move || row.with_item(Clone::clone)))
                    },
                )),
        )
        .child(show(
            move || data.with(|p| p.risk.is_some()),
            move || {
                let risk = move || data.with(|p| p.risk.clone());
                let tone = move || {
                    let t = c.get();
                    match risk().map(|r| r.level) {
                        Some(RiskLevel::High) => t.status.red,
                        Some(RiskLevel::Medium) => t.status.amber,
                        _ => t.status.green,
                    }
                };
                div()
                    .named("pr-review-risk")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .text_size(12.5)
                    .child(
                        icon(Icon::TriangleAlert)
                            .size(13.0)
                            .aria_hidden(true)
                            .text_color(move || tone().fg),
                    )
                    .child(
                        text_bound(move || {
                            match risk().map(|r| r.level) {
                                Some(RiskLevel::High) => "High risk",
                                Some(RiskLevel::Medium) => "Medium risk",
                                _ => "Low risk",
                            }
                            .to_owned()
                        })
                        .font_weight(500)
                        .text_color(move || tone().fg),
                    )
                    .child(
                        text_bound(move || risk().map(|r| r.reason).unwrap_or_default())
                            .text_color(move || c.get().fg_muted),
                    )
            },
        ))
        .child(show(
            move || data.with(|p| p.phase == ReviewPhase::Reviewing),
            move || {
                text_bound(move || {
                    data.with(|p| match &p.progress {
                        Some(f) => format!("Reviewing {f}"),
                        None => "Reviewing".to_owned(),
                    })
                })
                .named("pr-review-reviewing")
                .role(Role::Status)
                .text_size(12.5)
                .text_color(move || c.get().fg_muted)
                .shimmer(motion::shimmer())
            },
        ))
}

fn toolbar(r: Review, hands: Hands) -> Div {
    let c = r.c;
    let data = r.data;
    let tab = move |name: &'static str, label: &'static str, f: SeverityFilter| {
        let on = move || r.filter.get().unwrap_or_default() == f;
        let n = move || {
            data.with(|p| {
                p.comments
                    .iter()
                    .filter(|c| match f {
                        SeverityFilter::All => true,
                        SeverityFilter::Only(s) => c.severity == s,
                    })
                    .count()
            })
        };
        ghost(name)
            .aria_label(move || Some(format!("{label}, {}", n())))
            .aria_pressed(move || crate::code::parts::pressed(on()))
            .background(move || on().then(|| c.get().fill_active))
            .on_click(move |_| {
                r.filter.set(f);
                r.current.set(None);
            })
            .child(text(label))
            .child(
                text_bound(move || n().to_string())
                    .aria_hidden(true)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_subtle),
            )
    };
    let fix_all = hands.fix_all;
    let has_fix = fix_all.is_some();
    let fix = move || data.with(|p| p.fix.clone());
    div()
        .named("pr-review-toolbar")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding_x(18.0)
        .padding_y(10.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .child(
                    div()
                        .role(Role::Group)
                        .aria_label("Show comments")
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .gap(2.0)
                        .flex_grow(1.0)
                        .child(tab("pr-review-filter-all", "All", SeverityFilter::All))
                        .child(tab(
                            "pr-review-filter-critical",
                            "Critical",
                            SeverityFilter::Only(ReviewSeverity::Critical),
                        ))
                        .child(tab(
                            "pr-review-filter-warning",
                            "Warning",
                            SeverityFilter::Only(ReviewSeverity::Warning),
                        ))
                        .child(tab(
                            "pr-review-filter-suggestion",
                            "Suggestion",
                            SeverityFilter::Only(ReviewSeverity::Suggestion),
                        ))
                        .child(tab(
                            "pr-review-filter-nit",
                            "Nit",
                            SeverityFilter::Only(ReviewSeverity::Nit),
                        )),
                )
                .child(show(
                    move || has_fix && !r.fixable().is_empty(),
                    move || {
                        let fix_all = fix_all.clone();
                        let waiting = move || {
                            data.with(|p| p.phase != ReviewPhase::Done)
                                || fix().is_some_and(|f| f.phase == FixPhase::Fixing)
                        };
                        // One Fix all per review state until the host answers (the fix, the phase).
                        let sent = once_per(move || (data.with(|p| p.phase), fix(), r.fixable()));
                        outline("pr-review-fix-all")
                            .aria_label(move || {
                                Some(format!("Fix all {} suggestions in one commit", r.fixable().len()))
                            })
                            .aria_description(move || {
                                if data.with(|p| p.phase == ReviewPhase::Reviewing) {
                                    "Waits until the review is done".to_owned()
                                } else {
                                    String::new()
                                }
                            })
                            .unavailable(move || waiting() || sent.sent())
                            .on_click(move |_| {
                                if gui::untrack(waiting) || !sent.take() {
                                    return;
                                }
                                if let Some(f) = &fix_all {
                                    let _ = f.call(gui::untrack(move || r.fixable()));
                                }
                            })
                            .child(icon(Icon::ListChecks).size(14.0))
                            .child(text_bound(move || format!("Fix all {}", r.fixable().len())))
                    },
                )),
        )
        .child(show(
            move || fix().is_some(),
            move || {
                let failed = move || fix().is_some_and(|f| f.phase == FixPhase::Failed);
                div()
                    .named("pr-review-fix")
                    .role(Role::Status)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .text_size(12.5)
                    .text_color(move || {
                        if failed() {
                            c.get().status.red.fg
                        } else {
                            c.get().fg_muted
                        }
                    })
                    .child(show(failed, || icon(Icon::CircleAlert).size(13.0)))
                    .child(text_bound(move || match fix() {
                        Some(f) => match f.phase {
                            FixPhase::Fixing => format!("Fixing {} of {}", f.done, f.total),
                            FixPhase::Pushed => match &f.commit {
                                Some(sha) => format!("Fixed {} in {}", f.total, short_sha(sha)),
                                None => format!("Fixed {}", f.total),
                            },
                            FixPhase::Failed => format!(
                                "Fix all stopped after {} of {}. {}",
                                f.done,
                                f.total,
                                f.error.unwrap_or_default()
                            ),
                        },
                        None => String::new(),
                    }))
            },
        ))
}

fn list(r: Review, hands: Hands) -> Div {
    let c = r.c;
    let data = r.data;
    let groups = move || {
        let f = r.filter.get().unwrap_or_default();
        data.with(|p| comments_by_file(&p.comments, f))
    };
    div()
        .named("pr-review-comments")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .on_key_down(move |ev| {
            if is_letter(ev, "j") || ev.is(NamedKey::ArrowDown) && ev.modifiers.alt {
                r.step(true);
                return true;
            }
            if is_letter(ev, "k") {
                r.step(false);
                return true;
            }
            false
        })
        .child(show(
            move || groups().is_empty() && data.with(|p| p.phase == ReviewPhase::Done),
            move || {
                div()
                    .named("pr-review-clean")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .padding(18.0)
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted)
                    .child(
                        icon(Icon::CircleCheck)
                            .size(14.0)
                            .text_color(move || c.get().status.green.fg),
                    )
                    .child(text_bound(move || {
                        if r.filter.get().unwrap_or_default() == SeverityFilter::All {
                            "No issues found".to_owned()
                        } else {
                            "No comments of this severity".to_owned()
                        }
                    }))
            },
        ))
        .child(each(
            groups,
            |g: &(String, Vec<PrComment>)| g.0.clone(),
            move |row| {
                let hands = hands.clone();
                div()
                    .named("pr-review-file")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .padding_x(18.0)
                    .padding_y(14.0)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .child(path_text(c, move || row.with_item(|g| g.0.clone()), || false).text_size(12.5))
                            .child(
                                text_bound(move || row.with_item(|g| g.1.len().to_string()))
                                    .aria_hidden(true)
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_subtle),
                            ),
                    )
                    .child(each(
                        move || row.with_item(|g| g.1.clone()),
                        |c: &PrComment| c.id.clone(),
                        move |item| {
                            let hands = hands.clone();
                            once::component(move || comment(r, item, hands)).into_element()
                        },
                    ))
            },
        ))
}

fn severity_badge(c: ChatcnHandle, sev: impl Fn() -> ReviewSeverity + Copy + 'static) -> Div {
    div()
        .named("pr-review-severity")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .padding_x(6.0)
        .height(20.0)
        .radius(move || c.get().radius.sm)
        .border(1.0)
        .border_color(move || sev().tone(c).border)
        .background(move || sev().tone(c).bg)
        .text_color(move || sev().tone(c).fg)
        .text_size(11.5)
        .font_weight(500)
        .child(gui::component::dynamic_view(sev, |s| {
            icon(s.glyph()).size(12.0).aria_hidden(true)
        }))
        .child(text_bound(move || sev().word().to_owned()))
}

fn comment(r: Review, item: Row<PrComment, String>, hands: Hands) -> Div {
    let c = r.c;
    let key = Signal::new(item.key());
    let focus = FocusHandle::new();
    let wanted = move || key.with_untracked(|k| r.want.with(|w| w.as_deref() == Some(k.as_str())));
    let _w = gui::watch(wanted, move |hit, _| {
        if *hit {
            focus.focus();
            r.want.set(None);
        }
    });
    let status = move || item.with_item(|c| c.status);
    let open = move || status() == PrCommentStatus::Open;
    let title = move || item.with_item(|c| c.title.clone());
    // Apply, Resolve and Dismiss are one report per state of the comment: a second press before the host answers
    // (a new status) is the same request.
    let sent = once_per(move || item.with_item(Clone::clone));
    let has_file = hands.file.is_some();
    let file = hands.file.clone();
    let Hands {
        apply,
        resolve,
        dismiss,
        ..
    } = hands;
    div()
        .named("pr-review-comment")
        .role(Role::Article)
        .aria_label(move || Some(title()))
        .track_focus(focus)
        .focusable()
        .tab_stop(move || key.with_untracked(|k| r.is_stop(k)))
        .on_mouse_down(move |_| r.current.set(Some(key.get_untracked())))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .child(
                    text_bound(title)
                        .named("pr-review-comment-title")
                        .role(Role::Heading)
                        .text_size(13.5)
                        .font_weight(500)
                        .text_color(move || if open() { c.get().fg } else { c.get().fg_muted }),
                )
                .child(show(
                    move || !open(),
                    move || {
                        text_bound(move || status().word().to_owned())
                            .named("pr-review-comment-status")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle)
                    },
                )),
        )
        .child(show(open, move || {
            let (apply, resolve, dismiss, file) = (apply.clone(), resolve.clone(), dismiss.clone(), file.clone());
            let (can_apply, can_resolve, can_dismiss) = (apply.is_some(), resolve.is_some(), dismiss.is_some());
            let line = move || item.with_item(|c| c.line);
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(10.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .child(severity_badge(c, move || item.with_item(|c| c.severity)))
                        .child(
                            show(
                                move || has_file,
                                move || {
                                    let file = file.clone();
                                    div()
                                        .named("pr-review-line")
                                        .role(Role::Link)
                                        .focusable()
                                        .aria_label(move || {
                                            item.with_item(|c| Some(format!("{} line {}", c.path, c.line)))
                                        })
                                        .cursor(Cursor::Pointer)
                                        .text_size(12.0)
                                        .text_color(move || c.get().fg_muted)
                                        .underline(true)
                                        .on_click(move |_| {
                                            if let Some(f) = &file {
                                                let _ = f.call(item.with_item(|c| (c.path.clone(), c.line)));
                                            }
                                        })
                                        .child(text_bound(move || format!("Line {}", line())))
                                },
                            )
                            .or_else(move || {
                                text_bound(move || format!("Line {}", line()))
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_subtle)
                            }),
                        ),
                )
                .child(
                    text_bound(move || item.with_item(|c| c.body.clone()))
                        .named("pr-review-comment-body")
                        .text_size(13.0)
                        .line_height(21.0)
                        .max_width(620.0)
                        .text_color(move || c.get().fg_muted),
                )
                .child(show(
                    move || item.with_item(|c| c.suggestion.is_some()),
                    move || {
                        line_list(
                            c,
                            move || {
                                item.with_item(|c| {
                                    diff_lines(&c.code, c.suggestion.as_deref().unwrap_or_default(), c.line.max(1))
                                })
                            },
                            Edge::Diff,
                        )
                        .named("pr-review-suggestion")
                        .padding_y(4.0)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .radius(move || c.get().radius.md)
                        .overflow(Overflow::Hidden)
                        .font_family(move || c.mono())
                        .text_size(12.0)
                        .line_height(20.0)
                    },
                ))
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .child(show(
                            move || item.with_item(|c| c.suggestion.is_some()) && can_apply,
                            move || {
                                let apply = apply.clone();
                                outline("pr-review-apply")
                                    .aria_label(move || Some(format!("Apply suggestion: {}", title())))
                                    .unavailable(move || sent.sent())
                                    .on_click(move |_| Hands::call(apply.as_ref(), key.get_untracked(), sent))
                                    .child(icon(Icon::Check).size(13.0))
                                    .child(text("Apply suggestion"))
                            },
                        ))
                        .child(show(
                            move || can_resolve,
                            move || {
                                let resolve = resolve.clone();
                                ghost("pr-review-resolve")
                                    .aria_label(move || Some(format!("Resolve: {}", title())))
                                    .unavailable(move || sent.sent())
                                    .on_click(move |_| Hands::call(resolve.as_ref(), key.get_untracked(), sent))
                                    .child(text("Resolve"))
                            },
                        ))
                        .child(show(
                            move || can_dismiss,
                            move || {
                                let dismiss = dismiss.clone();
                                ghost("pr-review-dismiss")
                                    .aria_label(move || Some(format!("Dismiss: {}", title())))
                                    .unavailable(move || sent.sent())
                                    .on_click(move |_| Hands::call(dismiss.as_ref(), key.get_untracked(), sent))
                                    .child(text("Dismiss"))
                            },
                        )),
                )
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_group_by_file_most_severe_first() {
        let c = |id: &str, s: ReviewSeverity, path: &str, line: usize| PrComment::new(id, s, path, line, id);
        let all = [
            c("a", ReviewSeverity::Nit, "x.ts", 1),
            c("b", ReviewSeverity::Critical, "y.ts", 9),
            c("d", ReviewSeverity::Critical, "x.ts", 40),
            c("e", ReviewSeverity::Warning, "x.ts", 3),
        ];
        let files = comments_by_file(&all, SeverityFilter::All);
        let ids: Vec<Vec<&str>> = files
            .iter()
            .map(|(_, l)| l.iter().map(|c| c.id.as_str()).collect())
            .collect();
        assert_eq!(ids, [vec!["d", "e", "a"], vec!["b"]]);
        assert_eq!(files.first().map(|f| f.0.as_str()), Some("x.ts"));
        let only = comments_by_file(&all, SeverityFilter::Only(ReviewSeverity::Critical));
        assert_eq!(only.iter().map(|f| f.1.len()).sum::<usize>(), 2);
    }
}
