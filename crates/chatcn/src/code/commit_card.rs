//! Commit card: a commit or pull request the agent made. While drafting, the message streams in behind a caret;
//! then the short sha (copied in full), the branch, the files changed, the link and the push land in place. The
//! header keeps its height, so the sha arriving moves nothing.
//!
//! The state label is a polite live region (Committed, Pushed to origin), never the message as it streams. A
//! failure pairs the red cross with words and the git error. The state glyph swaps with the 150 ms crossfade;
//! the message appends with no per-word effect.

use std::rc::Rc;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, Role, Signal, div, icon, text, text_bound};
use shadcn::ShimmerExt;

use crate::code::glyphs;
use crate::code::parts::{
    ChangedFile, FileStatus, announcer, card, copy_button, counts, ghost, outline, path_text, short_sha, solid,
    status_letter,
};
use crate::hooks::use_copy;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where the commit is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CommitCardState {
    /// The message is being written.
    Drafting,
    /// Committed; Push shows when it can.
    #[default]
    Created,
    /// Pushing to the remote.
    Pushing,
    /// Pushed, or the pull request opened.
    Pushed,
    /// The push failed.
    Failed,
}

/// A commit or a pull request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CommitKind {
    /// A commit.
    #[default]
    Commit,
    /// A pull request: head into base.
    PullRequest,
}

/// What a commit card shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CommitCardProps {
    /// Where it is.
    pub state: CommitCardState,
    /// Commit or pull request.
    pub kind: CommitKind,
    /// The subject, a blank line, the body.
    pub message: String,
    /// The full sha; seven characters show.
    pub sha: Option<String>,
    /// The branch (the head of a pull request).
    pub branch: Option<String>,
    /// The base of a pull request.
    pub base_branch: Option<String>,
    /// The remote. `origin` by default.
    pub remote: String,
    /// The pull request's number.
    pub number: Option<u64>,
    /// The files changed.
    pub files: Vec<ChangedFile>,
    /// Files shown before Show more. 4 by default.
    pub max_files: usize,
    /// Where the link goes.
    pub href: Option<String>,
    /// The link's words; View commit or View pull request by default.
    pub link_label: Option<String>,
    /// What failed and how to fix it.
    pub error_text: Option<String>,
}

impl Default for CommitCardProps {
    fn default() -> Self {
        Self {
            state: CommitCardState::Created,
            kind: CommitKind::Commit,
            message: String::new(),
            sha: None,
            branch: None,
            base_branch: None,
            remote: "origin".to_owned(),
            number: None,
            files: Vec::new(),
            max_files: 4,
            href: None,
            link_label: None,
            error_text: None,
        }
    }
}

impl CommitCardProps {
    setters!(
        state: CommitCardState,
        kind: CommitKind,
        message: String,
        sha: Option<String>,
        branch: Option<String>,
        base_branch: Option<String>,
        remote: String,
        number: Option<u64>,
        files: Vec<ChangedFile>,
        max_files: usize,
        href: Option<String>,
        link_label: Option<String>,
        error_text: Option<String>,
    );

    /// A card in `state` with `message`.
    #[must_use]
    pub fn new(state: CommitCardState, message: impl Into<String>) -> Self {
        Self {
            state,
            message: message.into(),
            ..Self::default()
        }
    }

    /// The subject: the message's first line.
    #[must_use]
    pub fn subject(&self) -> String {
        self.message.lines().next().unwrap_or_default().to_owned()
    }

    /// The body: what follows the subject, the blank line after it dropped.
    #[must_use]
    pub fn body(&self) -> String {
        let mut lines = self.message.lines().skip(1).skip_while(|l| l.trim().is_empty());
        let mut out = lines.next().map(str::to_owned).unwrap_or_default();
        for l in lines {
            out.push('\n');
            out.push_str(l);
        }
        out.trim_end().to_owned()
    }

    /// The state in words, as the live region says it.
    #[must_use]
    pub fn label(&self) -> String {
        let pr = self.kind == CommitKind::PullRequest;
        match self.state {
            CommitCardState::Drafting if pr => "Drafting pull request".to_owned(),
            CommitCardState::Drafting => "Drafting commit message".to_owned(),
            CommitCardState::Created if pr => "Pull request ready".to_owned(),
            CommitCardState::Created => "Committed".to_owned(),
            CommitCardState::Pushing => format!("Pushing to {}", self.remote),
            CommitCardState::Pushed if pr => "Pull request opened".to_owned(),
            CommitCardState::Pushed => format!("Pushed to {}", self.remote),
            CommitCardState::Failed => "Push failed".to_owned(),
        }
    }
}

/// A commit card being built.
#[must_use]
pub struct CommitCard {
    props: Value<CommitCardProps>,
    on_push: Option<Callback<()>>,
    on_retry: Option<Callback<()>>,
    on_open_link: Option<Callback<String>>,
    actions: Option<Rc<dyn Fn() -> Element>>,
}

/// A commit card showing `props` (a value, or a closure that reads the stream).
pub fn commit_card<M>(props: impl IntoValue<CommitCardProps, M>) -> CommitCard {
    CommitCard {
        props: props.into_value(),
        on_push: None,
        on_retry: None,
        on_open_link: None,
        actions: None,
    }
}

impl CommitCard {
    /// Shows Push once created.
    pub fn on_push(mut self, f: impl Fn() + 'static) -> Self {
        self.on_push = Some(Callback::new(move |()| f()));
        self
    }

    /// Shows Retry once failed.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Hears the link pressed, with its `href`.
    pub fn on_open_link(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_link = Some(Callback::new(f));
        self
    }

    /// Extra footer controls.
    pub fn actions<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || f().into_element()));
        self
    }
}

/// The glyph a state shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Glyph {
    Spinner,
    Commit,
    PullRequest,
    Done,
    Failed,
}

impl IntoElement for CommitCard {
    fn into_element(self) -> Element {
        let Self {
            props,
            on_push,
            on_retry,
            on_open_link,
            actions,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let state = Computed::new(move || data.with(|p| p.state));
            let copier = use_copy();
            let all_files = Signal::new(false);
            let glyph = move || match (state.get(), data.with(|p| p.kind)) {
                (CommitCardState::Drafting | CommitCardState::Pushing, _) => Glyph::Spinner,
                (CommitCardState::Failed, _) => Glyph::Failed,
                (CommitCardState::Pushed, CommitKind::Commit) => Glyph::Done,
                (_, CommitKind::PullRequest) => Glyph::PullRequest,
                (_, CommitKind::Commit) => Glyph::Commit,
            };
            let failed = move || state.get() == CommitCardState::Failed;
            let shown_files = move || {
                let (n, max) = data.with(|p| (p.files.len(), p.max_files));
                if all_files.get() { n } else { n.min(max) }
            };
            let (push, retry, link) = (on_push.clone(), on_retry.clone(), on_open_link.clone());
            card(c, "commit-card")
                .padding(14.0)
                .gap(10.0)
                .child(announcer("commit-card-status", move || {
                    data.with(CommitCardProps::label)
                }))
                .child(
                    div()
                        .named("commit-card-header")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .height(24.0)
                        .child(
                            div()
                                .position(Position::Relative)
                                .size(16.0)
                                .flex_shrink(0.0)
                                .aria_hidden(true)
                                .child(dynamic_view(glyph, move |g| state_glyph(c, *g))),
                        )
                        .child(dynamic_view(
                            move || state.get() == CommitCardState::Drafting,
                            move |drafting| {
                                let t = text_bound(move || data.with(CommitCardProps::label))
                                    .named("commit-card-label")
                                    .aria_hidden(true)
                                    .text_size(13.0)
                                    .font_weight(500)
                                    .text_color(move || match state.get() {
                                        CommitCardState::Failed => c.get().status.red.fg,
                                        CommitCardState::Drafting | CommitCardState::Pushing => c.get().fg_muted,
                                        _ => c.get().fg,
                                    });
                                if *drafting { t.shimmer(motion::shimmer()) } else { t }.into_element()
                            },
                        ))
                        .child(div().flex_grow(1.0))
                        .child(show(
                            move || data.with(|p| p.kind == CommitKind::PullRequest && p.number.is_some()),
                            move || {
                                text_bound(move || format!("#{}", data.with(|p| p.number.unwrap_or(0))))
                                    .named("commit-card-number")
                                    .font_family(move || c.mono())
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_muted)
                            },
                        ))
                        .child(show(
                            move || data.with(|p| p.sha.is_some()) && state.get() != CommitCardState::Drafting,
                            move || {
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(2.0)
                                    .animation(motion::fade_in(motion::FAST))
                                    .child(
                                        text_bound(move || {
                                            data.with(|p| short_sha(p.sha.as_deref().unwrap_or_default()))
                                        })
                                        .named("commit-card-sha")
                                        .font_family(move || c.mono())
                                        .text_size(12.0)
                                        .padding_x(6.0)
                                        .padding_y(2.0)
                                        .radius(move || c.get().radius.sm)
                                        .background(move || c.get().fill)
                                        .text_color(move || c.get().fg_muted),
                                    )
                                    .child(copy_button(
                                        c,
                                        "commit-card-copy",
                                        copier,
                                        || "Copy commit sha".to_owned(),
                                        move || data.with_untracked(|p| p.sha.clone().unwrap_or_default()),
                                    ))
                            },
                        )),
                )
                .child(
                    div()
                        .named("commit-card-message")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(6.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(2.0)
                                .child(
                                    text_bound(move || data.with(CommitCardProps::subject))
                                        .named("commit-card-subject")
                                        .text_size(13.0)
                                        .font_weight(600),
                                )
                                .child(show(
                                    move || state.get() == CommitCardState::Drafting,
                                    move || {
                                        div()
                                            .named("commit-card-caret")
                                            .aria_hidden(true)
                                            .width(7.0)
                                            .height(12.0)
                                            .radius(1.0)
                                            .background(move || c.get().fg)
                                            .animation(motion::blink())
                                    },
                                )),
                        )
                        .child(show(
                            move || data.with(|p| !p.body().is_empty()),
                            move || {
                                text_bound(move || data.with(CommitCardProps::body))
                                    .named("commit-card-body")
                                    .text_size(13.0)
                                    .line_height(LineHeight::Px(20.0))
                                    .text_color(move || c.get().fg_muted)
                            },
                        )),
                )
                .child(show(
                    move || data.with(|p| p.branch.is_some()),
                    move || branch_row(c, data),
                ))
                .child(show(
                    move || data.with(|p| !p.files.is_empty()) && state.get() != CommitCardState::Drafting,
                    move || {
                        div()
                            .named("commit-card-files")
                            .role(Role::List)
                            .aria_label("Files changed")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(2.0)
                            .child(gui::component::each(
                                move || (0..shown_files()).collect::<Vec<usize>>(),
                                |i| *i,
                                move |row| {
                                    let at = row.key();
                                    let f = Computed::new(move || {
                                        data.with(|p| p.files.get(at).cloned().unwrap_or_default())
                                    });
                                    file_line(c, f)
                                },
                            ))
                            .child(show(
                                move || data.with(|p| p.files.len()) > shown_files(),
                                move || {
                                    div().child(
                                        ghost("commit-card-more")
                                            .child(text_bound(move || {
                                                let more = data.with(|p| p.files.len()).saturating_sub(shown_files());
                                                format!("Show {more} more")
                                            }))
                                            .on_click(move |_| all_files.set(true)),
                                    )
                                },
                            ))
                    },
                ))
                .child(show(
                    move || failed() && data.with(|p| p.error_text.is_some()),
                    move || {
                        text_bound(move || data.with(|p| p.error_text.clone().unwrap_or_default()))
                            .named("commit-card-error")
                            .role(Role::Alert)
                            .font_family(move || c.mono())
                            .text_size(12.0)
                            .line_height(LineHeight::Px(20.0))
                            .padding(12.0)
                            .radius(move || c.get().radius.md)
                            .background(move || c.get().inset)
                    },
                ))
                .child(footer(c, data, state, push, retry, link, actions.clone()))
        })
        .into_element()
    }
}

fn state_glyph(c: ChatcnHandle, g: Glyph) -> Element {
    let layer = div()
        .position(Position::Absolute)
        .inset(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .icon_size(14.0)
        .animation(motion::swap_in(0.9));
    match g {
        Glyph::Spinner => layer
            .named("commit-card-spinner")
            .text_color(move || c.get().fg_muted)
            .child(shadcn::spinner().size(14.0)),
        Glyph::Commit => layer.child(icon(Icon::GitCommitHorizontal)),
        Glyph::PullRequest => layer.child(icon(glyphs::git_pull_request())),
        Glyph::Done => layer
            .text_color(move || c.get().status.green.fg)
            .child(icon(Icon::CircleCheck)),
        Glyph::Failed => layer
            .named("commit-card-failed")
            .text_color(move || c.get().status.red.fg)
            .child(icon(Icon::CircleX)),
    }
    .into_element()
}

/// The branch (head into base for a pull request) and the files changed with their totals.
fn branch_row(c: ChatcnHandle, data: Computed<CommitCardProps>) -> Div {
    div()
        .named("commit-card-branch")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(icon(Icon::GitBranch).size(12.0).aria_hidden(true))
        .child(
            text_bound(move || data.with(|p| p.branch.clone().unwrap_or_default()))
                .font_family(move || c.mono())
                .nowrap(true)
                .truncate(true)
                .min_width(0.0),
        )
        .child(show(
            move || data.with(|p| p.kind == CommitKind::PullRequest && p.base_branch.is_some()),
            move || {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .child(text("\u{2192}").aria_label("into"))
                    .child(
                        text_bound(move || data.with(|p| p.base_branch.clone().unwrap_or_default()))
                            .named("commit-card-base")
                            .font_family(move || c.mono()),
                    )
            },
        ))
        .child(show(
            move || data.with(|p| !p.files.is_empty()),
            move || {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .padding_left(6.0)
                    .child(text_bound(move || {
                        let n = data.with(|p| p.files.len());
                        if n == 1 {
                            "1 file changed".to_owned()
                        } else {
                            format!("{n} files changed")
                        }
                    }))
                    .child(counts(c, move || {
                        data.with(|p| {
                            p.files.iter().fold((0_usize, 0_usize), |(a, d), f| {
                                (a.saturating_add(f.additions), d.saturating_add(f.deletions))
                            })
                        })
                    }))
            },
        ))
}

fn file_line(c: ChatcnHandle, f: Computed<ChangedFile>) -> Div {
    div()
        .named("commit-card-file")
        .role(Role::ListItem)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .height(20.0)
        .text_size(12.0)
        .child(status_letter(c, move || f.with(|f| f.status)))
        .child(
            path_text(
                c,
                move || f.with(|f| f.path.clone()),
                move || f.with(|f| f.status == FileStatus::Deleted),
            )
            .flex_grow(1.0),
        )
        .child(counts(c, move || f.with(|f| (f.additions, f.deletions))))
}

fn footer(
    c: ChatcnHandle,
    data: Computed<CommitCardProps>,
    state: Computed<CommitCardState>,
    push: Option<Callback<()>>,
    retry: Option<Callback<()>>,
    link: Option<Callback<String>>,
    actions: Option<Rc<dyn Fn() -> Element>>,
) -> Div {
    let has_push = push.is_some();
    let has_retry = retry.is_some();
    let can_push = move || has_push && state.get() == CommitCardState::Created;
    let can_retry = move || has_retry && state.get() == CommitCardState::Failed;
    let has_link = move || data.with(|p| p.href.is_some()) && state.get() != CommitCardState::Drafting;
    let any = {
        let extra = actions.is_some();
        move || can_push() || can_retry() || has_link() || extra
    };
    div().text_color(move || c.get().fg).child(show(any, move || {
        let (push, retry, link) = (push.clone(), retry.clone(), link.clone());
        div()
            .named("commit-card-footer")
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .child(show(has_link, move || {
                let link = link.clone();
                outline("commit-card-link")
                    .child(icon(Icon::ExternalLink).size(12.0))
                    .child(text_bound(move || {
                        data.with(|p| {
                            p.link_label.clone().unwrap_or_else(|| {
                                if p.kind == CommitKind::PullRequest {
                                    "View pull request"
                                } else {
                                    "View commit"
                                }
                                .to_owned()
                            })
                        })
                    }))
                    .on_click(move |_| {
                        let href = data.with_untracked(|p| p.href.clone());
                        if let (Some(f), Some(h)) = (&link, href) {
                            let _ = f.call(h);
                        }
                    })
            }))
            .children(actions.as_ref().map(|f| f()))
            .child(div().flex_grow(1.0))
            .child(show(can_retry, move || {
                let retry = retry.clone();
                outline("commit-card-retry")
                    .child(icon(Icon::RotateCcw).size(12.0))
                    .child("Retry")
                    .on_click(move |_| {
                        if let Some(f) = &retry {
                            let _ = f.call(());
                        }
                    })
            }))
            .child(show(can_push, move || {
                let push = push.clone();
                solid("commit-card-push")
                    .child(icon(Icon::ArrowUp).size(12.0))
                    .child("Push")
                    .on_click(move |_| {
                        if let Some(f) = &push {
                            let _ = f.call(());
                        }
                    })
            }))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_splits_into_subject_and_body() {
        let p = CommitCardProps::new(
            CommitCardState::Created,
            "Add pagination\n\nLoads 20 at a time.\n- one\n",
        );
        assert_eq!(p.subject(), "Add pagination");
        assert_eq!(p.body(), "Loads 20 at a time.\n- one");
        assert_eq!(p.state(CommitCardState::Pushed).label(), "Pushed to origin");
    }
}
