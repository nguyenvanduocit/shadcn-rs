//! Pull request card: a pull request an agent opened, with its merge box. Status as a glyph and a word, head into
//! base, the author (an agent gets a quiet Agent label), change totals with the five-cell bar and the files on
//! demand, checks with failures first, the review, and Merge gated the way a host gates it, with the reason in one
//! sentence when it is blocked. `compact` is one 40 px line for a chat answer.
//!
//! The gate ([`merge_gate`]): the pull request is open and not a draft, has no conflicts, every required check
//! passed and a review approved it. `can_merge` overrides the checks and review (conflicts and drafts still
//! block). A disabled Merge stays focusable and is described by the sentence that explains it. Merged, closed and
//! a failed merge are said once through a polite live region.

use std::rc::Rc;

use gui::component::{Row, dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Div, Element, Icon, Model, NamedKey, Role, Signal, div, icon, text, text_bound};
use shadcn::ShimmerExt;

use crate::code::agent_commits::plural;
use crate::code::ci_checks::status_mark;
use crate::code::glyphs;
use crate::code::parts::{announcer, bar, card, cells, chevron, copy_button, counts, ghost, once_per, outline, solid};
use crate::code::{ChangedFile, ChangedFilesProps, CheckStatus, changed_files};
use crate::hooks::use_copy;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a pull request is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PrStatus {
    /// Open for review.
    #[default]
    Open,
    /// A draft.
    Draft,
    /// Merged.
    Merged,
    /// Closed without merging.
    Closed,
}

impl PrStatus {
    /// Its word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Draft => "Draft",
            Self::Merged => "Merged",
            Self::Closed => "Closed",
        }
    }
}

/// Who opened it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PrAuthor {
    /// Their name.
    pub name: String,
    /// An agent, not a person.
    pub agent: bool,
}

impl PrAuthor {
    /// A person named `name`.
    #[must_use]
    pub fn person(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            agent: false,
        }
    }

    /// An agent named `name`.
    #[must_use]
    pub fn agent(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            agent: true,
        }
    }
}

/// One check run.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PullRequestCheck {
    /// Its name (`ci / lint`).
    pub name: String,
    /// Where it is.
    pub status: CheckStatus,
    /// Its result line.
    pub description: Option<String>,
    /// How long it took, once finished.
    pub duration_ms: Option<u64>,
    /// Its details page.
    pub href: Option<String>,
    /// Whether it blocks a merge.
    pub required: bool,
}

impl PullRequestCheck {
    setters!(
        name: String,
        status: CheckStatus,
        description: Option<String>,
        duration_ms: Option<u64>,
        href: Option<String>,
        required: bool,
    );

    /// Required check `name` at `status`.
    #[must_use]
    pub fn new(name: impl Into<String>, status: CheckStatus) -> Self {
        Self {
            name: name.into(),
            status,
            description: None,
            duration_ms: None,
            href: None,
            required: true,
        }
    }
}

/// The review decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PrReviewState {
    /// Approved.
    Approved,
    /// Changes requested.
    ChangesRequested,
    /// Waiting for a review.
    #[default]
    ReviewRequired,
    /// Commented without a decision.
    Commented,
}

/// The review decision with who made it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PrReview {
    /// The decision.
    pub state: PrReviewState,
    /// Who reviewed.
    pub reviewers: Vec<String>,
}

impl PrReview {
    /// `state` by `reviewers`.
    #[must_use]
    pub fn new(state: PrReviewState, reviewers: Vec<String>) -> Self {
        Self { state, reviewers }
    }

    /// In words: `Approved by Ines Duarte`.
    #[must_use]
    pub fn words(&self) -> String {
        let by = if self.reviewers.is_empty() {
            String::new()
        } else {
            format!(" by {}", self.reviewers.join(", "))
        };
        match self.state {
            PrReviewState::Approved => format!("Approved{by}"),
            PrReviewState::ChangesRequested => format!("Changes requested{by}"),
            PrReviewState::ReviewRequired => "Review required".to_owned(),
            PrReviewState::Commented => format!("Commented{by}"),
        }
    }
}

/// What the host says about merging.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Mergeable {
    /// Clean.
    Ready,
    /// Conflicts with the base branch.
    Conflicts,
    /// Branch protection says no.
    Blocked,
    /// Not known yet.
    #[default]
    Unknown,
}

/// A card, plain inside your surface, or one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PullRequestCardVariant {
    /// Its own card.
    #[default]
    Card,
    /// No border or fill.
    Plain,
    /// One 40 px line.
    Compact,
}

/// Totals without a file list: files, lines added, lines removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct PrStats {
    /// Files changed.
    pub files: usize,
    /// Lines added.
    pub additions: usize,
    /// Lines removed.
    pub deletions: usize,
}

/// What a pull request card shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PullRequestCardProps {
    /// Its title.
    pub title: String,
    /// Its number.
    pub number: u64,
    /// Open, draft, merged or closed.
    pub status: PrStatus,
    /// `owner/name`.
    pub repo: Option<String>,
    /// The head branch.
    pub branch: Option<String>,
    /// The base branch.
    pub base_branch: String,
    /// Who opened it.
    pub author: Option<PrAuthor>,
    /// Extra words in the meta line (`opened 6 min ago`).
    pub meta: Option<String>,
    /// The files it changes.
    pub files: Vec<ChangedFile>,
    /// Totals without a file list.
    pub stats: Option<PrStats>,
    /// Its check runs.
    pub checks: Vec<PullRequestCheck>,
    /// The review decision.
    pub review: Option<PrReview>,
    /// What the host says about merging.
    pub mergeable: Mergeable,
    /// The host's own decision; conflicts and drafts still block.
    pub can_merge: Option<bool>,
    /// Why branch protection blocks it, in your words.
    pub blocked_reason: Option<String>,
    /// A merge is in flight.
    pub merging: bool,
    /// Why the last merge failed: shows Retry merge.
    pub merge_error: Option<String>,
    /// The merge button's words.
    pub merge_label: String,
    /// Who merged or closed it.
    pub merged_by: Option<String>,
    /// Its page: Open pull request and Copy link.
    pub href: Option<String>,
    /// Not loaded yet: a skeleton in the card's shape.
    pub loading: bool,
    /// Card, plain or compact.
    pub variant: PullRequestCardVariant,
}

impl Default for PullRequestCardProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            number: 0,
            status: PrStatus::Open,
            repo: None,
            branch: None,
            base_branch: "main".to_owned(),
            author: None,
            meta: None,
            files: Vec::new(),
            stats: None,
            checks: Vec::new(),
            review: None,
            mergeable: Mergeable::Unknown,
            can_merge: None,
            blocked_reason: None,
            merging: false,
            merge_error: None,
            merge_label: "Merge".to_owned(),
            merged_by: None,
            href: None,
            loading: false,
            variant: PullRequestCardVariant::Card,
        }
    }
}

impl PullRequestCardProps {
    setters!(
        title: String,
        number: u64,
        status: PrStatus,
        repo: Option<String>,
        branch: Option<String>,
        base_branch: String,
        author: Option<PrAuthor>,
        meta: Option<String>,
        files: Vec<ChangedFile>,
        stats: Option<PrStats>,
        checks: Vec<PullRequestCheck>,
        review: Option<PrReview>,
        mergeable: Mergeable,
        can_merge: Option<bool>,
        blocked_reason: Option<String>,
        merging: bool,
        merge_error: Option<String>,
        merge_label: String,
        merged_by: Option<String>,
        href: Option<String>,
        loading: bool,
        variant: PullRequestCardVariant,
    );

    /// Pull request `number`, `title`, at `status`.
    #[must_use]
    pub fn new(title: impl Into<String>, number: u64, status: PrStatus) -> Self {
        Self {
            title: title.into(),
            number,
            status,
            ..Self::default()
        }
    }

    /// Files, lines added and removed: from the files, else from `stats`.
    #[must_use]
    pub fn totals(&self) -> PrStats {
        if self.files.is_empty() {
            return self.stats.unwrap_or_default();
        }
        self.files.iter().fold(
            PrStats {
                files: self.files.len(),
                ..PrStats::default()
            },
            |t, f| PrStats {
                additions: t.additions.saturating_add(f.additions),
                deletions: t.deletions.saturating_add(f.deletions),
                ..t
            },
        )
    }

    /// What the live region says once: merged, closed or a failed merge.
    #[must_use]
    pub fn outcome(&self) -> String {
        let by = self.merged_by.as_ref().map(|b| format!(" by {b}")).unwrap_or_default();
        match self.status {
            PrStatus::Merged => format!("Pull request {} merged{by}", self.number),
            PrStatus::Closed => format!("Pull request {} closed{by}", self.number),
            _ => self
                .merge_error
                .as_ref()
                .map(|e| format!("Merge failed. {e}"))
                .unwrap_or_default(),
        }
    }
}

/// Checks in the order the card shows them: failures first, then running, queued, passed and the rest; the host's
/// order within each.
#[must_use]
pub fn sort_checks(checks: &[PullRequestCheck]) -> Vec<PullRequestCheck> {
    let mut out = checks.to_vec();
    out.sort_by_key(|c| c.status.rank());
    out
}

/// The checks in a few words: `4 checks passed`, `1 failed, 3 passed`, `2 running, 1 passed`.
#[must_use]
pub fn summarize_checks(checks: &[PullRequestCheck]) -> String {
    let n = |s: CheckStatus| checks.iter().filter(|c| c.status == s).count();
    let (failed, running, queued, passed) = (
        n(CheckStatus::Failed),
        n(CheckStatus::Running),
        n(CheckStatus::Queued),
        n(CheckStatus::Passed),
    );
    if checks.is_empty() {
        return "No checks".to_owned();
    }
    if failed == 0 && running == 0 && queued == 0 {
        return if passed == checks.len() {
            format!("{} passed", plural(passed, "check", "checks"))
        } else {
            format!("{} done", plural(checks.len(), "check", "checks"))
        };
    }
    let mut parts = Vec::new();
    if failed > 0 {
        parts.push(format!("{failed} failed"));
    }
    if running > 0 {
        parts.push(format!("{running} running"));
    }
    if queued > 0 {
        parts.push(format!("{queued} queued"));
    }
    if passed > 0 {
        parts.push(format!("{passed} passed"));
    }
    parts.join(", ")
}

/// Whether Merge may run, or the one sentence that says why not.
///
/// # Errors
///
/// The reason the gate is closed.
pub fn merge_gate(p: &PullRequestCardProps) -> Result<(), String> {
    match p.status {
        PrStatus::Draft => return Err("Drafts cannot be merged. Mark it ready for review first.".to_owned()),
        PrStatus::Merged | PrStatus::Closed => {
            return Err(format!("This pull request is {}.", p.status.word().to_lowercase()));
        }
        PrStatus::Open => {}
    }
    if p.mergeable == Mergeable::Conflicts {
        return Err(format!(
            "This branch has conflicts with {}. Resolve them, then merge.",
            p.base_branch
        ));
    }
    let blocked = || {
        p.blocked_reason
            .clone()
            .unwrap_or_else(|| "Branch protection blocks merging.".to_owned())
    };
    match p.can_merge {
        Some(true) => return Ok(()),
        Some(false) => return Err(blocked()),
        None => {}
    }
    if p.mergeable == Mergeable::Blocked {
        return Err(blocked());
    }
    let required = |s: CheckStatus| p.checks.iter().filter(|c| c.required && c.status == s).count();
    let failed = required(CheckStatus::Failed);
    if failed > 0 {
        return Err(if failed == 1 {
            "A required check failed.".to_owned()
        } else {
            format!("{failed} required checks failed.")
        });
    }
    let waiting = required(CheckStatus::Running).saturating_add(required(CheckStatus::Queued));
    if waiting > 0 {
        return Err(format!(
            "Waiting for {}.",
            plural(waiting, "required check", "required checks")
        ));
    }
    // An allow-list: a required check lets the merge through only once it passed or was skipped. Every other
    // status (cancelled, and any added later) holds it; the match is exhaustive so a new status must say which.
    let unsettled = p
        .checks
        .iter()
        .filter(|c| {
            c.required
                && match c.status {
                    CheckStatus::Passed | CheckStatus::Skipped => false,
                    CheckStatus::Queued | CheckStatus::Running | CheckStatus::Failed | CheckStatus::Cancelled => true,
                }
        })
        .count();
    if unsettled > 0 {
        return Err(if unsettled == 1 {
            "A required check did not pass. Run it again, then merge.".to_owned()
        } else {
            format!("{unsettled} required checks did not pass. Run them again, then merge.")
        });
    }
    match p.review.as_ref().map(|r| r.state) {
        Some(PrReviewState::Approved) => Ok(()),
        Some(PrReviewState::ChangesRequested) => {
            Err("Changes were requested. Address them, then ask again.".to_owned())
        }
        _ => Err("Merging needs an approving review.".to_owned()),
    }
}

/// A pull request card being built.
#[must_use]
pub struct PullRequestCard {
    props: Value<PullRequestCardProps>,
    checks_open: Bind<bool>,
    on_merge: Option<Callback<()>>,
    on_ready_for_review: Option<Callback<()>>,
    on_file_select: Option<Callback<String>>,
    on_open: Option<Callback<String>>,
    actions: Option<Rc<dyn Fn() -> Element>>,
}

/// A pull request card showing `props` (a value, or a closure that reads the pull request as it changes).
pub fn pull_request_card<M>(props: impl IntoValue<PullRequestCardProps, M>) -> PullRequestCard {
    PullRequestCard {
        props: props.into_value(),
        checks_open: Bind::default_value(false),
        on_merge: None,
        on_ready_for_review: None,
        on_file_select: None,
        on_open: None,
        actions: None,
    }
}

impl PullRequestCard {
    /// The checks list is the caller's, both ways.
    pub fn checks_open(mut self, model: impl Into<Model<bool>>) -> Self {
        self.checks_open = self.checks_open.with_model(model);
        self
    }

    /// The checks list starts open.
    pub fn default_checks_open(mut self, on: bool) -> Self {
        self.checks_open = self.checks_open.with_default(on);
        self
    }

    /// Hears the checks list open and close.
    pub fn on_checks_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.checks_open = self.checks_open.on_change(f);
        self
    }

    /// Shows Merge on an open pull request.
    pub fn on_merge(mut self, f: impl Fn() + 'static) -> Self {
        self.on_merge = Some(Callback::new(move |()| f()));
        self
    }

    /// Shows Ready for review on a draft.
    pub fn on_ready_for_review(mut self, f: impl Fn() + 'static) -> Self {
        self.on_ready_for_review = Some(Callback::new(move |()| f()));
        self
    }

    /// Hears a file chosen in the expanded list.
    pub fn on_file_select(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_file_select = Some(Callback::new(f));
        self
    }

    /// Hears Open pull request (and a check's Details) with the address.
    pub fn on_open(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open = Some(Callback::new(f));
        self
    }

    /// Extra controls at the start of the footer.
    pub fn actions<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || f().into_element()));
        self
    }
}

/// The status glyph in its tint, swapping with a fade.
fn status_glyph(c: ChatcnHandle, s: impl Fn() -> PrStatus + Copy + 'static, size: f32) -> Div {
    div()
        .named("pull-request-glyph")
        .aria_hidden(true)
        .display(Display::Flex)
        .flex_shrink(0.0)
        .icon_size(size)
        .text_color(move || {
            let t = c.get();
            match s() {
                PrStatus::Open => t.status.green.fg,
                PrStatus::Draft => t.fg_subtle,
                PrStatus::Merged => t.status.purple.fg,
                PrStatus::Closed => t.status.red.fg,
            }
        })
        .child(dynamic_view(s, |s| {
            let g = match s {
                PrStatus::Open => glyphs::git_pull_request(),
                PrStatus::Draft => glyphs::git_pull_request_draft(),
                PrStatus::Merged => glyphs::git_merge(),
                PrStatus::Closed => glyphs::git_pull_request_closed(),
            };
            div().animation(motion::swap_in(0.9)).child(icon(g))
        }))
}

#[derive(Clone)]
struct Hands {
    merge: Option<Callback<()>>,
    ready: Option<Callback<()>>,
    file: Option<Callback<String>>,
    open: Option<Callback<String>>,
}

impl Hands {
    fn open(&self, href: Option<String>) {
        if let (Some(f), Some(h)) = (&self.open, href) {
            let _ = f.call(h);
        }
    }
}

impl IntoElement for PullRequestCard {
    fn into_element(self) -> Element {
        let Self {
            props,
            checks_open,
            on_merge,
            on_ready_for_review,
            on_file_select,
            on_open,
            actions,
        } = self;
        let hands = Hands {
            merge: on_merge,
            ready: on_ready_for_review,
            file: on_file_select,
            open: on_open,
        };
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let compact = move || data.with(|p| p.variant) == PullRequestCardVariant::Compact;
            let checks_open = once::use_model(checks_open);
            // Checks open by themselves when one fails.
            let failing = move || data.with(|p| p.checks.iter().any(|c| c.status == CheckStatus::Failed));
            if gui::untrack(failing) {
                checks_open.set(true);
            }
            let _fail = gui::watch(failing, move |on, _| {
                if *on {
                    checks_open.set(true);
                }
            });
            let (h1, h2) = (hands.clone(), hands.clone());
            let actions = actions.clone();
            show(compact, move || compact_row(c, data, h1.clone()))
                .or_else(move || full(c, data, checks_open, h2.clone(), actions.clone()))
        })
        .into_element()
    }
}

/// The compact line; with an address the whole line is the link.
fn compact_row(c: ChatcnHandle, data: Computed<PullRequestCardProps>, hands: Hands) -> Div {
    let has_href = move || data.with(|p| p.href.is_some());
    div().child(dynamic_view(has_href, move |linked| {
        compact_line(c, data, hands.clone(), *linked)
    }))
}

fn compact_line(c: ChatcnHandle, data: Computed<PullRequestCardProps>, hands: Hands, linked: bool) -> Div {
    let i = Interaction::new();
    let has_href = move || linked;
    let n = move |s: CheckStatus| data.with(|p| p.checks.iter().filter(|c| c.status == s).count());
    let line = div()
        .named("pull-request-compact")
        .role(if linked { Role::Link } else { Role::Group });
    let line = if linked { line.focusable() } else { line };
    line.interaction(i)
        .aria_label(move || {
            Some(data.with(|p| {
                format!(
                    "{} pull request {}: {}, {}",
                    p.status.word(),
                    p.number,
                    p.title,
                    summarize_checks(&p.checks)
                )
            }))
        })
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .height(40.0)
        .padding_x(12.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || {
            if i.hovered() && has_href() {
                c.get().fill
            } else {
                c.get().card
            }
        })
        .cursor(move || if has_href() { Cursor::Pointer } else { Cursor::Default })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .text_size(13.0)
        .on_click({
            let hands = hands.clone();
            move |_| hands.open(data.with_untracked(|p| p.href.clone()))
        })
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Enter) {
                hands.open(data.with_untracked(|p| p.href.clone()));
                true
            } else {
                false
            }
        })
        .child(status_glyph(c, move || data.with(|p| p.status), 15.0))
        .child(
            text_bound(move || data.with(|p| p.title.clone()))
                .aria_hidden(true)
                .font_weight(500)
                .truncate(true)
                .nowrap(true)
                .min_width(0.0)
                .flex_grow(1.0),
        )
        .child(
            text_bound(move || data.with(|p| format!("#{}", p.number)))
                .aria_hidden(true)
                .tabular_nums(true)
                .text_color(move || c.get().fg_subtle),
        )
        .child(show(
            move || data.with(|p| !p.checks.is_empty()),
            move || {
                div()
                    .named("pull-request-compact-checks")
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .text_size(12.0)
                    .tabular_nums(true)
                    .child(show(
                        move || n(CheckStatus::Passed) > 0,
                        move || {
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(2.0)
                                .text_color(move || c.get().status.green.fg)
                                .child(icon(Icon::Check).size(12.0))
                                .child(text_bound(move || n(CheckStatus::Passed).to_string()))
                        },
                    ))
                    .child(show(
                        move || n(CheckStatus::Failed) > 0,
                        move || {
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(2.0)
                                .text_color(move || c.get().status.red.fg)
                                .child(icon(Icon::X).size(12.0))
                                .child(text_bound(move || n(CheckStatus::Failed).to_string()))
                        },
                    ))
            },
        ))
        .child(
            counts(c, move || {
                data.with(|p| {
                    let t = p.totals();
                    (t.additions, t.deletions)
                })
            })
            .aria_hidden(true),
        )
}

fn full(
    c: ChatcnHandle,
    data: Computed<PullRequestCardProps>,
    checks_open: once::UseModel<bool>,
    hands: Hands,
    actions: Option<Rc<dyn Fn() -> Element>>,
) -> Div {
    let plain = move || data.with(|p| p.variant) == PullRequestCardVariant::Plain;
    let status = move || data.with(|p| p.status);
    let settled = move || matches!(status(), PrStatus::Merged | PrStatus::Closed);
    let files_open = Signal::new(false);
    card(c, "pull-request-card")
        .role(Role::Article)
        .aria_label(move || Some(data.with(|p| format!("Pull request {}: {}", p.number, p.title))))
        .border(move || if plain() { 0.0 } else { 1.0 })
        .background(move || (!plain()).then(|| c.get().card))
        .child(announcer("pull-request-said", move || {
            data.with(PullRequestCardProps::outcome)
        }))
        .child(
            show(
                move || data.with(|p| p.loading),
                move || {
                    div()
                        .named("pull-request-skeleton")
                        .aria_label("Loading pull request")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(10.0)
                        .padding(16.0)
                        .child(bar(c, 220.0))
                        .child(bar(c, 160.0))
                        .child(bar(c, 260.0))
                        .child(bar(c, 120.0))
                },
            )
            .or_else(move || {
                let hands = hands.clone();
                let actions = actions.clone();
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .child(header(c, data))
                    .child(show(
                        move || !settled(),
                        move || {
                            let hands = hands.clone();
                            let actions = actions.clone();
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .child(files_section(c, data, files_open, hands.clone()))
                                .child(checks_section(c, data, checks_open, hands.clone()))
                                .child(review_row(c, data))
                                .child(merge_box(c, data, hands, actions.clone()))
                        },
                    ))
                    .child(show(settled, move || {
                        div()
                            .named("pull-request-settled")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .padding_x(16.0)
                            .padding_bottom(14.0)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                            .child(text_bound(move || {
                                data.with(|p| {
                                    let verb = if p.status == PrStatus::Merged {
                                        "Merged"
                                    } else {
                                        "Closed"
                                    };
                                    let by = p.merged_by.as_ref().map(|b| format!(" by {b}")).unwrap_or_default();
                                    let t = p.totals();
                                    format!(
                                        "{verb}{by} into {}, {}",
                                        p.base_branch,
                                        plural(t.files, "file", "files")
                                    )
                                })
                            }))
                    }))
            }),
        )
}

fn header(c: ChatcnHandle, data: Computed<PullRequestCardProps>) -> Div {
    let status = move || data.with(|p| p.status);
    div()
        .named("pull-request-header")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .padding_x(16.0)
        .padding_top(14.0)
        .padding_bottom(10.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(10.0)
                .child(div().padding_top(2.0).child(status_glyph(c, status, 16.0)))
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(4.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Baseline)
                                .gap(6.0)
                                .child(
                                    text_bound(move || data.with(|p| p.title.clone()))
                                        .named("pull-request-title")
                                        .role(Role::Heading)
                                        .text_size(14.0)
                                        .font_weight(600)
                                        .min_width(0.0),
                                )
                                .child(
                                    text_bound(move || data.with(|p| format!("#{}", p.number)))
                                        .text_size(13.0)
                                        .tabular_nums(true)
                                        .text_color(move || c.get().fg_subtle),
                                ),
                        )
                        .child(
                            div()
                                .named("pull-request-meta")
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted)
                                .child(
                                    text_bound(move || status().word().to_owned())
                                        .named("pull-request-status")
                                        .font_weight(500)
                                        .text_color(move || {
                                            let t = c.get();
                                            match status() {
                                                PrStatus::Open => t.status.green.fg,
                                                PrStatus::Draft => t.fg_muted,
                                                PrStatus::Merged => t.status.purple.fg,
                                                PrStatus::Closed => t.status.red.fg,
                                            }
                                        }),
                                )
                                .child(show(
                                    move || data.with(|p| p.repo.is_some()),
                                    move || text_bound(move || data.with(|p| p.repo.clone().unwrap_or_default())),
                                ))
                                .child(show(
                                    move || data.with(|p| p.author.is_some()),
                                    move || {
                                        div()
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .gap(4.0)
                                            .child(text_bound(move || {
                                                data.with(|p| {
                                                    p.author.as_ref().map(|a| a.name.clone()).unwrap_or_default()
                                                })
                                            }))
                                            .child(show(
                                                move || data.with(|p| p.author.as_ref().is_some_and(|a| a.agent)),
                                                move || {
                                                    text("Agent")
                                                        .named("pull-request-agent")
                                                        .text_size(11.0)
                                                        .padding_x(4.0)
                                                        .radius(4.0)
                                                        .background(move || c.get().fill)
                                                        .text_color(move || c.get().fg_subtle)
                                                },
                                            ))
                                    },
                                ))
                                .child(show(
                                    move || data.with(|p| p.meta.is_some()),
                                    move || {
                                        text_bound(move || data.with(|p| p.meta.clone().unwrap_or_default()))
                                            .text_color(move || c.get().fg_subtle)
                                    },
                                )),
                        ),
                ),
        )
        .child(show(
            move || data.with(|p| p.branch.is_some()),
            move || {
                div()
                    .named("pull-request-branches")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .padding_left(26.0)
                    .text_size(12.0)
                    .font_family(move || c.mono())
                    .text_color(move || c.get().fg_muted)
                    .child(
                        text_bound(move || data.with(|p| p.branch.clone().unwrap_or_default()))
                            .truncate(true)
                            .nowrap(true)
                            .min_width(0.0),
                    )
                    .child(
                        icon(Icon::ArrowRight)
                            .size(12.0)
                            .aria_label("into")
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(text_bound(move || data.with(|p| p.base_branch.clone())).flex_shrink(0.0))
            },
        ))
}

/// A section row that opens and closes its list.
fn disclosure(c: ChatcnHandle, name: &'static str, open: impl Fn() -> bool + Copy + 'static) -> Div {
    let i = Interaction::new();
    div()
        .named(name)
        .role(Role::Button)
        .interaction(i)
        .focusable()
        .aria_expanded(move || Some(open()))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .min_height(36.0)
        .padding_x(16.0)
        .cursor(Cursor::Pointer)
        .text_size(12.0)
        .background(move || i.hovered().then(|| c.get().fill))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
}

fn files_section(c: ChatcnHandle, data: Computed<PullRequestCardProps>, open: Signal<bool>, hands: Hands) -> Div {
    let has_list = move || data.with(|p| !p.files.is_empty());
    let totals = move || data.with(PullRequestCardProps::totals);
    let toggle = move || {
        if has_list() {
            open.set(!open.get_untracked());
        }
    };
    div()
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(
            disclosure(c, "pull-request-files", move || open.get() && has_list())
                .tab_stop(has_list)
                .aria_label(move || {
                    let t = totals();
                    Some(format!(
                        "{}, {} added, {} removed",
                        plural(t.files, "file changed", "files changed"),
                        t.additions,
                        t.deletions
                    ))
                })
                .on_click(move |_| toggle())
                .on_key_down(move |ev| {
                    if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                        toggle();
                        true
                    } else {
                        false
                    }
                })
                .child(
                    icon(Icon::FileCode)
                        .size(13.0)
                        .aria_hidden(true)
                        .text_color(move || c.get().fg_subtle),
                )
                .child(
                    text_bound(move || plural(totals().files, "file", "files"))
                        .aria_hidden(true)
                        .flex_grow(1.0),
                )
                .child(counts(c, move || (totals().additions, totals().deletions)).aria_hidden(true))
                .child(cells(c, move || (totals().additions, totals().deletions)))
                .child(show(has_list, move || chevron(c, move || open.get()))),
        )
        .child(show(
            move || open.get() && has_list(),
            move || {
                let pick = hands.file.clone();
                div()
                    .named("pull-request-file-list")
                    .padding_x(8.0)
                    .padding_bottom(6.0)
                    .animation(motion::enter(motion::DISCLOSE))
                    .child(
                        changed_files(move || ChangedFilesProps::new(data.with(|p| p.files.clone()))).on_value_change(
                            move |path: String| {
                                if let Some(f) = &pick {
                                    let _ = f.call(path);
                                }
                            },
                        ),
                    )
            },
        ))
}

fn checks_section(
    c: ChatcnHandle,
    data: Computed<PullRequestCardProps>,
    open: once::UseModel<bool>,
    hands: Hands,
) -> Div {
    let is_open = move || open.get().unwrap_or(false);
    let toggle = move || open.set(!open.get_untracked().unwrap_or(false));
    let worst = move || data.with(|p| sort_checks(&p.checks).first().map_or(CheckStatus::Passed, |c| c.status));
    div().child(show(
        move || data.with(|p| !p.checks.is_empty()),
        move || {
            let hands = hands.clone();
            div()
                .border_top(1.0)
                .border_color(move || c.get().border)
                .child(
                    disclosure(c, "pull-request-checks", is_open)
                        .aria_label(move || Some(format!("Checks: {}", data.with(|p| summarize_checks(&p.checks)))))
                        .on_click(move |_| toggle())
                        .on_key_down(move |ev| {
                            if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                                toggle();
                                true
                            } else {
                                false
                            }
                        })
                        .child(status_mark(c, worst).aria_hidden(true))
                        .child(
                            text_bound(move || data.with(|p| summarize_checks(&p.checks)))
                                .named("pull-request-checks-summary")
                                .aria_hidden(true)
                                .flex_grow(1.0),
                        )
                        .child(chevron(c, is_open)),
                )
                .child(show(is_open, move || {
                    let hands = hands.clone();
                    div()
                        .named("pull-request-check-list")
                        .role(Role::List)
                        .aria_label("Checks")
                        .padding_bottom(6.0)
                        .animation(motion::enter(motion::DISCLOSE))
                        .child(each(
                            move || data.with(|p| sort_checks(&p.checks)),
                            |k: &PullRequestCheck| k.name.clone(),
                            move |row| check_row(c, row, hands.clone()),
                        ))
                }))
        },
    ))
}

fn check_row(c: ChatcnHandle, row: Row<PullRequestCheck, String>, hands: Hands) -> Div {
    let st = move || row.with_item(|k| k.status);
    div()
        .named("pull-request-check")
        .role(Role::ListItem)
        .aria_label(move || {
            Some(row.with_item(|k| {
                let mut s = format!("{}, {}", k.name, k.status.word().to_lowercase());
                if let Some(ms) = k.duration_ms {
                    s.push_str(&format!(", {}", crate::code::format_ms(ms)));
                }
                if !k.required {
                    s.push_str(", not required");
                }
                s
            }))
        })
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .min_height(30.0)
        .padding_left(16.0)
        .padding_right(10.0)
        .text_size(12.0)
        .child(status_mark(c, st).aria_hidden(true))
        .child(
            text_bound(move || row.with_item(|k| k.name.clone()))
                .aria_hidden(true)
                .font_weight(500)
                .nowrap(true)
                .flex_shrink(0.0),
        )
        .child(
            text_bound(move || row.with_item(|k| k.description.clone().unwrap_or_default()))
                .aria_hidden(true)
                .text_color(move || c.get().fg_subtle)
                .truncate(true)
                .nowrap(true)
                .min_width(0.0)
                .flex_grow(1.0),
        )
        .child(
            text_bound(move || row.with_item(|k| k.duration_ms.map(crate::code::format_ms).unwrap_or_default()))
                .aria_hidden(true)
                .tabular_nums(true)
                .text_color(move || c.get().fg_subtle),
        )
        .child(show(
            move || row.with_item(|k| k.href.is_some()),
            move || {
                let hands = hands.clone();
                ghost("pull-request-check-details")
                    .role(Role::Link)
                    .aria_label(move || Some(row.with_item(|k| format!("Details for {}", k.name))))
                    .child(text("Details"))
                    .on_click(move |_| hands.open(gui::untrack(|| row.with_item(|k| k.href.clone()))))
            },
        ))
}

fn review_row(c: ChatcnHandle, data: Computed<PullRequestCardProps>) -> Div {
    let state = move || data.with(|p| p.review.as_ref().map(|r| r.state));
    div().child(show(
        move || state().is_some(),
        move || {
            div()
                .named("pull-request-review")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .min_height(36.0)
                .padding_x(16.0)
                .border_top(1.0)
                .border_color(move || c.get().border)
                .text_size(12.0)
                .child(
                    div()
                        .aria_hidden(true)
                        .display(Display::Flex)
                        .icon_size(13.0)
                        .text_color(move || {
                            let t = c.get();
                            match state() {
                                Some(PrReviewState::Approved) => t.status.green.fg,
                                Some(PrReviewState::ChangesRequested) => t.status.red.fg,
                                _ => t.fg_subtle,
                            }
                        })
                        .child(dynamic_view(state, |s| match s {
                            Some(PrReviewState::Approved) => icon(Icon::CircleCheck),
                            Some(PrReviewState::ChangesRequested) => icon(Icon::FilePen),
                            Some(PrReviewState::Commented) => icon(glyphs::message_square()),
                            _ => icon(Icon::User),
                        })),
                )
                .child(text_bound(move || {
                    data.with(|p| p.review.as_ref().map(PrReview::words).unwrap_or_default())
                }))
        },
    ))
}

/// The pull request's state as far as a report of Merge or Ready for review goes: which one, its status and branch,
/// and what the host said of merging. A change of any of it is the host's answer.
type PrState = (
    u64,
    PrStatus,
    Option<String>,
    Mergeable,
    Option<bool>,
    bool,
    Option<String>,
);

fn pr_state(p: &PullRequestCardProps) -> PrState {
    (
        p.number,
        p.status,
        p.branch.clone(),
        p.mergeable,
        p.can_merge,
        p.merging,
        p.merge_error.clone(),
    )
}

fn merge_box(
    c: ChatcnHandle,
    data: Computed<PullRequestCardProps>,
    hands: Hands,
    actions: Option<Rc<dyn Fn() -> Element>>,
) -> Div {
    let gate = move || data.with(merge_gate);
    let status = move || data.with(|p| p.status);
    let merging = move || data.with(|p| p.merging);
    let has_merge = hands.merge.is_some();
    let has_ready = hands.ready.is_some();
    let copier = use_copy();
    let shows_merge = move || has_merge && status() == PrStatus::Open;
    // Merge and Ready for review are each reported once for the pull request's state they were pressed in; the
    // next report waits until the host says something changed (merging, an error, the status, the branch), so a
    // double click before the host answers is one request.
    let merge_sent = once_per(move || data.with(pr_state));
    let ready_sent = once_per(move || data.with(pr_state));
    div()
        .named("pull-request-merge")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding_x(16.0)
        .padding_y(10.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(show(
            move || data.with(|p| p.merge_error.is_some()) && !merging(),
            move || {
                div()
                    .named("pull-request-merge-error")
                    .role(Role::Alert)
                    .display(Display::Flex)
                    .gap(8.0)
                    .padding(10.0)
                    .radius(move || c.get().radius.md)
                    .background(move || c.get().status.red.bg)
                    .text_size(12.0)
                    .child(
                        icon(Icon::CircleAlert)
                            .size(14.0)
                            .text_color(move || c.get().status.red.fg),
                    )
                    .child(text_bound(move || {
                        data.with(|p| p.merge_error.clone().unwrap_or_default())
                    }))
            },
        ))
        .child(show(
            move || shows_merge() && gate().is_err() && !merging(),
            move || {
                div()
                    .named("pull-request-merge-reason")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
                    .child(
                        icon(Icon::CircleAlert)
                            .size(13.0)
                            .aria_hidden(true)
                            .text_color(move || c.get().status.amber.fg),
                    )
                    .child(text_bound(move || gate().err().unwrap_or_default()))
            },
        ))
        .child(
            div()
                .named("pull-request-footer")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .children(actions.as_ref().map(|f| f()))
                .child(show(move || data.with(|p| p.href.is_some()), {
                    let hands = hands.clone();
                    move || {
                        let hands = hands.clone();
                        div()
                            .display(Display::Flex)
                            .gap(2.0)
                            .child(copy_button(
                                c,
                                "pull-request-copy",
                                copier,
                                || "Copy link".to_owned(),
                                move || data.with_untracked(|p| p.href.clone().unwrap_or_default()),
                            ))
                            .child(
                                ghost("pull-request-open")
                                    .role(Role::Link)
                                    .aria_label("Open pull request")
                                    .child(text("Open pull request"))
                                    .child(icon(Icon::ArrowUpRight).size(12.0))
                                    .on_click(move |_| hands.open(data.with_untracked(|p| p.href.clone()))),
                            )
                    }
                }))
                .child(div().flex_grow(1.0))
                .child(show(move || has_ready && status() == PrStatus::Draft, {
                    let ready = hands.ready.clone();
                    move || {
                        let ready = ready.clone();
                        outline("pull-request-ready")
                            .aria_label("Ready for review")
                            .unavailable(move || ready_sent.sent())
                            .child(text("Ready for review"))
                            .on_click(move |_| {
                                if let Some(f) = &ready
                                    && ready_sent.take()
                                {
                                    let _ = f.call(());
                                }
                            })
                    }
                }))
                .child(show(shows_merge, {
                    let merge = hands.merge;
                    move || {
                        let merge = merge.clone();
                        solid("pull-request-merge-button")
                            .unavailable(move || gate().is_err() || merging() || merge_sent.sent())
                            .aria_label(move || {
                                Some(data.with(|p| {
                                    if p.merging {
                                        "Merging".to_owned()
                                    } else if p.merge_error.is_some() {
                                        "Retry merge".to_owned()
                                    } else {
                                        p.merge_label.clone()
                                    }
                                }))
                            })
                            .aria_description(move || gate().err().unwrap_or_default())
                            .on_click(move |_| {
                                // The gate is read from the props now, whatever path got here.
                                if data.with_untracked(merge_gate).is_ok()
                                    && !data.with_untracked(|p| p.merging)
                                    && let Some(f) = &merge
                                    && merge_sent.take()
                                {
                                    let _ = f.call(());
                                }
                            })
                            .child(dynamic_view(merging, |m| {
                                if *m {
                                    shadcn::spinner().size(12.0).into_element()
                                } else {
                                    icon(glyphs::git_merge()).size(12.0).into_element()
                                }
                            }))
                            .child(
                                show(merging, || text("Merging").shimmer(motion::shimmer())).or_else(move || {
                                    text_bound(move || {
                                        data.with(|p| {
                                            if p.merge_error.is_some() {
                                                "Retry merge".to_owned()
                                            } else {
                                                p.merge_label.clone()
                                            }
                                        })
                                    })
                                }),
                            )
                    }
                })),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pr() -> PullRequestCardProps {
        PullRequestCardProps::new("Paginate", 482, PrStatus::Open)
            .mergeable(Mergeable::Ready)
            .checks(vec![
                PullRequestCheck::new("ci / lint", CheckStatus::Passed),
                PullRequestCheck::new("preview", CheckStatus::Failed).required(false),
            ])
            .review(Some(PrReview::new(PrReviewState::Approved, vec!["Ines".to_owned()])))
    }

    #[test]
    fn the_gate_follows_the_host_rules_in_order() {
        assert_eq!(merge_gate(&pr()), Ok(()), "an optional failure never blocks");
        assert!(merge_gate(&pr().status(PrStatus::Draft)).is_err());
        assert!(merge_gate(&pr().mergeable(Mergeable::Conflicts).can_merge(Some(true))).is_err());
        assert_eq!(merge_gate(&pr().review(None).can_merge(Some(true))), Ok(()));
        let failing = pr().checks(vec![PullRequestCheck::new("ci / test", CheckStatus::Failed)]);
        assert_eq!(merge_gate(&failing), Err("A required check failed.".to_owned()));
        assert_eq!(
            merge_gate(&pr().review(Some(PrReview::new(PrReviewState::ChangesRequested, Vec::new())))),
            Err("Changes were requested. Address them, then ask again.".to_owned())
        );
        assert_eq!(summarize_checks(&pr().checks), "1 failed, 1 passed");
        assert_eq!(
            sort_checks(&pr().checks).first().map(|c| c.name.as_str()),
            Some("preview")
        );
    }
}
