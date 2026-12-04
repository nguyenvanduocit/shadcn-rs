//! Review comment: one finding from a reviewer, anchored to its lines. The lines around the anchor, a bracket in
//! the severity's hue around the anchored range, the rationale, and a suggested fix shown in place as removed and
//! added lines. Apply it, dismiss it with a reason, or discuss it. An applied or dismissed comment folds to its
//! header, with Undo, and opens again on request; an applied one shows the fix as the code now reads.
//!
//! The comment is an article named by its severity and title. The anchored range is heard as commented lines, and
//! each diff line as added or removed. Dismiss is a menu of reasons; the discussion is a polite live region whose
//! reply field (the composer's prompt input) sends on Enter, takes Shift+Enter as a new line, and never sends while
//! an input method composes. The discussion rises 4 px as it fades in over 180 ms (the fade alone under reduced
//! motion); applying swaps the lines in place with no animation.

use gui::component::once::{self, UseModel};
use gui::component::{Row, each, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Animation, Bind, Callback, Computed, Div, Element, Icon, Live, Model, Role, Signal, TextField, div, icon, text,
    text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, MenuItem, ShimmerExt, button};

use crate::agents::DiffKind;
use crate::code::glyphs;
use crate::code::parts::{bar, card, chevron, icon_action, outline, short_sha, solid};
use crate::composer::{PromptEditor, PromptInputProps, PromptInputVariant, prompt_input};
use crate::motion;
use crate::primitives::menu::{menu, menu_content, menu_item, menu_trigger};
use crate::theme::{ChatcnHandle, StatusTone, use_chatcn};

/// How much a finding matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ReviewSeverity {
    /// It breaks something.
    Critical,
    /// It will likely bite.
    #[default]
    Warning,
    /// A better way.
    Suggestion,
    /// Taste.
    Nit,
}

impl ReviewSeverity {
    /// Its word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Critical => "Critical",
            Self::Warning => "Warning",
            Self::Suggestion => "Suggestion",
            Self::Nit => "Nit",
        }
    }

    pub(crate) fn glyph(self) -> Icon {
        match self {
            Self::Critical => Icon::CircleAlert,
            Self::Warning => Icon::TriangleAlert,
            Self::Suggestion => Icon::Sparkles,
            Self::Nit => Icon::Pencil,
        }
    }

    pub(crate) fn tone(self, c: ChatcnHandle) -> StatusTone {
        let t = c.get();
        match self {
            Self::Critical => t.status.red,
            Self::Warning => t.status.amber,
            Self::Suggestion => t.status.blue,
            Self::Nit => StatusTone {
                fg: t.fg_muted,
                bg: t.fill,
                border: t.border,
            },
        }
    }
}

/// Where a comment is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ReviewCommentState {
    /// Waiting for a decision.
    #[default]
    Open,
    /// The fix is being applied.
    Applying,
    /// The fix landed.
    Applied,
    /// Dismissed with a reason.
    Dismissed,
    /// The lines changed after the review.
    Outdated,
}

/// Why a comment was dismissed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DismissReason {
    /// It is not a problem.
    #[default]
    NotAnIssue,
    /// It is right, and will be fixed later.
    FixLater,
    /// It is right, and will not be fixed.
    WontFix,
    /// Another comment says it.
    Duplicate,
}

impl DismissReason {
    /// Every reason, in menu order.
    pub const ALL: [Self; 4] = [Self::NotAnIssue, Self::FixLater, Self::WontFix, Self::Duplicate];

    /// Its words.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::NotAnIssue => "Not an issue",
            Self::FixLater => "Will fix later",
            Self::WontFix => "Won't fix",
            Self::Duplicate => "Duplicate",
        }
    }

    const fn id(self) -> &'static str {
        match self {
            Self::NotAnIssue => "not-an-issue",
            Self::FixLater => "fix-later",
            Self::WontFix => "wont-fix",
            Self::Duplicate => "duplicate",
        }
    }
}

/// Who wrote a comment or a reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ReviewAuthorKind {
    /// An agent.
    #[default]
    Agent,
    /// A person.
    Person,
}

/// A comment's or a reply's author.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ReviewAuthor {
    /// The name shown.
    pub name: String,
    /// Agent or person.
    pub kind: ReviewAuthorKind,
}

impl ReviewAuthor {
    /// `name`, of `kind`.
    #[must_use]
    pub fn new(name: impl Into<String>, kind: ReviewAuthorKind) -> Self {
        Self {
            name: name.into(),
            kind,
        }
    }
}

/// One message of the discussion.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ReviewReply {
    /// Its id.
    pub id: String,
    /// Who wrote it.
    pub author: ReviewAuthor,
    /// What it says.
    pub text: String,
}

impl ReviewReply {
    /// Reply `id` by `author` saying `text`.
    #[must_use]
    pub fn new(id: impl Into<String>, author: ReviewAuthor, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            author,
            text: text.into(),
        }
    }
}

/// What a review comment shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ReviewCommentProps {
    /// How much it matters.
    pub severity: ReviewSeverity,
    /// What is wrong.
    pub title: String,
    /// Why.
    pub rationale: String,
    /// The file.
    pub path: String,
    /// The first anchored line.
    pub line: usize,
    /// The last anchored line; `line` when `None`.
    pub end_line: Option<usize>,
    /// The lines around the anchor.
    pub code: String,
    /// The number of the first line of `code`.
    pub code_start: usize,
    /// What replaces the anchored lines.
    pub suggestion: Option<String>,
    /// Who wrote it.
    pub author: Option<ReviewAuthor>,
    /// Where it is.
    pub state: ReviewCommentState,
    /// Why it was dismissed.
    pub dismiss_reason: Option<DismissReason>,
    /// The commit the fix landed in.
    pub applied_in: Option<String>,
    /// Why Apply failed, and how to fix it.
    pub error: Option<String>,
    /// The rationale is still arriving.
    pub streaming: bool,
    /// Nothing to show yet.
    pub loading: bool,
    /// No actions.
    pub disabled: bool,
    /// The discussion.
    pub replies: Vec<ReviewReply>,
}

impl ReviewCommentProps {
    setters!(
        severity: ReviewSeverity,
        title: String,
        rationale: String,
        path: String,
        line: usize,
        end_line: Option<usize>,
        code: String,
        code_start: usize,
        suggestion: Option<String>,
        author: Option<ReviewAuthor>,
        state: ReviewCommentState,
        dismiss_reason: Option<DismissReason>,
        applied_in: Option<String>,
        error: Option<String>,
        streaming: bool,
        loading: bool,
        disabled: bool,
        replies: Vec<ReviewReply>,
    );

    /// A comment of `severity` titled `title` on `path` at `line`.
    #[must_use]
    pub fn new(severity: ReviewSeverity, title: impl Into<String>, path: impl Into<String>, line: usize) -> Self {
        Self {
            severity,
            title: title.into(),
            path: path.into(),
            line,
            code_start: line,
            ..Self::default()
        }
    }

    /// The last anchored line.
    #[must_use]
    pub fn last_line(&self) -> usize {
        self.end_line.unwrap_or(self.line).max(self.line)
    }

    fn closed(&self) -> bool {
        matches!(self.state, ReviewCommentState::Applied | ReviewCommentState::Dismissed)
    }

    /// The anchor in words: `allocate.ts line 18`, `retry.ts lines 19 to 23`.
    #[must_use]
    pub fn anchor(&self) -> String {
        let name = self.path.rsplit('/').next().unwrap_or_default();
        let last = self.last_line();
        if last == self.line {
            format!("{name} line {}", self.line)
        } else {
            format!("{name} lines {} to {last}", self.line)
        }
    }
}

/// Where an excerpt row sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExcerptPart {
    /// Above the anchor.
    Before,
    /// The anchored lines (and the suggestion).
    Anchor,
    /// Below the anchor.
    After,
}

/// One line of the excerpt.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExcerptRow {
    /// Its line number.
    pub number: usize,
    /// Context, removed or added.
    pub kind: DiffKind,
    /// Its text.
    pub text: String,
    /// Where it sits.
    pub part: ExcerptPart,
}

/// The excerpt of `p`: the code's lines, the anchored ones as removed and the suggestion as added when there is a
/// suggestion and it is not applied; once applied, the suggestion as the code now reads, the lines after it
/// renumbered.
#[must_use]
pub fn excerpt_rows(p: &ReviewCommentProps) -> Vec<ExcerptRow> {
    let (first, last) = (p.line, p.last_line());
    let applied = p.state == ReviewCommentState::Applied;
    let suggestion: Vec<&str> = p.suggestion.as_deref().map(|s| s.lines().collect()).unwrap_or_default();
    let anchored = last.saturating_sub(first).saturating_add(1);
    let mut out = Vec::new();
    let mut fix_placed = false;
    let place_fix = |out: &mut Vec<ExcerptRow>| {
        for (j, l) in suggestion.iter().enumerate() {
            out.push(ExcerptRow {
                number: first.saturating_add(j),
                kind: if applied { DiffKind::Context } else { DiffKind::Added },
                text: (*l).to_owned(),
                part: ExcerptPart::Anchor,
            });
        }
    };
    let code = p.code.strip_suffix('\n').unwrap_or(&p.code);
    for (i, l) in code.split('\n').enumerate() {
        let n = p.code_start.saturating_add(i);
        let row = |number, kind, part| ExcerptRow {
            number,
            kind,
            text: l.to_owned(),
            part,
        };
        if n < first {
            out.push(row(n, DiffKind::Context, ExcerptPart::Before));
        } else if n <= last {
            match (p.suggestion.is_some(), applied) {
                (false, _) => out.push(row(n, DiffKind::Context, ExcerptPart::Anchor)),
                (true, false) => out.push(row(n, DiffKind::Removed, ExcerptPart::Anchor)),
                (true, true) => {}
            }
            if n == last && p.suggestion.is_some() && !fix_placed {
                place_fix(&mut out);
                fix_placed = true;
            }
        } else {
            let number = if applied && p.suggestion.is_some() {
                n.saturating_add(suggestion.len()).saturating_sub(anchored)
            } else {
                n
            };
            out.push(row(number, DiffKind::Context, ExcerptPart::After));
        }
    }
    out
}

/// A review comment being built.
#[must_use]
pub struct ReviewComment {
    props: Value<ReviewCommentProps>,
    discuss: Bind<bool>,
    on_reply: Option<Callback<String>>,
    on_apply: Option<Callback<()>>,
    on_dismiss: Option<Callback<DismissReason>>,
    on_undo: Option<Callback<()>>,
    on_line_select: Option<Callback<usize>>,
}

/// A review comment showing `props` (a value, or a closure that reads the review).
pub fn review_comment<M>(props: impl IntoValue<ReviewCommentProps, M>) -> ReviewComment {
    ReviewComment {
        props: props.into_value(),
        discuss: Bind::default_value(false),
        on_reply: None,
        on_apply: None,
        on_dismiss: None,
        on_undo: None,
        on_line_select: None,
    }
}

impl ReviewComment {
    /// Whether the discussion is open is the caller's, both ways.
    pub fn discuss_open(mut self, model: impl Into<Model<bool>>) -> Self {
        self.discuss = self.discuss.with_model(model);
        self
    }

    /// The discussion open at first, kept by the comment.
    pub fn default_discuss_open(mut self, open: bool) -> Self {
        self.discuss = self.discuss.with_default(open);
        self
    }

    /// Hears the discussion open and close.
    pub fn on_discuss_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.discuss = self.discuss.on_change(f);
        self
    }

    /// Hears a reply sent from the discussion.
    pub fn on_reply(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_reply = Some(Callback::new(f));
        self
    }

    /// Shows Apply suggestion.
    pub fn on_apply(mut self, f: impl Fn() + 'static) -> Self {
        self.on_apply = Some(Callback::new(move |()| f()));
        self
    }

    /// Shows Dismiss; hears the reason picked.
    pub fn on_dismiss(mut self, f: impl Fn(DismissReason) + 'static) -> Self {
        self.on_dismiss = Some(Callback::new(f));
        self
    }

    /// Shows Undo on an applied or dismissed comment.
    pub fn on_undo(mut self, f: impl Fn() + 'static) -> Self {
        self.on_undo = Some(Callback::new(move |()| f()));
        self
    }

    /// Makes the anchor a button; hears its first line.
    pub fn on_line_select(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_line_select = Some(Callback::new(f));
        self
    }
}

/// The comment's state, shared by its parts. `Copy`.
#[derive(Clone, Copy)]
struct Review {
    c: ChatcnHandle,
    data: Computed<ReviewCommentProps>,
    discuss: UseModel<bool>,
    /// A closed comment shown in full again.
    expanded: Signal<bool>,
    /// Apply was pressed and the state has not moved since: it is not reported again.
    asked: Signal<bool>,
    /// The discussion was opened by Discuss: its reply field takes focus when it mounts.
    focus_reply: Signal<bool>,
}

impl Review {
    fn state(self) -> ReviewCommentState {
        self.data.with(|p| p.state)
    }

    fn tone(self) -> StatusTone {
        self.data.with(|p| p.severity).tone(self.c)
    }
}

impl IntoElement for ReviewComment {
    fn into_element(self) -> Element {
        let Self {
            props,
            discuss,
            on_reply,
            on_apply,
            on_dismiss,
            on_undo,
            on_line_select,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let r = Review {
                c,
                data,
                discuss: once::use_model(discuss),
                expanded: Signal::new(false),
                asked: Signal::new(false),
                focus_reply: Signal::new(false),
            };
            // A new state or a new error answers Apply: it can be asked again.
            let _w = gui::watch(
                move || data.with(|p| (p.state, p.error.clone())),
                move |_, _| {
                    r.asked.set(false);
                    r.expanded.set(false);
                },
            );
            let loading = move || data.with(|p| p.loading);
            let full = move || !data.with(ReviewCommentProps::closed) || r.expanded.get();
            card(c, "review-comment")
                .role(Role::Article)
                .aria_label(move || data.with(|p| Some(format!("{}: {}", p.severity.word(), p.title))))
                .width(Length::Fraction(1.0))
                .padding(16.0)
                .gap(12.0)
                .child(show(loading, move || {
                    div()
                        .named("review-comment-skeleton")
                        .aria_hidden(true)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(10.0)
                        .child(bar(c, 260.0))
                        .child(bar(c, 160.0))
                        .child(
                            div()
                                .height(96.0)
                                .radius(move || c.get().radius.lg)
                                .background(move || c.get().fill),
                        )
                        .child(bar(c, 440.0))
                }))
                .child(show(
                    move || !loading(),
                    move || {
                        let (on_reply, on_apply, on_dismiss) = (on_reply.clone(), on_apply.clone(), on_dismiss.clone());
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(12.0)
                            .child(header(r, on_undo.clone(), on_line_select.clone()))
                            .child(show(full, move || {
                                let (on_reply, on_apply, on_dismiss) =
                                    (on_reply.clone(), on_apply.clone(), on_dismiss.clone());
                                div()
                                    .named("review-comment-body")
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .gap(12.0)
                                    .child(show(move || data.with(|p| !p.code.is_empty()), move || excerpt(r)))
                                    .child(rationale(r))
                                    .child(show(
                                        move || r.state() == ReviewCommentState::Outdated,
                                        move || {
                                            text("These lines changed after the review. Ask the reviewer to look again before applying.")
                                                .named("review-comment-outdated-note")
                                                .text_size(13.0)
                                                .text_color(move || c.get().fg_muted)
                                        },
                                    ))
                                    .child(show(
                                        move || {
                                            data.with(|p| p.error.is_some() && p.state == ReviewCommentState::Open)
                                        },
                                        move || error_box(r),
                                    ))
                                    .child(show(
                                        move || !data.with(|p| p.closed() || p.streaming),
                                        move || actions(r, on_apply.clone(), on_dismiss.clone()),
                                    ))
                                    .child(show(
                                        move || r.discuss.get().unwrap_or(false) && !data.with(|p| p.streaming),
                                        move || discussion(r, on_reply.clone()),
                                    ))
                            }))
                    },
                ))
        })
        .into_element()
    }
}

/// The severity mark, the title, the meta line (severity, author, anchor, outdated) and, once closed, the outcome
/// with Undo and the fold.
fn header(r: Review, on_undo: Option<Callback<()>>, on_line_select: Option<Callback<usize>>) -> Div {
    let Review { c, data, .. } = r;
    let sev = move || data.with(|p| p.severity);
    let closed = move || data.with(ReviewCommentProps::closed);
    let has_undo = on_undo.is_some();
    let has_select = on_line_select.is_some();
    let anchor = move || data.with(ReviewCommentProps::anchor);
    div()
        .named("review-comment-header")
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(12.0)
        .min_width(0.0)
        .child(
            div()
                .named("review-comment-severity")
                .aria_hidden(true)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .size(24.0)
                .margin_top(2.0)
                .flex_shrink(0.0)
                .radius(move || c.get().radius.sm)
                .border(1.0)
                .border_color(move || r.tone().border)
                .background(move || r.tone().bg)
                .text_color(move || r.tone().fg)
                .child(gui::component::dynamic_view(sev, |s| icon(s.glyph()).size(14.0))),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    text_bound(move || data.with(|p| p.title.clone()))
                        .named("review-comment-title")
                        .role(Role::Heading)
                        .aria_level(4_usize)
                        .aria_label(move || data.with(|p| Some(format!("{}: {}", p.severity.word(), p.title))))
                        .text_size(14.0)
                        .font_weight(500),
                )
                .child(
                    div()
                        .named("review-comment-meta")
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .align_items(Align::Center)
                        .column_gap(6.0)
                        .row_gap(2.0)
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle)
                        .child(text_bound(move || sev().word().to_owned()))
                        .child(show(
                            move || data.with(|p| p.author.is_some()),
                            move || {
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(6.0)
                                    .child(text("\u{b7}").aria_hidden(true))
                                    .child(
                                        div()
                                            .named("review-comment-author")
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .gap(4.0)
                                            .child(gui::component::dynamic_view(
                                                move || data.with(|p| p.author.as_ref().map(|a| a.kind)),
                                                |k| {
                                                    let g = if *k == Some(ReviewAuthorKind::Person) {
                                                        Icon::User
                                                    } else {
                                                        Icon::Bot
                                                    };
                                                    icon(g).size(12.0).aria_hidden(true)
                                                },
                                            ))
                                            .child(text_bound(move || {
                                                data.with(|p| {
                                                    p.author.as_ref().map(|a| a.name.clone()).unwrap_or_default()
                                                })
                                            })),
                                    )
                            },
                        ))
                        .child(text("\u{b7}").aria_hidden(true))
                        .child(show(
                            move || !has_select,
                            move || {
                                text_bound(anchor)
                                    .named("review-comment-anchor")
                                    .font_family(move || c.mono())
                            },
                        ))
                        .child(show(
                            move || has_select,
                            move || {
                                let select = on_line_select.clone();
                                let i = gui::Interaction::new();
                                div()
                                    .named("review-comment-anchor-button")
                                    .role(Role::Button)
                                    .interaction(i)
                                    .focusable()
                                    .aria_label(move || Some(format!("Go to {}", data.with(|p| p.path.clone()))))
                                    .cursor(Cursor::Pointer)
                                    .radius(move || c.get().radius.xs)
                                    .font_family(move || c.mono())
                                    .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_subtle })
                                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                    .on_click(move |_| {
                                        if let Some(f) = &select {
                                            let _ = f.call(data.with_untracked(|p| p.line));
                                        }
                                    })
                                    .on_key_down({
                                        let select = on_line_select.clone();
                                        move |ev| {
                                            if ev.is(gui::NamedKey::Enter) || ev.is(gui::NamedKey::Space) {
                                                if let Some(f) = &select {
                                                    let _ = f.call(data.with_untracked(|p| p.line));
                                                }
                                                return true;
                                            }
                                            false
                                        }
                                    })
                                    .child(text_bound(anchor).aria_hidden(true))
                            },
                        ))
                        .child(show(
                            move || r.state() == ReviewCommentState::Outdated,
                            move || {
                                div()
                                    .display(Display::Flex)
                                    .gap(6.0)
                                    .child(text("\u{b7}").aria_hidden(true))
                                    .child(
                                        text("Outdated")
                                            .named("review-comment-outdated")
                                            .text_color(move || c.get().status.amber.fg),
                                    )
                            },
                        )),
                ),
        )
        .child(show(closed, move || {
            let undo = on_undo.clone();
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .flex_shrink(0.0)
                .child(
                    div()
                        .named("review-comment-outcome")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .text_size(12.0)
                        .font_weight(500)
                        .padding_right(4.0)
                        .text_color(move || {
                            if r.state() == ReviewCommentState::Applied {
                                c.get().status.green.fg
                            } else {
                                c.get().fg_muted
                            }
                        })
                        .child(show(
                            move || r.state() == ReviewCommentState::Applied,
                            || icon(Icon::Check).size(12.0).aria_hidden(true),
                        ))
                        .child(text_bound(move || outcome(&data.get()))),
                )
                .child(show(
                    move || has_undo,
                    move || {
                        let undo = undo.clone();
                        icon_action(c, "review-comment-undo", glyphs::undo(), "Undo").on_click(move |_| {
                            if let Some(f) = &undo {
                                let _ = f.call(());
                            }
                        })
                    },
                ))
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::IconXs)
                        .named("review-comment-fold")
                        .into_div()
                        .aria_label("Show the comment")
                        .aria_expanded(move || Some(r.expanded.get()))
                        .on_click(move |_| r.expanded.set(!r.expanded.get_untracked()))
                        .child(chevron(c, move || r.expanded.get())),
                )
        }))
}

/// An applied or dismissed comment in words.
fn outcome(p: &ReviewCommentProps) -> String {
    match p.state {
        ReviewCommentState::Applied => match &p.applied_in {
            Some(sha) => format!("Applied in {}", short_sha(sha)),
            None => "Applied".to_owned(),
        },
        ReviewCommentState::Dismissed => match p.dismiss_reason {
            Some(r) => format!("Dismissed: {}", r.word().to_lowercase()),
            None => "Dismissed".to_owned(),
        },
        _ => String::new(),
    }
}

/// The code: the lines before, the anchored range in its bracket, the lines after.
fn excerpt(r: Review) -> Div {
    let Review { c, data, .. } = r;
    let rows = Computed::new(move || data.with(excerpt_rows));
    let part = move |which: ExcerptPart| {
        each(
            move || {
                rows.with(|all| {
                    all.iter()
                        .enumerate()
                        .filter(|(_, x)| x.part == which)
                        .map(|(i, x)| (i, x.clone()))
                        .collect::<Vec<_>>()
                })
            },
            |(i, _): &(usize, ExcerptRow)| *i,
            move |row| code_row(r, row),
        )
    };
    let range = move || {
        data.with(|p| {
            let last = p.last_line();
            if last == p.line {
                format!("Commented line {}", p.line)
            } else {
                format!("Commented lines {} to {last}", p.line)
            }
        })
    };
    div()
        .named("review-comment-code")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .padding_y(6.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().bg_subtle)
        .overflow(Overflow::Hidden)
        .child(part(ExcerptPart::Before))
        .child(
            div()
                .named("review-comment-range")
                .role(Role::Group)
                .aria_label(move || Some(range()))
                .position(Position::Relative)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(
                    div()
                        .named("review-comment-bracket")
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .top(2.0)
                        .bottom(2.0)
                        .left(6.0)
                        .width(6.0)
                        .border_top(2.0)
                        .border_bottom(2.0)
                        .border_left(2.0)
                        .border_color(move || r.tone().fg)
                        .radius(move || c.get().radius.xs),
                )
                .child(part(ExcerptPart::Anchor)),
        )
        .child(part(ExcerptPart::After))
}

/// One line: its number, its sign, its text; tinted when added or removed, faintly when anchored with no fix.
fn code_row(r: Review, row: Row<(usize, ExcerptRow), usize>) -> Div {
    let c = r.c;
    // Its kind, and whether it is in the anchored range.
    let kind = move || row.with_item(|(_, x)| (x.kind, x.part == ExcerptPart::Anchor));
    let item = move |f: fn(&ExcerptRow) -> String| row.with_item(|(_, x)| f(x));
    div()
        .named("review-comment-line")
        .role(Role::Row)
        .aria_label(move || {
            Some(item(|x| match x.kind {
                DiffKind::Added => format!("Added: {}", x.text),
                DiffKind::Removed => format!("Removed: {}", x.text),
                DiffKind::Context => format!("Line {}: {}", x.number, x.text),
            }))
        })
        .display(Display::Flex)
        .align_items(Align::Start)
        .min_height(20.0)
        .background(move || {
            let t = c.get();
            match kind() {
                (DiffKind::Added, _) => Some(t.status.green.bg),
                (DiffKind::Removed, _) => Some(t.status.red.bg),
                (DiffKind::Context, true) => Some(t.fill),
                _ => None,
            }
        })
        .child(
            text_bound(move || item(|x| x.number.to_string()))
                .aria_hidden(true)
                .width(44.0)
                .flex_shrink(0.0)
                .padding_right(8.0)
                .text_align(TextAlign::Right)
                .font_family(move || c.mono())
                .text_size(12.0)
                .line_height(LineHeight::Px(20.0))
                .tabular_nums(true)
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            text_bound(move || match kind().0 {
                DiffKind::Added => "+".to_owned(),
                DiffKind::Removed => "-".to_owned(),
                DiffKind::Context => " ".to_owned(),
            })
            .aria_hidden(true)
            .width(16.0)
            .flex_shrink(0.0)
            .font_family(move || c.mono())
            .text_size(13.0)
            .line_height(LineHeight::Px(20.0))
            .text_color(move || match kind().0 {
                DiffKind::Removed => c.get().status.red.fg,
                _ => c.get().status.green.fg,
            }),
        )
        .child(
            text_bound(move || {
                item(|x| {
                    if x.text.is_empty() {
                        " ".to_owned()
                    } else {
                        x.text.clone()
                    }
                })
            })
            .named("review-comment-line-text")
            .aria_hidden(true)
            .flex_grow(1.0)
            .min_width(0.0)
            .padding_right(12.0)
            .font_family(move || c.mono())
            .text_size(13.0)
            .line_height(LineHeight::Px(20.0))
            .text_color(move || {
                if kind() == (DiffKind::Context, false) {
                    c.get().fg_muted
                } else {
                    c.get().fg
                }
            }),
        )
}

/// The rationale, shimmering "Reviewing" after it while it streams.
fn rationale(r: Review) -> Div {
    let Review { c, data, .. } = r;
    div()
        .named("review-comment-rationale")
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Baseline)
        .column_gap(6.0)
        .child(
            text_bound(move || data.with(|p| p.rationale.clone()))
                .text_size(13.0)
                .line_height(LineHeight::Px(22.0))
                .text_color(move || c.get().fg_muted),
        )
        .child(show(
            move || data.with(|p| p.streaming),
            move || {
                text("Reviewing")
                    .named("review-comment-streaming")
                    .text_size(13.0)
                    .text_color(move || c.get().fg_subtle)
                    .shimmer(motion::shimmer())
            },
        ))
}

/// Why Apply failed, as an alert.
fn error_box(r: Review) -> Div {
    let Review { c, data, .. } = r;
    div()
        .named("review-comment-error")
        .role(Role::Alert)
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(8.0)
        .padding_x(12.0)
        .padding_y(8.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().status.red.bg)
        .text_size(13.0)
        .line_height(LineHeight::Px(20.0))
        .child(
            icon(Icon::CircleAlert)
                .size(14.0)
                .margin_top(3.0)
                .aria_hidden(true)
                .text_color(move || c.get().status.red.fg),
        )
        .child(
            text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                .flex_grow(1.0)
                .min_width(0.0),
        )
}

/// Apply suggestion (Try again after a failure), Discuss and the Dismiss menu.
fn actions(r: Review, on_apply: Option<Callback<()>>, on_dismiss: Option<Callback<DismissReason>>) -> Div {
    let Review { c, data, .. } = r;
    let has_apply = on_apply.is_some();
    let has_dismiss = on_dismiss.is_some();
    let disabled = move || data.with(|p| p.disabled);
    let can_apply =
        move || has_apply && data.with(|p| p.suggestion.is_some()) && r.state() != ReviewCommentState::Applied;
    let failed = move || data.with(|p| p.error.is_some());
    let busy = move || r.state() == ReviewCommentState::Applying || r.asked.get();
    let blocked = move || disabled() || busy() || r.state() == ReviewCommentState::Outdated;
    let apply = move || {
        if blocked() {
            return;
        }
        r.asked.set(true);
        if let Some(f) = &on_apply {
            let _ = f.call(());
        }
    };
    let apply_body = move |b: Div| {
        b.unavailable(blocked)
            .child(gui::component::dynamic_view(
                move || (busy(), failed()),
                |(busy, failed)| match (busy, failed) {
                    (true, _) => shadcn::spinner().size(12.0).into_element(),
                    (false, true) => icon(Icon::RotateCcw).size(12.0).into_element(),
                    (false, false) => icon(Icon::Check).size(12.0).into_element(),
                },
            ))
            .child(text_bound(move || {
                if busy() {
                    "Applying"
                } else if failed() {
                    "Try again"
                } else {
                    "Apply suggestion"
                }
                .to_owned()
            }))
    };
    let reasons = DismissReason::ALL.iter().fold(menu_content(), move |m, reason| {
        let reason = *reason;
        let dismiss = on_dismiss.clone();
        m.child(
            menu_item(reason.id(), MenuItem::default())
                .on_select(move |_| {
                    if let Some(f) = &dismiss {
                        let _ = f.call(reason);
                    }
                })
                .child(reason.word()),
        )
    });
    div()
        .named("review-comment-actions")
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Center)
        .gap(4.0)
        .child(show(
            move || can_apply() && r.state() != ReviewCommentState::Outdated,
            move || {
                let apply = apply.clone();
                apply_body(solid("review-comment-apply")).on_click(move |_| apply())
            },
        ))
        .child(show(
            move || can_apply() && r.state() == ReviewCommentState::Outdated,
            move || apply_body(outline("review-comment-apply")),
        ))
        .child(
            button(ButtonVariant::Ghost, ButtonSize::Xs)
                .named("review-comment-discuss")
                .into_div()
                .aria_expanded(move || Some(r.discuss.get().unwrap_or(false)))
                .text_color(move || c.get().fg_muted)
                .on_click(move |_| {
                    let open = !r.discuss.get_untracked().unwrap_or(false);
                    r.focus_reply.set(open);
                    r.discuss.set(open);
                })
                .child(icon(glyphs::message_square()).size(14.0))
                .child(text_bound(move || {
                    let n = data.with(|p| p.replies.len());
                    if n == 0 {
                        "Discuss".to_owned()
                    } else {
                        format!("Discuss ({n})")
                    }
                })),
        )
        .child(show(
            move || has_dismiss,
            move || {
                let trigger = button(ButtonVariant::Ghost, ButtonSize::Xs)
                    .named("review-comment-dismiss")
                    .into_div()
                    .unavailable(disabled)
                    .text_color(move || c.get().fg_muted)
                    .child(text("Dismiss"))
                    .child(icon(Icon::ChevronDown).size(12.0));
                div().child(menu().child(menu_trigger(trigger)).child(reasons.clone()))
            },
        ))
}

/// The replies (a polite live region) and the reply field. Built when the discussion opens, so its draft goes
/// when it closes.
fn discussion(r: Review, on_reply: Option<Callback<String>>) -> Div {
    let Review { c, data, .. } = r;
    let rise = if motion::reduced() {
        motion::fade_in(motion::POPOVER)
    } else {
        Animation::new(
            vec![Keyframe::new(
                0.0,
                Pose::default().opacity(Some(0.0)).translate_y(Some(gui::Calc::px(4.0))),
            )],
            motion::POPOVER,
            motion::EASE_OUT,
        )
    };
    let has_reply = on_reply.is_some();
    div()
        .named("review-comment-discussion")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .animation(rise)
        .child(
            div()
                .named("review-comment-replies")
                .role(Role::Log)
                .aria_live(Live::Polite)
                .aria_label("Discussion")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(10.0)
                .child(each(
                    move || data.with(|p| p.replies.clone()),
                    |x: &ReviewReply| x.id.clone(),
                    move |row| {
                        div()
                            .named("review-comment-reply")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(2.0)
                            .child(
                                text_bound(move || row.with_item(|x| x.author.name.clone()))
                                    .text_size(12.0)
                                    .font_weight(500),
                            )
                            .child(
                                text_bound(move || row.with_item(|x| x.text.clone()))
                                    .text_size(13.0)
                                    .line_height(LineHeight::Px(20.0))
                                    .text_color(move || c.get().fg_muted),
                            )
                    },
                )),
        )
        .child(show(
            move || has_reply,
            move || {
                let send = on_reply.clone();
                let field = TextField::new("");
                // Opened from Discuss: the reply field takes focus. Opened at mount: focus stays where it is.
                gui::on_mounted(move || {
                    if r.focus_reply.get_untracked() {
                        r.focus_reply.set(false);
                        field.focus.focus();
                    }
                });
                div().named("review-comment-reply-field").child(
                    prompt_input(
                        PromptInputProps::default()
                            .variant(PromptInputVariant::Minimal)
                            .placeholder("Ask why, or push back\u{2026}".to_owned())
                            .label("Reply".to_owned())
                            .disabled(move || data.with(|p| p.disabled))
                            .on_submit(move |s| {
                                if let Some(f) = &send {
                                    let _ = f.call(s.text);
                                }
                            }),
                    )
                    .editor(PromptEditor::default().field(field)),
                )
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn comment() -> ReviewCommentProps {
        ReviewCommentProps::new(
            ReviewSeverity::Critical,
            "Zero weights lose the payout",
            "src/allocate.ts",
            18,
        )
        .code("a\nb\nc\nd\n".to_owned())
        .code_start(17)
        .suggestion(Some("B\nguard".to_owned()))
    }

    fn view(rows: &[ExcerptRow]) -> Vec<(usize, char, &str)> {
        rows.iter()
            .map(|r| {
                let k = match r.kind {
                    DiffKind::Added => '+',
                    DiffKind::Removed => '-',
                    DiffKind::Context => ' ',
                };
                (r.number, k, r.text.as_str())
            })
            .collect()
    }

    #[test]
    fn a_suggestion_shows_in_place_as_removed_then_added() {
        let rows = excerpt_rows(&comment());
        assert_eq!(
            view(&rows),
            [
                (17, ' ', "a"),
                (18, '-', "b"),
                (18, '+', "B"),
                (19, '+', "guard"),
                (19, ' ', "c"),
                (20, ' ', "d")
            ]
        );
        assert_eq!(rows.iter().filter(|r| r.part == ExcerptPart::Anchor).count(), 3);
    }

    #[test]
    fn once_applied_the_fix_reads_as_code_and_the_rest_is_renumbered() {
        let rows = excerpt_rows(&comment().state(ReviewCommentState::Applied));
        assert_eq!(
            view(&rows),
            [
                (17, ' ', "a"),
                (18, ' ', "B"),
                (19, ' ', "guard"),
                (20, ' ', "c"),
                (21, ' ', "d")
            ]
        );
    }

    #[test]
    fn without_a_suggestion_the_range_is_only_marked() {
        let p = comment().suggestion(None).end_line(Some(19));
        let rows = excerpt_rows(&p);
        assert_eq!(
            view(&rows),
            [(17, ' ', "a"), (18, ' ', "b"), (19, ' ', "c"), (20, ' ', "d")]
        );
        assert_eq!(rows.iter().filter(|r| r.part == ExcerptPart::Anchor).count(), 2);
        assert_eq!(p.anchor(), "allocate.ts lines 18 to 19");
    }
}
