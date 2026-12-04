//! CI checks: the checks on a commit, failures first, each against how long it usually takes. A row opens to its
//! annotations and its log (a headerless [`terminal`](crate::code::terminal)); on a failure, Ask agent to fix
//! turns into the agent's fix attempt in place: its steps as Done, Now and Next, and the commit it pushed, or an
//! alert that says how to unblock it.
//!
//! Every status has its own glyph and is said in words. The headline is a polite live region, so a check
//! finishing is said once, never per log line. Up, Down, Home and End move between checks; Enter and Space open
//! one. gui has no wall clock, so a running check counts from `elapsed_ms` while it stays running.

use gui::component::{Row, dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, FocusHandle, Icon, Model, NamedKey, Role, Signal, div, icon, text,
    text_bound,
};

use crate::code::parts::{announcer, bar, card, chevron, format_ms, ghost, outline, short_sha};
use crate::code::{TerminalProps, terminal};
use crate::hooks::use_elapsed;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a check is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CheckStatus {
    /// Waiting for a runner.
    #[default]
    Queued,
    /// Running.
    Running,
    /// Passed.
    Passed,
    /// Failed.
    Failed,
    /// Skipped.
    Skipped,
    /// Cancelled.
    Cancelled,
}

impl CheckStatus {
    /// Its word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::Passed => "Passed",
            Self::Failed => "Failed",
            Self::Skipped => "Skipped",
            Self::Cancelled => "Cancelled",
        }
    }

    /// Where it sorts: failures first, then running, queued, passed and the rest.
    pub(crate) const fn rank(self) -> u8 {
        match self {
            Self::Failed => 0,
            Self::Running => 1,
            Self::Queued => 2,
            Self::Passed => 3,
            Self::Cancelled => 4,
            Self::Skipped => 5,
        }
    }
}

/// Where the agent's fix of a failure is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum FixPhase {
    /// Working.
    #[default]
    Fixing,
    /// Pushed a commit.
    Pushed,
    /// Gave up; `error` says how to unblock it.
    Failed,
}

/// The agent's fix attempt on a check.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct CheckFix {
    /// Where it is.
    pub phase: FixPhase,
    /// Its steps so far; the last is the one under way while fixing.
    pub steps: Vec<String>,
    /// What it plans next.
    pub next: Option<String>,
    /// The commit it pushed.
    pub commit: Option<String>,
    /// Why it failed and how to unblock it.
    pub error: Option<String>,
}

impl CheckFix {
    setters!(phase: FixPhase, steps: Vec<String>, next: Option<String>, commit: Option<String>, error: Option<String>);
}

/// A check.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct CiCheck {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its workflow.
    pub workflow: Option<String>,
    /// Where it is.
    pub status: CheckStatus,
    /// How long it ran, once done; how long it had run when these props were made, while running.
    pub elapsed_ms: Option<u64>,
    /// How long it usually takes.
    pub expected_ms: Option<u64>,
    /// Whether merging waits for it.
    pub required: bool,
    /// Its log.
    pub logs: String,
    /// One line on what happened.
    pub summary: Option<String>,
    /// Annotations: path, line, message.
    pub annotations: Vec<(String, usize, String)>,
    /// The agent's fix attempt.
    pub fix: Option<CheckFix>,
}

impl CiCheck {
    setters!(
        id: String,
        name: String,
        workflow: Option<String>,
        status: CheckStatus,
        elapsed_ms: Option<u64>,
        expected_ms: Option<u64>,
        required: bool,
        logs: String,
        summary: Option<String>,
        annotations: Vec<(String, usize, String)>,
        fix: Option<CheckFix>,
    );

    /// Check `name` (its id too) in `status`.
    #[must_use]
    pub fn new(name: impl Into<String>, status: CheckStatus) -> Self {
        let name = name.into();
        Self {
            id: name.clone(),
            name,
            status,
            ..Self::default()
        }
    }
}

/// What a CI checks list shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CiChecksProps {
    /// The checks, in any order: they show failures first.
    pub checks: Vec<CiCheck>,
    /// The commit's sha.
    pub sha: Option<String>,
    /// Its branch.
    pub branch: Option<String>,
    /// Nothing yet.
    pub loading: bool,
    /// The checks could not be read; what to do.
    pub error: Option<String>,
    /// Read only: no fix or re-run.
    pub disabled: bool,
    /// The log's height. 240 by default.
    pub log_height: Option<f32>,
}

impl CiChecksProps {
    setters!(
        checks: Vec<CiCheck>,
        sha: Option<String>,
        branch: Option<String>,
        loading: bool,
        error: Option<String>,
        disabled: bool,
        log_height: Option<f32>,
    );

    /// The checks of a commit.
    #[must_use]
    pub fn new(checks: Vec<CiCheck>) -> Self {
        Self {
            checks,
            ..Self::default()
        }
    }

    /// The checks, failures first, keeping their order within a status.
    #[must_use]
    pub fn sorted(&self) -> Vec<CiCheck> {
        let mut out = self.checks.clone();
        out.sort_by_key(|c| c.status.rank());
        out
    }

    fn count(&self, s: CheckStatus) -> usize {
        self.checks.iter().filter(|c| c.status == s).count()
    }

    /// The headline, said once per change.
    #[must_use]
    pub fn headline(&self) -> String {
        let (failed, running, queued) = (
            self.count(CheckStatus::Failed),
            self.count(CheckStatus::Running),
            self.count(CheckStatus::Queued),
        );
        let n = self.checks.len();
        if self.error.is_some() {
            "Checks could not load".to_owned()
        } else if self.loading {
            "Loading checks".to_owned()
        } else if n == 0 {
            "No checks on this commit".to_owned()
        } else if running.saturating_add(queued) > 0 {
            format!(
                "{} of {n} checks done, {failed} failed",
                n.saturating_sub(running).saturating_sub(queued)
            )
        } else if failed > 0 {
            format!("{failed} of {n} checks failed")
        } else {
            format!("All {n} checks passed")
        }
    }
}

/// A CI checks list being built.
#[must_use]
pub struct CiChecks {
    props: Value<CiChecksProps>,
    expanded: Bind<Vec<String>>,
    on_ask_fix: Option<Callback<String>>,
    on_rerun: Option<Callback<String>>,
    on_rerun_failed: Option<Callback<()>>,
    on_annotation_select: Option<Callback<(String, usize)>>,
    on_retry: Option<Callback<()>>,
}

/// A CI checks list showing `props`.
pub fn ci_checks<M>(props: impl IntoValue<CiChecksProps, M>) -> CiChecks {
    CiChecks {
        props: props.into_value(),
        expanded: Bind::default_value(Vec::new()),
        on_ask_fix: None,
        on_rerun: None,
        on_rerun_failed: None,
        on_annotation_select: None,
        on_retry: None,
    }
}

impl CiChecks {
    /// The open checks are the caller's, both ways.
    pub fn expanded(mut self, model: impl Into<Model<Vec<String>>>) -> Self {
        self.expanded = self.expanded.with_model(model);
        self
    }

    /// The checks open at first.
    pub fn default_expanded(mut self, ids: Vec<String>) -> Self {
        self.expanded = self.expanded.with_default(ids);
        self
    }

    /// Hears the open checks change.
    pub fn on_expanded_change(mut self, f: impl Into<Callback<Vec<String>>>) -> Self {
        self.expanded = self.expanded.on_change(f);
        self
    }

    /// Shows Ask agent to fix on a failure (and Try again on a failed fix).
    pub fn on_ask_fix(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_ask_fix = Some(Callback::new(f));
        self
    }

    /// Shows Re-run on a finished check.
    pub fn on_rerun(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_rerun = Some(Callback::new(f));
        self
    }

    /// Shows Re-run failed in the header.
    pub fn on_rerun_failed(mut self, f: impl Fn() + 'static) -> Self {
        self.on_rerun_failed = Some(Callback::new(move |()| f()));
        self
    }

    /// Makes annotation locations links.
    pub fn on_annotation_select(mut self, f: impl Fn(String, usize) + 'static) -> Self {
        self.on_annotation_select = Some(Callback::new(move |(p, l)| f(p, l)));
        self
    }

    /// Shows Try again when the checks could not load.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// A status's glyph in its tint, its word heard.
pub(crate) fn status_mark(c: ChatcnHandle, s: impl Fn() -> CheckStatus + Copy + 'static) -> Div {
    div()
        .named("ci-check-status")
        .role(Role::Image)
        .aria_label(move || Some(s().word().to_owned()))
        .display(Display::Flex)
        .align_items(Align::Center)
        .flex_shrink(0.0)
        .icon_size(14.0)
        .text_color(move || {
            let t = c.get();
            match s() {
                CheckStatus::Passed => t.status.green.fg,
                CheckStatus::Failed => t.status.red.fg,
                CheckStatus::Running => t.status.amber.fg,
                _ => t.fg_subtle,
            }
        })
        .child(dynamic_view(s, |s| match s {
            CheckStatus::Passed => icon(Icon::CircleCheck).into_element(),
            CheckStatus::Failed => icon(Icon::CircleX).into_element(),
            CheckStatus::Running => shadcn::spinner().size(14.0).into_element(),
            CheckStatus::Queued => icon(Icon::CircleDashed).into_element(),
            CheckStatus::Skipped => icon(Icon::Slash).into_element(),
            CheckStatus::Cancelled => icon(Icon::OctagonX).into_element(),
        }))
}

/// The callbacks a row may show, `Clone`.
#[derive(Clone)]
struct Hands {
    ask_fix: Option<Callback<String>>,
    rerun: Option<Callback<String>>,
    annotation: Option<Callback<(String, usize)>>,
}

/// The list's shared state, `Copy`.
#[derive(Clone, Copy)]
struct List {
    c: ChatcnHandle,
    data: Computed<CiChecksProps>,
    order: Computed<Vec<String>>,
    open: once::UseModel<Vec<String>>,
    want: Signal<Option<String>>,
}

impl IntoElement for CiChecks {
    fn into_element(self) -> Element {
        let Self {
            props,
            expanded,
            on_ask_fix,
            on_rerun,
            on_rerun_failed,
            on_annotation_select,
            on_retry,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let order = Computed::new(move || data.with(|p| p.sorted().into_iter().map(|c| c.id).collect::<Vec<_>>()));
            let list = List {
                c,
                data,
                order,
                open: once::use_model(expanded),
                want: Signal::new(None),
            };
            let hands = Hands {
                ask_fix: on_ask_fix.clone(),
                rerun: on_rerun.clone(),
                annotation: on_annotation_select.clone(),
            };
            let failed = move || data.with(|p| p.count(CheckStatus::Failed));
            let can_act = move || !data.with(|p| p.disabled);
            let retry = on_retry.clone();
            let rerun_failed = on_rerun_failed.clone();
            card(c, "ci-checks")
                .child(announcer("ci-checks-status", move || {
                    data.with(CiChecksProps::headline)
                }))
                .child(
                    div()
                        .named("ci-checks-header")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .flex_wrap(true)
                        .gap(8.0)
                        .min_height(44.0)
                        .padding_x(12.0)
                        .child(
                            text_bound(move || data.with(CiChecksProps::headline))
                                .named("ci-checks-headline")
                                .role(Role::Heading)
                                .text_size(13.0)
                                .font_weight(600),
                        )
                        .child(show(
                            move || data.with(|p| p.sha.is_some()),
                            move || {
                                text_bound(move || {
                                    data.with(|p| {
                                        let sha = short_sha(p.sha.as_deref().unwrap_or_default());
                                        match &p.branch {
                                            Some(b) => format!("{b} · {sha}"),
                                            None => sha,
                                        }
                                    })
                                })
                                .font_family(move || c.mono())
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle)
                            },
                        ))
                        .child(div().flex_grow(1.0))
                        .child(show(
                            move || rerun_failed.is_some() && can_act() && failed() > 0,
                            move || {
                                let f = on_rerun_failed.clone();
                                outline("ci-checks-rerun-failed")
                                    .on_click(move |_| {
                                        if let Some(f) = &f {
                                            f.call(());
                                        }
                                    })
                                    .child(icon(Icon::RotateCw).size(14.0))
                                    .child(text("Re-run failed"))
                            },
                        )),
                )
                .child(show(
                    move || data.with(|p| !p.checks.is_empty() && p.error.is_none() && !p.loading),
                    move || {
                        // The strip is decorative; the headline says the same in words.
                        div()
                            .named("ci-checks-strip")
                            .aria_hidden(true)
                            .display(Display::Flex)
                            .gap(2.0)
                            .height(4.0)
                            .margin_x(12.0)
                            .margin_bottom(8.0)
                            .child(each(
                                move || {
                                    data.with(|p| p.sorted().into_iter().map(|c| (c.id, c.status)).collect::<Vec<_>>())
                                },
                                |(id, _)| id.clone(),
                                move |row| {
                                    div()
                                        .flex_grow(1.0)
                                        .radius(999.0)
                                        .transition(Properties::COLORS)
                                        .duration_ms(150.0)
                                        .background(move || {
                                            let t = c.get();
                                            match row.with_item(|(_, s)| *s) {
                                                CheckStatus::Passed => t.status.green.fg,
                                                CheckStatus::Failed => t.status.red.fg,
                                                CheckStatus::Running => t.status.amber.fg,
                                                _ => t.fill_active,
                                            }
                                        })
                                },
                            ))
                    },
                ))
                .child(show(
                    move || data.with(|p| p.error.is_some()),
                    move || {
                        let retry = retry.clone();
                        div()
                            .named("ci-checks-error")
                            .role(Role::Alert)
                            .display(Display::Flex)
                            .gap(8.0)
                            .margin(12.0)
                            .padding(10.0)
                            .radius(move || c.get().radius.md)
                            .border(1.0)
                            .border_color(move || c.get().status.red.border)
                            .background(move || c.get().status.red.bg)
                            .text_size(12.0)
                            .child(
                                text_bound(move || data.with(|p| p.error.clone().unwrap_or_default())).flex_grow(1.0),
                            )
                            .child(retry.map(|f| {
                                outline("ci-checks-retry")
                                    .on_click(move |_| {
                                        f.call(());
                                    })
                                    .child(text("Try again"))
                            }))
                    },
                ))
                .child(show(
                    move || data.with(|p| p.loading && p.error.is_none()),
                    move || {
                        div()
                            .named("ci-checks-loading")
                            .aria_hidden(true)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(10.0)
                            .padding(12.0)
                            .child(bar(c, 200.0))
                            .child(bar(c, 160.0))
                    },
                ))
                .child(show(
                    move || data.with(|p| p.checks.is_empty() && !p.loading && p.error.is_none()),
                    move || {
                        text("No checks ran on this commit. Push again or check the workflow's triggers.")
                            .named("ci-checks-empty")
                            .padding(14.0)
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(
                    div()
                        .named("ci-checks-list")
                        .role(Role::List)
                        .aria_label("Checks")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .child(each(
                            move || data.with(CiChecksProps::sorted),
                            |k| k.id.clone(),
                            move |row| check_row(list, hands.clone(), row),
                        )),
                )
        })
        .into_element()
    }
}

/// A row's check, read through the list's row so the list hands it each new value. `Copy`.
///
/// A row that looked its check up by id in the props would keep stale structure: the list's own key Computed
/// re-runs to an equal value over the same props, and the shows inside its rows then miss the change (the engine
/// issue filed as GUI-SHOW-DEDUP).
#[derive(Clone, Copy)]
struct Check {
    row: Row<CiCheck, String>,
}

impl Check {
    fn with<R>(self, f: impl FnOnce(&CiCheck) -> R) -> R {
        self.row.with_item(f)
    }
}

fn check_row(list: List, hands: Hands, row: Row<CiCheck, String>) -> Div {
    let List {
        c,
        data,
        order,
        open,
        want,
    } = list;
    let id = row.key();
    let check = Check { row };
    let status = move || check.with(|k| k.status);
    let id_o = id.clone();
    let is_open = Computed::new(move || open.get().is_some_and(|o| o.contains(&id_o)));
    let focus = FocusHandle::new();
    let id_w = id.clone();
    let _w = gui::watch(
        move || want.with(|w| w.as_deref() == Some(id_w.as_str())),
        move |hit, _| {
            if *hit {
                focus.focus();
                want.set(None);
            }
        },
    );
    let id_f = id.clone();
    let flip = move || {
        let mut o = open.get_untracked().unwrap_or_default();
        if !o.contains(&id_f) {
            o.push(id_f.clone());
        } else {
            o.retain(|x| x != &id_f);
        }
        open.set(o);
    };
    let flip_key = flip.clone();
    let id_k = id.clone();
    let step = move |by: isize| {
        let ids = order.get_untracked();
        let here = ids.iter().position(|x| x == &id_k).unwrap_or(0);
        let to = match by {
            isize::MIN => 0,
            isize::MAX => ids.len().saturating_sub(1),
            b if b < 0 => here.saturating_sub(1),
            _ => here.saturating_add(1).min(ids.len().saturating_sub(1)),
        };
        if let Some(t) = ids.get(to) {
            want.set(Some(t.clone()));
        }
    };
    let running = move || status() == CheckStatus::Running;
    let clock = use_elapsed(running);
    let ran = move || {
        let base = check.with(|k| k.elapsed_ms).unwrap_or(0);
        if running() {
            base.saturating_add(clock.seconds().saturating_mul(1_000))
        } else {
            base
        }
    };
    let i = Interaction::new();
    let can_act = move || !data.with(|p| p.disabled);
    let Hands {
        ask_fix,
        rerun,
        annotation,
    } = hands;
    let has_ask = ask_fix.is_some();
    let has_rerun = rerun.is_some();
    div()
        .named("ci-check")
        .role(Role::ListItem)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .min_height(40.0)
                .padding_x(12.0)
                .child(
                    div()
                        .named("ci-check-row")
                        .role(Role::Button)
                        .interaction(i)
                        .track_focus(focus)
                        .focusable()
                        .aria_expanded(move || Some(is_open.get()))
                        .aria_label(move || {
                            Some(check.with(|k| {
                                let mut s = format!("{}, {}", k.name, k.status.word());
                                if k.required {
                                    s.push_str(", required");
                                }
                                s
                            }))
                        })
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .min_height(32.0)
                        .radius(move || c.get().radius.sm)
                        .cursor(Cursor::Pointer)
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click(move |_| flip())
                        .on_key_down(move |ev| {
                            let by = if ev.is(NamedKey::ArrowDown) {
                                1
                            } else if ev.is(NamedKey::ArrowUp) {
                                -1
                            } else if ev.is(NamedKey::Home) {
                                isize::MIN
                            } else if ev.is(NamedKey::End) {
                                isize::MAX
                            } else if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                                flip_key();
                                return true;
                            } else {
                                return false;
                            };
                            step(by);
                            true
                        })
                        .child(chevron(c, move || is_open.get()))
                        .child(status_mark(c, status))
                        .child(
                            text_bound(move || check.with(|k| k.name.clone()))
                                .named("ci-check-name")
                                .text_size(13.0)
                                .truncate(true)
                                .nowrap(true)
                                .min_width(0.0),
                        )
                        .child(show(
                            move || check.with(|k| k.workflow.is_some()),
                            move || {
                                text_bound(move || check.with(|k| k.workflow.clone().unwrap_or_default()))
                                    .text_size(12.0)
                                    .nowrap(true)
                                    .text_color(move || c.get().fg_subtle)
                            },
                        ))
                        .child(div().flex_grow(1.0))
                        .child(show(
                            move || check.with(|k| k.expected_ms.is_some()) && status() != CheckStatus::Queued,
                            move || {
                                div()
                                    .named("ci-check-bar")
                                    .aria_hidden(true)
                                    .width(64.0)
                                    .height(4.0)
                                    .radius(999.0)
                                    .overflow(Overflow::Hidden)
                                    .background(move || c.get().fill)
                                    .child(
                                        div()
                                            .height(4.0)
                                            .width(move || {
                                                let exp = check.with(|k| k.expected_ms).unwrap_or(1).max(1);
                                                let pc =
                                                    ran().saturating_mul(100).checked_div(exp).unwrap_or(0).min(100);
                                                pct(f32::from(u8::try_from(pc).unwrap_or(100)))
                                            })
                                            .transition(Properties::ALL)
                                            .duration_ms(move || if running() { 1_000.0 } else { 0.0 })
                                            .ease(Easing::Linear)
                                            .background(move || {
                                                let over = ran() > check.with(|k| k.expected_ms).unwrap_or(u64::MAX);
                                                if over {
                                                    c.get().status.amber.fg
                                                } else {
                                                    c.get().fg_muted
                                                }
                                            }),
                                    )
                            },
                        ))
                        .child(
                            text_bound(move || {
                                let exp = check.with(|k| k.expected_ms);
                                match (status(), exp) {
                                    (CheckStatus::Queued, _) => String::new(),
                                    (CheckStatus::Running, Some(e)) if e > ran() => {
                                        format!("{} left", format_ms(e.saturating_sub(ran())))
                                    }
                                    _ => format_ms(ran()),
                                }
                            })
                            .named("ci-check-time")
                            .text_size(12.0)
                            .tabular_nums(true)
                            .nowrap(true)
                            .text_color(move || c.get().fg_subtle),
                        ),
                )
                .child(show(
                    move || has_ask && can_act() && status() == CheckStatus::Failed && check.with(|k| k.fix.is_none()),
                    {
                        let ask = ask_fix.clone();
                        let id = id.clone();
                        move || {
                            let (ask, id) = (ask.clone(), id.clone());
                            outline("ci-check-ask-fix")
                                .on_click(move |_| {
                                    if let Some(f) = &ask {
                                        f.call(id.clone());
                                    }
                                })
                                .child(icon(Icon::Sparkles).size(14.0))
                                .child(text("Ask agent to fix"))
                        }
                    },
                ))
                .child(show(
                    move || has_rerun && can_act() && !matches!(status(), CheckStatus::Running | CheckStatus::Queued),
                    {
                        let id = id.clone();
                        move || {
                            let (rerun, id) = (rerun.clone(), id.clone());
                            ghost("ci-check-rerun")
                                .aria_label(Some("Re-run".to_owned()))
                                .on_click(move |_| {
                                    if let Some(f) = &rerun {
                                        f.call(id.clone());
                                    }
                                })
                                .child(icon(Icon::RotateCw).size(14.0))
                        }
                    },
                )),
        )
        .child(dynamic_view(move || check.with(|k| k.fix.is_some()), {
            let ask = ask_fix;
            move |on| {
                if *on {
                    fix_attempt(c, check, can_act, ask.clone(), id.clone()).into_element()
                } else {
                    div().into_element()
                }
            }
        }))
        .child(show(
            move || is_open.get(),
            move || {
                let annotation = annotation.clone();
                div()
                    .named("ci-check-detail")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(8.0)
                    .padding_x(12.0)
                    .padding_bottom(12.0)
                    .animation(motion::enter(motion::DISCLOSE))
                    .child(show(
                        move || check.with(|k| k.summary.is_some()),
                        move || {
                            text_bound(move || check.with(|k| k.summary.clone().unwrap_or_default())).text_size(12.0)
                        },
                    ))
                    .child(each(
                        move || check.with(|k| k.annotations.clone()),
                        |(p, l, m)| format!("{p}:{l}:{m}"),
                        move |a| {
                            let annotation = annotation.clone();
                            let (path, line, msg) = a.with_item(Clone::clone);
                            let place = format!("{path}:{line}");
                            div()
                                .named("ci-check-annotation")
                                .display(Display::Flex)
                                .gap(8.0)
                                .text_size(12.0)
                                .child(
                                    icon(Icon::CircleAlert)
                                        .size(12.0)
                                        .text_color(move || c.get().status.red.fg),
                                )
                                .child(match annotation {
                                    Some(f) => ghost("ci-check-annotation-link")
                                        .role(Role::Link)
                                        .on_click(move |_| {
                                            f.call((path.clone(), line));
                                        })
                                        .child(text(place))
                                        .into_element(),
                                    None => text(place).font_family(move || c.mono()).into_element(),
                                })
                                .child(text(msg).text_color(move || c.get().fg_muted))
                        },
                    ))
                    .child(show(
                        move || check.with(|k| !k.logs.is_empty()),
                        move || {
                            terminal(move || {
                                let h = data.with(|p| p.log_height).unwrap_or(240.0);
                                check.with(|k| {
                                    TerminalProps::new("", k.logs.clone())
                                        .hide_header(true)
                                        .running(k.status == CheckStatus::Running)
                                        .max_height(h)
                                })
                            })
                        },
                    ))
            },
        ))
}

/// The agent's fix of a failure: its steps as Done, Now and Next, the commit it pushed, or an alert.
fn fix_attempt(
    c: ChatcnHandle,
    check: Check,
    can_act: impl Fn() -> bool + Copy + 'static,
    ask: Option<Callback<String>>,
    id: String,
) -> Div {
    let fix = move || check.with(|k| k.fix.clone().unwrap_or_default());
    let phase = move || check.with(|k| k.fix.as_ref().map(|f| f.phase).unwrap_or_default());
    let steps = move || {
        let f = fix();
        let n = f.steps.len();
        let mut out: Vec<(String, String)> = f
            .steps
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let now = f.phase == FixPhase::Fixing && i.saturating_add(1) == n;
                (if now { "Now" } else { "Done" }.to_owned(), s.clone())
            })
            .collect();
        if let Some(next) = f.next.filter(|_| f.phase == FixPhase::Fixing) {
            out.push(("Next".to_owned(), next));
        }
        out
    };
    div()
        .named("ci-check-fix")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .margin_x(12.0)
        .margin_bottom(10.0)
        .padding(10.0)
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().bg_subtle)
        .text_size(12.0)
        .animation(motion::enter(0.18))
        .child(
            text_bound(move || match phase() {
                FixPhase::Fixing => "Agent is fixing this".to_owned(),
                FixPhase::Pushed => format!(
                    "Agent pushed a fix{}",
                    fix()
                        .commit
                        .map(|s| format!(" in {}", short_sha(&s)))
                        .unwrap_or_default()
                ),
                FixPhase::Failed => "Agent could not fix this".to_owned(),
            })
            .named("ci-check-fix-title")
            .font_weight(600),
        )
        .child(
            div()
                .role(Role::List)
                .aria_label("Fix steps")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .child(each(
                    steps,
                    |(_, s)| s.clone(),
                    move |row| {
                        let (when, what) = row.with_item(Clone::clone);
                        let now = when == "Now";
                        div()
                            .named("ci-check-fix-step")
                            .role(Role::ListItem)
                            .aria_label(format!("{when}: {what}"))
                            .display(Display::Flex)
                            .gap(8.0)
                            .child(
                                text_bound(move || row.with_item(|(w, _)| w.clone()))
                                    .width(36.0)
                                    .text_color(move || if now { c.get().fg } else { c.get().fg_subtle }),
                            )
                            .child(text(what))
                    },
                ))
                .child(show(
                    move || phase() == FixPhase::Failed,
                    move || {
                        let (ask, id) = (ask.clone(), id.clone());
                        let has_ask = ask.is_some();
                        div()
                            .named("ci-check-fix-error")
                            .role(Role::Alert)
                            .display(Display::Flex)
                            .align_items(Align::Start)
                            .gap(8.0)
                            .padding(8.0)
                            .radius(move || c.get().radius.sm)
                            .background(move || c.get().status.red.bg)
                            .child(text_bound(move || fix().error.unwrap_or_default()).flex_grow(1.0))
                            .child(show(
                                move || has_ask && can_act(),
                                move || {
                                    let (ask, id) = (ask.clone(), id.clone());
                                    outline("ci-check-fix-again")
                                        .on_click(move |_| {
                                            if let Some(f) = &ask {
                                                f.call(id.clone());
                                            }
                                        })
                                        .child(text("Try again"))
                                },
                            ))
                    },
                )),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_sort_first_and_the_headline_counts() {
        let p = CiChecksProps::new(vec![
            CiCheck::new("lint", CheckStatus::Passed),
            CiCheck::new("e2e", CheckStatus::Running),
            CiCheck::new("unit", CheckStatus::Failed),
        ]);
        let names: Vec<String> = p.sorted().into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["unit", "e2e", "lint"]);
        assert_eq!(p.headline(), "2 of 3 checks done, 1 failed");
        assert_eq!(
            CiChecksProps::new(vec![CiCheck::new("a", CheckStatus::Passed)]).headline(),
            "All 1 checks passed"
        );
    }
}
