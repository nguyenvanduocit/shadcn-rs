//! Agent commits: the commits an agent made in one session, newest on top on a rail, each with its short sha, time,
//! files and line counts, its files a press away, and a Revert. The header totals the session's net diff, so a
//! reverted commit leaves the totals. A later commit that changes a file an earlier one changed (or that the earlier
//! one names as a dependent) builds on it: pointing at Revert lights those commits on the rail, and the confirm
//! offers to revert them all, newest first, or this one alone.
//!
//! The commits are an ordered list; each subject is a button with its expanded state. The confirm is an alert
//! dialog that says the count and the shared file and takes focus on its first action; Escape closes it and focus
//! goes back to Revert. Status letters are heard as words, counts as added and removed. Dots and lit rows change
//! colour over 150 ms; the confirm and the files fade in over 180 ms (fades only, so reduced motion keeps them).

use std::collections::{BTreeMap, BTreeSet};

use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, FocusHandle, Icon, NamedKey, Role, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, ShimmerExt, button};

use crate::code::glyphs;
use crate::code::parts::{
    ChangedFile, FileStatus, announcer, bar, card, cells, chevron, copy_button, counts, ghost, outline, path_text,
    short_sha, solid, status_letter,
};
use crate::hooks::use_copy;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// One commit of the session.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct AgentCommit {
    /// The full sha; seven characters show.
    pub sha: String,
    /// The subject, then the body.
    pub message: String,
    /// When it was made, as the app words it (`14:31`).
    pub time: Option<String>,
    /// The files it changed.
    pub files: Vec<ChangedFile>,
    /// Later commits that build on it beyond those sharing a file, by sha.
    pub dependents: Vec<String>,
    /// The sha of the commit that reverted it.
    pub reverted_by: Option<String>,
}

impl AgentCommit {
    setters!(
        sha: String,
        message: String,
        time: Option<String>,
        files: Vec<ChangedFile>,
        dependents: Vec<String>,
        reverted_by: Option<String>,
    );

    /// The commit `sha` with `message`.
    #[must_use]
    pub fn new(sha: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            sha: sha.into(),
            message: message.into(),
            ..Self::default()
        }
    }

    /// The message's first line.
    #[must_use]
    pub fn subject(&self) -> String {
        self.message.lines().next().unwrap_or_default().to_owned()
    }

    /// The first seven characters of the sha.
    #[must_use]
    pub fn short(&self) -> String {
        short_sha(&self.sha)
    }

    /// Lines added and removed in all its files.
    #[must_use]
    pub fn stats(&self) -> (usize, usize) {
        self.files.iter().fold((0, 0), |(a, d), f| {
            (a.saturating_add(f.additions), d.saturating_add(f.deletions))
        })
    }

    fn touches(&self, path: &str) -> bool {
        self.files.iter().any(|f| f.path == path)
    }
}

/// What the session is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AgentCommitsStatus {
    /// Done for now.
    #[default]
    Idle,
    /// The commits are loading.
    Loading,
    /// The agent is writing the next commit.
    Committing,
}

/// What agent commits show.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AgentCommitsProps {
    /// The commits, oldest first.
    pub commits: Vec<AgentCommit>,
    /// The session's branch.
    pub branch: Option<String>,
    /// The branch it started from.
    pub base: Option<String>,
    /// Idle, loading or committing.
    pub status: AgentCommitsStatus,
    /// Commits whose files start open, by sha (read once, at mount).
    pub default_expanded: Vec<String>,
    /// The heading. Commits this session by default.
    pub title: String,
}

impl Default for AgentCommitsProps {
    fn default() -> Self {
        Self {
            commits: Vec::new(),
            branch: None,
            base: None,
            status: AgentCommitsStatus::Idle,
            default_expanded: Vec::new(),
            title: "Commits this session".to_owned(),
        }
    }
}

impl AgentCommitsProps {
    setters!(
        commits: Vec<AgentCommit>,
        branch: Option<String>,
        base: Option<String>,
        status: AgentCommitsStatus,
        default_expanded: Vec<String>,
        title: String,
    );

    /// The commits in `commits`, oldest first.
    #[must_use]
    pub fn new(commits: Vec<AgentCommit>) -> Self {
        Self {
            commits,
            ..Self::default()
        }
    }

    /// The session's net change: commits that stand, distinct files, lines added and removed, and commits
    /// reverted.
    #[must_use]
    pub fn totals(&self) -> (usize, usize, usize, usize, usize) {
        let standing: Vec<&AgentCommit> = self.commits.iter().filter(|c| c.reverted_by.is_none()).collect();
        let files: BTreeSet<&str> = standing
            .iter()
            .flat_map(|c| c.files.iter().map(|f| f.path.as_str()))
            .collect();
        let (add, del) = standing.iter().fold((0_usize, 0_usize), |(a, d), c| {
            let (ca, cd) = c.stats();
            (a.saturating_add(ca), d.saturating_add(cd))
        });
        let reverted = self.commits.len().saturating_sub(standing.len());
        (standing.len(), files.len(), add, del, reverted)
    }
}

/// The shas to revert with `sha`, newest first, `sha` last: every later commit still standing that changes a file
/// one of them changed, or that one of them names as a dependent. Empty when `sha` is not in `commits`.
#[must_use]
pub fn revert_set(commits: &[AgentCommit], sha: &str) -> Vec<String> {
    let Some(at) = commits.iter().position(|c| c.sha == sha) else {
        return Vec::new();
    };
    let mut set: Vec<&AgentCommit> = commits.get(at).into_iter().collect();
    for later in commits.iter().skip(at.saturating_add(1)) {
        if later.reverted_by.is_some() {
            continue;
        }
        let builds = set
            .iter()
            .any(|c| c.dependents.contains(&later.sha) || c.files.iter().any(|f| later.touches(&f.path)));
        if builds {
            set.push(later);
        }
    }
    set.iter().rev().map(|c| c.sha.clone()).collect()
}

/// A file `sha` changed that a commit building on it changes too, for the confirm's words.
#[must_use]
pub fn shared_file(commits: &[AgentCommit], sha: &str) -> Option<String> {
    let set = revert_set(commits, sha);
    let this = commits.iter().find(|c| c.sha == sha)?;
    let later: Vec<&AgentCommit> = commits
        .iter()
        .filter(|c| c.sha != sha && set.contains(&c.sha))
        .collect();
    this.files
        .iter()
        .find(|f| later.iter().any(|c| c.touches(&f.path)))
        .map(|f| f.path.clone())
}

/// A revert the app was asked for: [`resolve`](Self::resolve) it with the revert's sha, or
/// [`fail`](Self::fail) it with what went wrong and how to fix it. An answer for a revert that is no longer the
/// current one (the element went away, its commits left the data, or it was answered already) is dropped.
#[derive(Clone, Debug)]
pub struct AgentRevertJob {
    shas: Vec<String>,
    id: u64,
    current: Signal<u64>,
    done: Signal<BTreeMap<String, String>>,
    pending: Signal<Option<u64>>,
    failure: Signal<Option<(String, String)>>,
    said: Signal<String>,
    data: Computed<AgentCommitsProps>,
}

impl AgentRevertJob {
    /// The shas to revert, newest first.
    #[must_use]
    pub fn shas(&self) -> &[String] {
        &self.shas
    }

    fn live(&self) -> bool {
        self.current.is_alive()
            && self.current.get_untracked() == self.id
            && self.pending.get_untracked() == Some(self.id)
    }

    /// The revert landed as `revert_sha`.
    pub fn resolve(&self, revert_sha: impl Into<String>) {
        if !self.live() {
            return;
        }
        let by = revert_sha.into();
        let mut done = self.done.get_untracked();
        // A commit that left the data while the revert ran is not remembered.
        for s in &self.shas {
            if self.data.with_untracked(|p| p.commits.iter().any(|k| k.sha == *s)) {
                done.insert(s.clone(), by.clone());
            }
        }
        self.done.set(done);
        self.pending.set(None);
        let n = self.shas.len();
        self.said.set(if n == 1 {
            format!("Reverted in {}", short_sha(&by))
        } else {
            format!("Reverted {n} commits in {}", short_sha(&by))
        });
    }

    /// The revert failed: `how_to_fix` shows under the commit it was asked for.
    pub fn fail(&self, how_to_fix: impl Into<String>) {
        if !self.live() {
            return;
        }
        self.pending.set(None);
        let at = self.shas.last().cloned().unwrap_or_default();
        self.failure.set(Some((at, how_to_fix.into())));
        self.said.set("Revert failed".to_owned());
    }
}

/// Agent commits being built.
#[must_use]
pub struct AgentCommits {
    props: Value<AgentCommitsProps>,
    on_revert: Option<Callback<AgentRevertJob>>,
}

/// The commits in `props` (a value, or a closure that reads the session).
pub fn agent_commits<M>(props: impl IntoValue<AgentCommitsProps, M>) -> AgentCommits {
    AgentCommits {
        props: props.into_value(),
        on_revert: None,
    }
}

impl AgentCommits {
    /// Shows Revert on each commit; hears the shas to revert, newest first, as a job to answer.
    pub fn on_revert(mut self, f: impl Fn(AgentRevertJob) + 'static) -> Self {
        self.on_revert = Some(Callback::new(f));
        self
    }
}

/// The element's state, shared by its parts. `Copy`.
#[derive(Clone, Copy)]
struct Session {
    c: ChatcnHandle,
    data: Computed<AgentCommitsProps>,
    /// The commits with the reverts this element saw land, oldest first.
    commits: Computed<Vec<AgentCommit>>,
    expanded: Signal<BTreeSet<String>>,
    /// The commit whose Revert is pointed at or focused.
    pointing: Signal<Option<String>>,
    /// The commit whose confirm is open.
    confirm: Signal<Option<String>>,
    /// The commits the pointed one would take with it.
    lit: Computed<BTreeSet<String>>,
    current: Signal<u64>,
    pending: Signal<Option<u64>>,
    pending_shas: Signal<BTreeSet<String>>,
    done: Signal<BTreeMap<String, String>>,
    failure: Signal<Option<(String, String)>>,
    said: Signal<String>,
    can_revert: bool,
}

impl Session {
    fn ask(self, shas: Vec<String>, on_revert: Option<&Callback<AgentRevertJob>>) {
        let Some(f) = on_revert else { return };
        if shas.is_empty() || self.pending.get_untracked().is_some() {
            return;
        }
        let id = self.current.get_untracked().saturating_add(1);
        self.current.set(id);
        self.pending.set(Some(id));
        self.pending_shas.set(shas.iter().cloned().collect());
        self.failure.set(None);
        self.confirm.set(None);
        self.pointing.set(None);
        let _ = f.call(AgentRevertJob {
            shas,
            id,
            current: self.current,
            done: self.done,
            pending: self.pending,
            failure: self.failure,
            said: self.said,
            data: self.data,
        });
    }

    fn reverting(self, sha: &str) -> bool {
        self.pending.get().is_some() && self.pending_shas.with(|s| s.contains(sha))
    }
}

impl IntoElement for AgentCommits {
    fn into_element(self) -> Element {
        let Self { props, on_revert } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let done = Signal::new(BTreeMap::<String, String>::new());
            let commits = Computed::new(move || {
                let landed = done.get();
                data.with(|p| {
                    p.commits
                        .iter()
                        .map(|k| {
                            let mut k = k.clone();
                            if k.reverted_by.is_none() {
                                k.reverted_by = landed.get(&k.sha).cloned();
                            }
                            k
                        })
                        .collect::<Vec<_>>()
                })
            });
            let pointing = Signal::new(None::<String>);
            let lit = Computed::new(move || {
                pointing
                    .get()
                    .map(|sha| commits.with(|all| revert_set(all, &sha)).into_iter().collect())
                    .unwrap_or_default()
            });
            let expanded = Signal::new(data.with_untracked(|p| p.default_expanded.iter().cloned().collect()));
            let s = Session {
                c,
                data,
                commits,
                expanded,
                pointing,
                confirm: Signal::new(None),
                lit,
                current: Signal::new(0),
                pending: Signal::new(None),
                pending_shas: Signal::new(BTreeSet::new()),
                done,
                failure: Signal::new(None),
                said: Signal::new(String::new()),
                can_revert: on_revert.is_some(),
            };
            // What the element remembers by sha goes when the sha leaves the data.
            let _prune = gui::watch(
                move || data.with(|p| p.commits.iter().map(|k| k.sha.clone()).collect::<BTreeSet<_>>()),
                move |shas, _| {
                    let keep = |m: &BTreeMap<String, String>| m.keys().all(|k| shas.contains(k));
                    if !s.done.with_untracked(keep) {
                        s.done.set(
                            s.done
                                .get_untracked()
                                .into_iter()
                                .filter(|(k, _)| shas.contains(k))
                                .collect(),
                        );
                    }
                    if !s.expanded.with_untracked(|e| e.iter().all(|k| shas.contains(k))) {
                        s.expanded
                            .set(s.expanded.get_untracked().intersection(shas).cloned().collect());
                    }
                    let gone = |o: &Option<String>| o.as_ref().is_some_and(|k| !shas.contains(k));
                    if s.confirm.with_untracked(gone) {
                        s.confirm.set(None);
                    }
                    if s.pointing.with_untracked(gone) {
                        s.pointing.set(None);
                    }
                    if s.failure
                        .with_untracked(|f| f.as_ref().is_some_and(|(k, _)| !shas.contains(k)))
                    {
                        s.failure.set(None);
                    }
                    // A revert whose commits all left the data is over: its answer, when it comes, is dropped.
                    if s.pending.get_untracked().is_some()
                        && s.pending_shas.with_untracked(|p| p.iter().all(|k| !shas.contains(k)))
                    {
                        s.current.set(s.current.get_untracked().saturating_add(1));
                        s.pending.set(None);
                    }
                },
            );
            let status = move || data.with(|p| p.status);
            let empty = move || status() == AgentCommitsStatus::Idle && commits.with(Vec::is_empty);
            card(c, "agent-commits")
                .role(Role::Region)
                .aria_label(move || Some(data.with(|p| p.title.clone())))
                .width(Length::Fraction(1.0))
                .child(announcer("agent-commits-status", move || s.said.get()))
                .child(header(s))
                .child(show(
                    move || status() == AgentCommitsStatus::Loading,
                    move || {
                        (0..3_usize).fold(
                            div()
                                .named("agent-commits-skeleton")
                                .aria_hidden(true)
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(18.0)
                                .padding_x(16.0)
                                .padding_y(18.0),
                            move |col, i| {
                                let w = [350.0, 250.0, 300.0].get(i).copied().unwrap_or(250.0);
                                col.child(
                                    div()
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .gap(12.0)
                                        .child(div().size(6.0).radius(999.0).background(move || c.get().fill))
                                        .child(bar(c, w)),
                                )
                            },
                        )
                    },
                ))
                .child(show(empty, move || {
                    text("No commits yet. Each step the agent finishes lands here as a commit you can revert.")
                        .named("agent-commits-empty")
                        .text_size(13.0)
                        .line_height(LineHeight::Px(20.0))
                        .text_color(move || c.get().fg_muted)
                        .padding_x(16.0)
                        .padding_y(28.0)
                }))
                .child(show(
                    move || status() != AgentCommitsStatus::Loading && !empty(),
                    move || {
                        let on_revert = on_revert.clone();
                        div()
                            .named("agent-commits-list")
                            .role(Role::List)
                            .aria_label("Commits, newest first")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .padding_y(6.0)
                            .child(show(
                                move || status() == AgentCommitsStatus::Committing,
                                move || committing_row(s),
                            ))
                            .child(each(
                                move || commits.with(|all| all.iter().rev().cloned().collect::<Vec<_>>()),
                                |k: &AgentCommit| k.sha.clone(),
                                move |row| commit_row(s, row, on_revert.clone()),
                            ))
                    },
                ))
        })
        .into_element()
    }
}

/// `n` with the word for one or many: `1 file`, `3 files`.
pub(crate) fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

/// The title, the branch and its base, and the session's totals (a polite live region).
fn header(s: Session) -> Div {
    let Session { c, data, commits, .. } = s;
    let totals = Computed::new(move || {
        let all = commits.get();
        data.with(|p| AgentCommitsProps::new(all).status(p.status).totals())
    });
    let loading = move || data.with(|p| p.status == AgentCommitsStatus::Loading);
    div()
        .named("agent-commits-header")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .padding_x(16.0)
        .padding_top(14.0)
        .padding_bottom(12.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(12.0)
                .min_width(0.0)
                .child(
                    text_bound(move || data.with(|p| p.title.clone()))
                        .named("agent-commits-title")
                        .role(Role::Heading)
                        .aria_level(3_usize)
                        .text_size(14.0)
                        .font_weight(600)
                        .nowrap(true)
                        .truncate(true)
                        .min_width(0.0),
                )
                .child(show(
                    move || data.with(|p| p.branch.is_some()),
                    move || {
                        div()
                            .named("agent-commits-branch")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .min_width(0.0)
                            .font_family(move || c.mono())
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle)
                            .child(icon(Icon::GitBranch).size(12.0).aria_hidden(true))
                            .child(
                                text_bound(move || data.with(|p| p.branch.clone().unwrap_or_default()))
                                    .text_color(move || c.get().fg_muted)
                                    .nowrap(true)
                                    .truncate(true)
                                    .min_width(0.0),
                            )
                            .child(show(
                                move || data.with(|p| p.base.is_some()),
                                move || {
                                    text_bound(move || {
                                        format!("from {}", data.with(|p| p.base.clone().unwrap_or_default()))
                                    })
                                    .named("agent-commits-base")
                                    .aria_label(move || {
                                        Some(format!(
                                            "branched from {}",
                                            data.with(|p| p.base.clone().unwrap_or_default())
                                        ))
                                    })
                                    .nowrap(true)
                                    .flex_shrink(0.0)
                                },
                            ))
                    },
                )),
        )
        .child(show(loading, move || {
            div().aria_hidden(true).padding_y(3.0).child(bar(c, 190.0))
        }))
        .child(show(
            move || !loading() && totals.with(|t| t.0.saturating_add(t.4) > 0),
            move || {
                let num = move |f: fn(&(usize, usize, usize, usize, usize)) -> usize, one: &'static str, many| {
                    div()
                        .display(Display::Flex)
                        .gap(4.0)
                        .child(
                            text_bound(move || totals.with(f).to_string())
                                .font_weight(500)
                                .text_color(move || c.get().fg),
                        )
                        .child(text_bound(move || {
                            if totals.with(f) == 1 { one } else { many }.to_owned()
                        }))
                };
                div()
                    .named("agent-commits-totals")
                    .role(Role::Status)
                    .aria_live(gui::Live::Polite)
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .align_items(Align::Center)
                    .column_gap(12.0)
                    .row_gap(4.0)
                    .text_size(13.0)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_muted)
                    .child(num(|t| t.0, "commit", "commits"))
                    .child(num(|t| t.1, "file", "files"))
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .child(counts(c, move || totals.with(|t| (t.2, t.3))).text_size(13.0))
                            .child(cells(c, move || totals.with(|t| (t.2, t.3)))),
                    )
                    .child(show(
                        move || totals.with(|t| t.4 > 0),
                        move || {
                            text_bound(move || format!("{} reverted", totals.with(|t| t.4)))
                                .named("agent-commits-reverted")
                                .text_color(move || c.get().fg_subtle)
                        },
                    ))
            },
        ))
}

/// The rail through a row: a line above the dot unless it is the top row, one below unless it is the last.
fn rail(s: Session, above: impl Fn() -> bool + 'static, below: impl Fn() -> bool + 'static) -> [Div; 2] {
    let c = s.c;
    let seg = || {
        div()
            .aria_hidden(true)
            .position(Position::Absolute)
            .left(23.0)
            .width(1.0)
    };
    [
        seg()
            .top(0.0)
            .height(20.0)
            .background(move || above().then(|| c.get().border_strong)),
        seg()
            .top(20.0)
            .bottom(0.0)
            .background(move || below().then(|| c.get().border_strong)),
    ]
}

/// The agent is writing: a spinning dot and a shimmering line, above the newest commit.
fn committing_row(s: Session) -> Div {
    let c = s.c;
    let [up, down] = rail(s, || false, move || !s.commits.with(Vec::is_empty));
    div()
        .named("agent-commits-committing")
        .role(Role::ListItem)
        .position(Position::Relative)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .min_height(40.0)
        .padding_left(16.0)
        .padding_right(8.0)
        .child(up)
        .child(down)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .width(16.0)
                .height(24.0)
                .flex_shrink(0.0)
                .background(move || c.get().card)
                .text_color(move || c.get().fg_muted)
                .aria_hidden(true)
                .child(shadcn::spinner().size(12.0)),
        )
        .child(
            text("Writing the next commit")
                .text_size(14.0)
                .font_weight(500)
                .text_color(move || c.get().fg_subtle)
                .shimmer(motion::shimmer()),
        )
}

/// A commit: its dot on the rail, the subject button with the meta line, Revert, then its confirm, its
/// failure and its files.
fn commit_row(s: Session, row: Row<AgentCommit, String>, on_revert: Option<Callback<AgentRevertJob>>) -> Div {
    let c = s.c;
    let sha = row.key();
    let item = move |f: fn(&AgentCommit) -> String| move || row.with_item(f);
    let reverted = move || row.with_item(|k| k.reverted_by.is_some());
    let sha_l = sha.clone();
    let lit = move || s.lit.with(|l| l.contains(&sha_l));
    let sha_o = sha.clone();
    let open = Computed::new(move || s.expanded.with(|e| e.contains(&sha_o)));
    let sha_t = sha.clone();
    let toggle = move || {
        let mut e = s.expanded.get_untracked();
        if !e.remove(&sha_t) {
            e.insert(sha_t.clone());
        }
        s.expanded.set(e);
    };
    let toggle_key = toggle.clone();
    let sha_p = sha.clone();
    let place = move || {
        s.commits.with(|all| {
            (
                all.last().is_some_and(|k| k.sha == sha_p),
                all.first().is_some_and(|k| k.sha == sha_p),
            )
        })
    };
    let place_b = place.clone();
    let committing = move || s.data.with(|p| p.status == AgentCommitsStatus::Committing);
    let [up, down] = rail(s, move || !place().0 || committing(), move || !place_b().1);
    let revert_focus = FocusHandle::new();
    let sha_r = sha.clone();
    let reverting = move || s.reverting(&sha_r);
    let reverting_b = reverting.clone();
    let sha_c = sha.clone();
    let confirming = move || s.confirm.with(|o| o.as_deref() == Some(sha_c.as_str()));
    let sha_f = sha.clone();
    let failed = move || s.failure.with(|f| f.as_ref().is_some_and(|(k, _)| *k == sha_f));
    let has_revert = s.can_revert;
    div()
        .named("agent-commit")
        .role(Role::ListItem)
        .position(Position::Relative)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(up)
        .child(down)
        .child(
            div()
                .named("agent-commit-row")
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(12.0)
                .min_height(48.0)
                .padding_y(8.0)
                .padding_left(16.0)
                .padding_right(8.0)
                .background({
                    let lit = lit.clone();
                    move || lit().then(|| c.get().status.red.bg)
                })
                .transition(Properties::COLORS)
                .duration_ms(motion::FAST * 1000.0)
                .ease(motion::EASE_OUT)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .width(16.0)
                        .height(24.0)
                        .flex_shrink(0.0)
                        .aria_hidden(true)
                        .child(
                            div()
                                .named("agent-commit-dot")
                                .size(10.0)
                                .radius(999.0)
                                .border(1.5)
                                .border_color({
                                    let lit = lit.clone();
                                    move || {
                                        let t = c.get();
                                        if lit() {
                                            t.status.red.fg
                                        } else if reverted() {
                                            t.fg_subtle
                                        } else {
                                            t.fg_muted
                                        }
                                    }
                                })
                                .background(move || {
                                    let t = c.get();
                                    if lit() { t.status.red.bg } else { t.card }
                                })
                                .transition(Properties::COLORS)
                                .duration_ms(motion::FAST * 1000.0)
                                .ease(motion::EASE_OUT),
                        ),
                )
                .child(subject_button(s, row, open, toggle, toggle_key))
                .child(show(move || has_revert && !reverted() && !reverting(), {
                    let sha = sha.clone();
                    move || revert_button(s, row, sha.clone(), revert_focus)
                }))
                .child(show(
                    move || has_revert && reverting_b(),
                    move || {
                        div()
                            .named("agent-commit-reverting")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .height(24.0)
                            .padding_x(8.0)
                            .flex_shrink(0.0)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                            .child(shadcn::spinner().size(12.0).aria_hidden(true))
                            .child(text("Reverting"))
                    },
                )),
        )
        .child(show(confirming, move || {
            confirm(s, sha.clone(), revert_focus, on_revert.clone())
        }))
        .child(show(failed, move || {
            div()
                .named("agent-commit-error")
                .role(Role::Alert)
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(8.0)
                .margin_left(44.0)
                .margin_right(16.0)
                .margin_bottom(8.0)
                .padding(10.0)
                .radius(move || c.get().radius.md)
                .border(1.0)
                .border_color(move || c.get().status.red.border)
                .background(move || c.get().status.red.bg)
                .text_size(13.0)
                .line_height(LineHeight::Px(20.0))
                .animation(motion::fade_in(motion::POPOVER))
                .child(
                    icon(Icon::CircleAlert)
                        .size(14.0)
                        .aria_hidden(true)
                        .text_color(move || c.get().status.red.fg)
                        .margin_top(3.0),
                )
                .child(
                    text_bound(move || {
                        s.failure
                            .with(|f| f.as_ref().map(|(_, m)| m.clone()).unwrap_or_default())
                    })
                    .flex_grow(1.0)
                    .min_width(0.0),
                )
        }))
        .child(show(
            move || open.get(),
            move || files_list(s, row, item(|k| k.sha.clone())),
        ))
}

/// The subject and the meta line: a button that shows or hides the files.
fn subject_button(
    s: Session,
    row: Row<AgentCommit, String>,
    open: Computed<bool>,
    toggle: impl Fn() + 'static,
    toggle_key: impl Fn() + 'static,
) -> Div {
    let c = s.c;
    let reverted = move || row.with_item(|k| k.reverted_by.is_some());
    let i = gui::Interaction::new();
    div()
        .named("agent-commit-subject")
        .role(Role::Button)
        .interaction(i)
        .focusable()
        .aria_expanded(move || Some(open.get()))
        .aria_label(move || {
            Some(row.with_item(|k| {
                let (a, d) = k.stats();
                let mut words = format!(
                    "{}, {}, {}, {a} added, {d} removed",
                    k.subject(),
                    k.short(),
                    plural(k.files.len(), "file", "files")
                );
                if let Some(by) = &k.reverted_by {
                    words.push_str(&format!(", reverted in {}", short_sha(by)));
                }
                words
            }))
        })
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Start)
        .gap(2.0)
        .flex_grow(1.0)
        .min_width(0.0)
        .padding_y(4.0)
        .margin_y(-4.0)
        .radius(move || c.get().radius.sm)
        .cursor(Cursor::Pointer)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| toggle())
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                toggle_key();
                return true;
            }
            false
        })
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .width(Length::Fraction(1.0))
                .min_width(0.0)
                .child(
                    text_bound(move || row.with_item(AgentCommit::subject))
                        .named("agent-commit-title")
                        .aria_hidden(true)
                        .text_size(14.0)
                        .font_weight(500)
                        .nowrap(true)
                        .truncate(true)
                        .min_width(0.0)
                        .line_through(reverted)
                        .text_color(move || if reverted() { c.get().fg_subtle } else { c.get().fg }),
                )
                .child(
                    div()
                        .opacity(move || {
                            if open.get() || i.hovered() || i.focused() {
                                1.0
                            } else {
                                0.0
                            }
                        })
                        .child(chevron(c, move || open.get())),
                ),
        )
        .child(
            div()
                .aria_hidden(true)
                .display(Display::Flex)
                .flex_wrap(true)
                .align_items(Align::Center)
                .column_gap(8.0)
                .row_gap(2.0)
                .text_size(12.0)
                .tabular_nums(true)
                .text_color(move || c.get().fg_subtle)
                .child(
                    text_bound(move || row.with_item(AgentCommit::short))
                        .named("agent-commit-sha")
                        .font_family(move || c.mono())
                        .text_color(move || c.get().fg_muted),
                )
                .child(show(
                    move || row.with_item(|k| k.time.is_some()),
                    move || text_bound(move || row.with_item(|k| k.time.clone().unwrap_or_default())),
                ))
                .child(text_bound(move || {
                    row.with_item(|k| plural(k.files.len(), "file", "files"))
                }))
                .child(
                    counts(c, move || row.with_item(AgentCommit::stats))
                        .text_color(move || if reverted() { Some(c.get().fg_subtle) } else { None }),
                )
                .child(show(reverted, move || {
                    text_bound(move || {
                        format!(
                            "Reverted in {}",
                            row.with_item(|k| k.reverted_by.as_deref().map(short_sha).unwrap_or_default())
                        )
                    })
                    .named("agent-commit-reverted")
                })),
        )
}

/// Revert: pointing at it or focusing it lights what it would take along; pressing it opens the confirm.
fn revert_button(s: Session, row: Row<AgentCommit, String>, sha: String, focus: FocusHandle) -> Div {
    let c = s.c;
    let b = button(ButtonVariant::Ghost, ButtonSize::Xs);
    let i = b.interaction();
    let sha_w = sha.clone();
    let _w = gui::watch(
        move || i.hovered() || i.focused(),
        move |on, _| {
            if *on {
                s.pointing.set(Some(sha_w.clone()));
            } else if s.pointing.with_untracked(|p| p.as_deref() == Some(sha_w.as_str()))
                && s.confirm.get_untracked().is_none()
            {
                s.pointing.set(None);
            }
        },
    );
    b.named("agent-commit-revert")
        .into_div()
        .track_focus(focus)
        .flex_shrink(0.0)
        .margin_top(1.0)
        .hit_slop(6.0)
        .text_color(move || c.get().fg_muted)
        .aria_label(move || Some(format!("Revert {}", row.with_item(AgentCommit::subject))))
        .unavailable(move || s.pending.get().is_some())
        .on_click(move |_| {
            if s.pending.get_untracked().is_none() {
                s.pointing.set(Some(sha.clone()));
                s.confirm.set(Some(sha.clone()));
            }
        })
        .child(icon(glyphs::undo()).size(14.0))
        .child(text("Revert"))
}

/// The confirm: an alert dialog naming what else would go, focused on its first action.
fn confirm(s: Session, sha: String, back: FocusHandle, on_revert: Option<Callback<AgentRevertJob>>) -> Div {
    let c = s.c;
    let first = FocusHandle::new();
    gui::on_mounted(move || first.focus());
    let sha_s = sha.clone();
    let set = Computed::new(move || s.commits.with(|all| revert_set(all, &sha_s)));
    let others = move || set.with(Vec::len).saturating_sub(1);
    let sha_w = sha.clone();
    let words = move || {
        let n = others();
        if n == 0 {
            return format!(
                "Revert {}? A new commit undoes its changes; the history stays.",
                short_sha(&sha_w)
            );
        }
        let file = s.commits.with(|all| shared_file(all, &sha_w)).unwrap_or_default();
        let later = plural(n, "later commit builds", "later commits build");
        if file.is_empty() {
            format!("{later} on this one. Revert them too, newest first, or only this one.")
        } else {
            format!("{later} on this one through {file}. Revert them too, newest first, or only this one.")
        }
    };
    let close = move || {
        s.confirm.set(None);
        s.pointing.set(None);
        back.focus();
    };
    let close_key = close;
    let (all_cb, one_cb) = (on_revert.clone(), on_revert);
    let sha_one = sha;
    div()
        .named("agent-commit-confirm")
        .role(Role::AlertDialog)
        .aria_label(move || {
            Some(if others() == 0 {
                "Revert commit".to_owned()
            } else {
                "Revert dependent commits".to_owned()
            })
        })
        .aria_description(words.clone())
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .margin_left(44.0)
        .margin_right(16.0)
        .margin_bottom(8.0)
        .padding(12.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().inset)
        .animation(motion::fade_in(motion::POPOVER))
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Escape) {
                close_key();
                return true;
            }
            false
        })
        .child(
            text_bound(words)
                .named("agent-commit-confirm-text")
                .aria_hidden(true)
                .text_size(13.0)
                .line_height(LineHeight::Px(20.0)),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_wrap(true)
                .gap(6.0)
                .child(
                    solid("agent-commit-confirm-all")
                        .track_focus(first)
                        .child(text_bound(move || {
                            let n = others();
                            if n == 0 {
                                "Revert".to_owned()
                            } else {
                                format!("Revert all {}", n.saturating_add(1))
                            }
                        }))
                        .on_click(move |_| s.ask(set.get_untracked(), all_cb.as_ref())),
                )
                .child(show(
                    move || others() > 0,
                    move || {
                        let (one_cb, sha) = (one_cb.clone(), sha_one.clone());
                        outline("agent-commit-confirm-one")
                            .child("Only this one")
                            .on_click(move |_| s.ask(vec![sha.clone()], one_cb.as_ref()))
                    },
                ))
                .child(
                    ghost("agent-commit-confirm-cancel")
                        .child("Cancel")
                        .on_click(move |_| close()),
                ),
        )
}

/// The files, each with its status letter, path and counts, then the full sha to copy.
fn files_list(s: Session, row: Row<AgentCommit, String>, full: impl Fn() -> String + Clone + 'static) -> Div {
    let c = s.c;
    let copier = use_copy();
    let full_t = full.clone();
    div()
        .named("agent-commit-files")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .padding_left(44.0)
        .padding_right(16.0)
        .padding_bottom(8.0)
        .animation(motion::fade_in(motion::POPOVER))
        .child(
            div()
                .role(Role::List)
                .aria_label("Files")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(each(
                    move || row.with_item(|k| k.files.clone()),
                    |f: &ChangedFile| f.path.clone(),
                    move |f| {
                        div()
                            .named("agent-commit-file")
                            .role(Role::ListItem)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(10.0)
                            .height(28.0)
                            .min_width(0.0)
                            .child(status_letter(c, move || f.with_item(|x| x.status)))
                            .child(
                                path_text(
                                    c,
                                    move || f.with_item(|x| x.path.clone()),
                                    move || f.with_item(|x| x.status == FileStatus::Deleted),
                                )
                                .text_size(13.0)
                                .flex_grow(1.0),
                            )
                            .child(counts(c, move || f.with_item(|x| (x.additions, x.deletions))))
                    },
                )),
        )
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .height(28.0)
                .child(copy_button(
                    c,
                    "agent-commit-copy",
                    copier,
                    || "Copy full sha".to_owned(),
                    full,
                ))
                .child(
                    text_bound(full_t)
                        .named("agent-commit-full-sha")
                        .font_family(move || c.mono())
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Vec<AgentCommit> {
        let f = |p: &str| ChangedFile::new(p, FileStatus::Modified, 1, 1);
        vec![
            AgentCommit::new("aaaaaaa1", "Add money helpers").files(vec![f("src/lib/money.ts")]),
            AgentCommit::new("bbbbbbb2", "Store cents").files(vec![f("src/billing/invoice.ts"), f("src/lib/money.ts")]),
            AgentCommit::new("ccccccc3", "Fix rounding").files(vec![f("src/billing/tax.ts")]),
            AgentCommit::new("ddddddd4", "Snapshots").files(vec![f("src/billing/invoice.ts")]),
            AgentCommit::new("eeeeeee5", "Docs")
                .files(vec![f("README.md")])
                .reverted_by(Some("fffffff6".to_owned())),
        ]
    }

    #[test]
    fn a_revert_takes_every_later_commit_that_builds_on_it_newest_first() {
        let all = session();
        assert_eq!(revert_set(&all, "aaaaaaa1"), ["ddddddd4", "bbbbbbb2", "aaaaaaa1"]);
        assert_eq!(revert_set(&all, "ccccccc3"), ["ccccccc3"]);
        assert_eq!(shared_file(&all, "aaaaaaa1").as_deref(), Some("src/lib/money.ts"));
        assert!(revert_set(&all, "nope").is_empty());
        let named = vec![
            AgentCommit::new("x1", "One").dependents(vec!["x2".to_owned()]),
            AgentCommit::new("x2", "Two"),
        ];
        assert_eq!(revert_set(&named, "x1"), ["x2", "x1"]);
    }

    #[test]
    fn totals_leave_reverted_commits_out() {
        let p = AgentCommitsProps::new(session());
        assert_eq!(p.totals(), (4, 3, 5, 5, 1));
    }
}
