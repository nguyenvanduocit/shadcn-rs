//! Deploy status: a deployment the agent started. Its status in words with a glyph, the environment, branch and
//! commit, each step with its time, a live log tail under the running step, the URL once ready, and Cancel,
//! Redeploy or a rollback confirmed in place. [`deploy_status_inline`] is the same data on one line for a chat
//! reply.
//!
//! The running step and a failed one open their log by themselves; the reader's own open or close wins after
//! that, per step, and is forgotten when the step leaves the data. The outcome (ready with its URL, failed,
//! cancelled) is said once through a polite live region; ticks and log lines are not. gui has no wall clock, so a
//! running time counts on from `elapsed_ms` (the time so far when these props were made).

use std::collections::BTreeMap;
use std::rc::Rc;

use gui::component::{Row, dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, FocusHandle, Icon, NamedKey, Role, Signal, div, icon, text, text_bound};

use shadcn::ShimmerExt;

use crate::code::glyphs;
use crate::code::parts::{announcer, card, chevron, copy_button, ghost, once_per, outline, short_sha, solid};
use crate::code::{TerminalProps, terminal};
use crate::hooks::{use_copy, use_elapsed};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a deploy is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DeployState {
    /// Waiting for a builder.
    #[default]
    Queued,
    /// Running its steps.
    Building,
    /// Live at its URL.
    Ready,
    /// A step failed.
    Failed,
    /// Stopped by someone.
    Canceled,
}

/// Where a step is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum StepStatus {
    /// Not started.
    #[default]
    Queued,
    /// Running.
    Running,
    /// Finished.
    Done,
    /// Failed.
    Failed,
    /// Stopped.
    Canceled,
    /// Not run.
    Skipped,
}

impl StepStatus {
    /// Its word, as a step's name is heard with it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Canceled => "canceled",
            Self::Skipped => "skipped",
        }
    }
}

/// Where it deploys to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DeployEnvironment {
    /// A preview of a branch.
    #[default]
    Preview,
    /// Production.
    Production,
}

impl DeployEnvironment {
    /// Its word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Preview => "Preview",
            Self::Production => "Production",
        }
    }
}

/// One step of a deploy.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct DeployStep {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Where it is.
    pub status: StepStatus,
    /// How long it took, once finished.
    pub duration_ms: Option<u64>,
    /// How long it had run when these props were made, while running.
    pub elapsed_ms: u64,
    /// Its output so far, ANSI colours and all.
    pub log: String,
}

impl DeployStep {
    setters!(
        id: String,
        name: String,
        status: StepStatus,
        duration_ms: Option<u64>,
        elapsed_ms: u64,
        log: String,
    );

    /// Step `id`, named `name`, at `status`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, status: StepStatus) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            status,
            ..Self::default()
        }
    }
}

/// What a rollback returns to.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PreviousDeploy {
    /// Its commit.
    pub commit: String,
    /// Its name, if not the short sha.
    pub label: Option<String>,
}

impl PreviousDeploy {
    /// The deploy of `commit`.
    #[must_use]
    pub fn new(commit: impl Into<String>) -> Self {
        Self {
            commit: commit.into(),
            label: None,
        }
    }

    /// Its name: the label or the short sha.
    #[must_use]
    pub fn name(&self) -> String {
        self.label.clone().unwrap_or_else(|| short_sha(&self.commit))
    }
}

/// A card, or plain inside a surface you have.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DeployStatusVariant {
    /// Its own card.
    #[default]
    Card,
    /// No border or fill.
    Plain,
}

/// What a deploy status shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DeployStatusProps {
    /// Where it is.
    pub status: DeployState,
    /// Preview or production.
    pub environment: DeployEnvironment,
    /// The commit's sha (seven characters show).
    pub commit: Option<String>,
    /// The commit's subject.
    pub commit_message: Option<String>,
    /// The branch.
    pub branch: Option<String>,
    /// Its steps.
    pub steps: Vec<DeployStep>,
    /// Where it is live, once ready.
    pub url: Option<String>,
    /// How long it had run when these props were made, while queued or building.
    pub elapsed_ms: u64,
    /// The total time; the steps' durations summed when none.
    pub duration_ms: Option<u64>,
    /// What broke and how to fix it, when failed.
    pub error_text: Option<String>,
    /// What a rollback returns to.
    pub previous_deploy: Option<PreviousDeploy>,
    /// A rollback is running.
    pub rolling_back: bool,
    /// Words that replace the header's label.
    pub title: Option<String>,
    /// The log tail's height cap.
    pub log_max_height: f32,
    /// A card or plain.
    pub variant: DeployStatusVariant,
}

impl Default for DeployStatusProps {
    fn default() -> Self {
        Self {
            status: DeployState::Queued,
            environment: DeployEnvironment::Preview,
            commit: None,
            commit_message: None,
            branch: None,
            steps: Vec::new(),
            url: None,
            elapsed_ms: 0,
            duration_ms: None,
            error_text: None,
            previous_deploy: None,
            rolling_back: false,
            title: None,
            log_max_height: 168.0,
            variant: DeployStatusVariant::Card,
        }
    }
}

impl DeployStatusProps {
    setters!(
        status: DeployState,
        environment: DeployEnvironment,
        commit: Option<String>,
        commit_message: Option<String>,
        branch: Option<String>,
        steps: Vec<DeployStep>,
        url: Option<String>,
        elapsed_ms: u64,
        duration_ms: Option<u64>,
        error_text: Option<String>,
        previous_deploy: Option<PreviousDeploy>,
        rolling_back: bool,
        title: Option<String>,
        log_max_height: f32,
        variant: DeployStatusVariant,
    );

    /// A deploy at `status`.
    #[must_use]
    pub fn new(status: DeployState) -> Self {
        Self {
            status,
            ..Self::default()
        }
    }

    /// The header's words: `Building preview`, `Deployed to production`, `Build failed`.
    #[must_use]
    pub fn label(&self) -> String {
        if let Some(t) = &self.title {
            return t.clone();
        }
        let prod = self.environment == DeployEnvironment::Production;
        match self.status {
            DeployState::Queued => if prod {
                "Production deploy queued"
            } else {
                "Preview deploy queued"
            }
            .to_owned(),
            DeployState::Building => if prod {
                "Building production"
            } else {
                "Building preview"
            }
            .to_owned(),
            DeployState::Ready => if prod {
                "Deployed to production"
            } else {
                "Preview ready"
            }
            .to_owned(),
            DeployState::Failed => self
                .steps
                .iter()
                .find(|s| s.status == StepStatus::Failed)
                .map_or_else(|| "Deploy failed".to_owned(), |s| format!("{} failed", s.name)),
            DeployState::Canceled => "Deploy canceled".to_owned(),
        }
    }

    /// The total time when finished: the given one, or the steps' durations summed.
    #[must_use]
    pub fn total_ms(&self) -> Option<u64> {
        self.duration_ms.or_else(|| {
            let done: Vec<u64> = self.steps.iter().filter_map(|s| s.duration_ms).collect();
            (!done.is_empty()).then(|| done.iter().fold(0_u64, |a, d| a.saturating_add(*d)))
        })
    }

    /// What the live region says once: the outcome, or nothing while it runs.
    #[must_use]
    pub fn outcome(&self) -> String {
        match self.status {
            DeployState::Ready => match &self.url {
                Some(u) => format!("{} at {}", self.label(), bare(u)),
                None => self.label(),
            },
            DeployState::Failed | DeployState::Canceled => self.label(),
            _ => String::new(),
        }
    }

    fn live(&self) -> bool {
        matches!(self.status, DeployState::Queued | DeployState::Building)
    }
}

/// A URL without its scheme.
fn bare(url: &str) -> &str {
    url.split_once("://").map_or(url, |(_, rest)| rest)
}

/// Seconds as a deploy shows them: `46 s`, `2m 05s`.
#[must_use]
pub fn format_seconds(s: u64) -> String {
    if s < 60 {
        format!("{s} s")
    } else {
        format!("{}m {:02}s", s / 60, s % 60)
    }
}

/// A deploy status being built.
#[must_use]
pub struct DeployStatus {
    props: Value<DeployStatusProps>,
    on_cancel: Option<Callback<()>>,
    on_retry: Option<Callback<()>>,
    on_rollback: Option<Callback<PreviousDeploy>>,
    on_open: Option<Callback<String>>,
    actions: Option<Rc<dyn Fn() -> Element>>,
}

/// A deploy status showing `props` (a value, or a closure that reads the deploy as it changes).
pub fn deploy_status<M>(props: impl IntoValue<DeployStatusProps, M>) -> DeployStatus {
    DeployStatus {
        props: props.into_value(),
        on_cancel: None,
        on_retry: None,
        on_rollback: None,
        on_open: None,
        actions: None,
    }
}

impl DeployStatus {
    /// Shows Cancel deploy while queued or building.
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Callback::new(move |()| f()));
        self
    }

    /// Shows Redeploy after a failure or a cancel.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Offers a rollback (with `previous_deploy`) on a failed deploy or a ready production one; called after
    /// the confirm.
    pub fn on_rollback(mut self, f: impl Fn(PreviousDeploy) + 'static) -> Self {
        self.on_rollback = Some(Callback::new(f));
        self
    }

    /// Hears Open pressed, with the URL.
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

/// The glyph of a deploy or step, in its tint: a dashed circle, a spinner, a check, a cross or a stop.
fn mark(c: ChatcnHandle, name: &'static str, s: impl Fn() -> StepStatus + Copy + 'static, size: f32) -> Div {
    div()
        .named(name)
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .size(size)
        .flex_shrink(0.0)
        .icon_size(size)
        .text_color(move || {
            let t = c.get();
            match s() {
                StepStatus::Running => t.status.blue.fg,
                StepStatus::Done => t.status.green.fg,
                StepStatus::Failed => t.status.red.fg,
                _ => t.fg_subtle,
            }
        })
        .child(dynamic_view(s, move |s| {
            let el = match s {
                StepStatus::Queued => icon(Icon::CircleDashed).into_element(),
                StepStatus::Running => shadcn::spinner().size(size).into_element(),
                StepStatus::Done => icon(Icon::CircleCheck).into_element(),
                StepStatus::Failed => icon(Icon::CircleX).into_element(),
                StepStatus::Canceled => icon(glyphs::circle_stop()).into_element(),
                StepStatus::Skipped => icon(Icon::Minus).into_element(),
            };
            div().animation(motion::swap_in(0.9)).child(el)
        }))
}

/// A deploy state as a step's glyph.
const fn as_step(s: DeployState) -> StepStatus {
    match s {
        DeployState::Queued => StepStatus::Queued,
        DeployState::Building => StepStatus::Running,
        DeployState::Ready => StepStatus::Done,
        DeployState::Failed => StepStatus::Failed,
        DeployState::Canceled => StepStatus::Canceled,
    }
}

/// The deploy's state behind its parts. `Copy`.
#[derive(Clone, Copy)]
struct Deploy {
    c: ChatcnHandle,
    data: Computed<DeployStatusProps>,
    /// The reader's own open or close, per step id.
    opened: Signal<BTreeMap<String, bool>>,
}

impl IntoElement for DeployStatus {
    fn into_element(self) -> Element {
        let Self {
            props,
            on_cancel,
            on_retry,
            on_rollback,
            on_open,
            actions,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let source = props.clone();
            let data = Computed::new(move || crate::read(&props));
            let d = Deploy {
                c,
                data,
                opened: Signal::new(BTreeMap::new()),
            };
            // Forget the reader's choices for steps that left.
            let _prune = gui::watch(
                move || data.with(|p| p.steps.iter().map(|s| s.id.clone()).collect::<Vec<_>>()),
                move |ids, _| {
                    if d.opened.with_untracked(|o| o.keys().any(|k| !ids.contains(k))) {
                        d.opened.update(|o| o.retain(|k, _| ids.contains(k)));
                    }
                },
            );
            let status = move || data.with(|p| p.status);
            let live = use_elapsed(move || data.with(DeployStatusProps::live));
            let plain = move || data.with(|p| p.variant) == DeployStatusVariant::Plain;
            let copier = use_copy();
            card(c, "deploy-status")
                .role(Role::Group)
                .aria_label(move || Some(data.with(DeployStatusProps::label)))
                .border(move || if plain() { 0.0 } else { 1.0 })
                .background(move || (!plain()).then(|| c.get().card))
                .child(announcer("deploy-status-said", move || {
                    data.with(DeployStatusProps::outcome)
                }))
                .child(
                    div()
                        .named("deploy-status-header")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(4.0)
                        .padding_x(16.0)
                        .padding_top(14.0)
                        .padding_bottom(8.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(10.0)
                                .child(mark(c, "deploy-status-mark", move || as_step(status()), 16.0))
                                .child(
                                    div().flex_grow(1.0).min_width(0.0).child(
                                        show(
                                            move || status() == DeployState::Building,
                                            move || label_text(d).shimmer(motion::shimmer()),
                                        )
                                        .or_else(move || label_text(d)),
                                    ),
                                )
                                .child(
                                    text_bound(move || {
                                        data.with(|p| {
                                            if p.live() {
                                                format_seconds((p.elapsed_ms / 1_000).saturating_add(live.seconds()))
                                            } else {
                                                p.total_ms().map(|ms| format_seconds(ms / 1_000)).unwrap_or_default()
                                            }
                                        })
                                    })
                                    .named("deploy-status-time")
                                    .text_size(12.0)
                                    .tabular_nums(true)
                                    .text_color(move || c.get().fg_subtle),
                                ),
                        )
                        .child(meta(d)),
                )
                .child(show(
                    move || data.with(|p| !p.steps.is_empty()),
                    move || {
                        div()
                            .named("deploy-status-steps")
                            .role(Role::List)
                            .aria_label("Steps")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .padding_x(8.0)
                            .child(each(
                                move || data.with(|p| p.steps.clone()),
                                |s: &DeployStep| s.id.clone(),
                                move |row| once::component(move || step_row(d, row)).into_element(),
                            ))
                    },
                ))
                .child(show(
                    move || status() == DeployState::Ready && data.with(|p| p.url.is_some()),
                    move || {
                        let open = on_open.clone();
                        let url = move || data.with(|p| p.url.clone().unwrap_or_default());
                        div()
                            .named("deploy-status-url")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .margin_x(16.0)
                            .margin_y(8.0)
                            .padding_left(10.0)
                            .padding_right(4.0)
                            .height(32.0)
                            .radius(move || c.get().radius.md)
                            .background(move || c.get().inset)
                            .child(
                                icon(Icon::Globe)
                                    .size(13.0)
                                    .aria_hidden(true)
                                    .text_color(move || c.get().status.green.fg),
                            )
                            .child(
                                text_bound(move || bare(&url()).to_owned())
                                    .font_family(move || c.mono())
                                    .text_size(12.0)
                                    .flex_grow(1.0)
                                    .min_width(0.0)
                                    .truncate(true)
                                    .nowrap(true),
                            )
                            .child(copy_button(
                                c,
                                "deploy-status-copy",
                                copier,
                                || "Copy URL".to_owned(),
                                url,
                            ))
                            .child(
                                ghost("deploy-status-open")
                                    .role(Role::Link)
                                    .aria_label("Open deploy in a new tab")
                                    .child(text("Open"))
                                    .child(icon(Icon::ArrowUpRight).size(12.0))
                                    .on_click(move |_| {
                                        if let Some(f) = &open {
                                            let _ = f.call(url());
                                        }
                                    }),
                            )
                    },
                ))
                .child(show(
                    move || status() == DeployState::Failed && data.with(|p| p.error_text.is_some()),
                    move || {
                        div()
                            .named("deploy-status-error")
                            .role(Role::Alert)
                            .margin_x(12.0)
                            .margin_y(8.0)
                            .padding_x(12.0)
                            .padding_y(10.0)
                            .radius(move || c.get().radius.md)
                            .background(move || c.get().status.red.bg)
                            .text_size(13.0)
                            .line_height(20.0)
                            .child(text_bound(move || {
                                data.with(|p| p.error_text.clone().unwrap_or_default())
                            }))
                    },
                ))
                .child(footer(d, source, on_cancel, on_retry, on_rollback, actions))
        })
        .into_element()
    }
}

/// The header's words, red when failed.
fn label_text(d: Deploy) -> gui::Text {
    let (c, data) = (d.c, d.data);
    text_bound(move || data.with(DeployStatusProps::label))
        .named("deploy-status-label")
        .text_size(13.0)
        .font_weight(500)
        .truncate(true)
        .nowrap(true)
        .text_color(move || {
            let t = c.get();
            match data.with(|p| p.status) {
                DeployState::Failed => t.status.red.fg,
                _ => t.fg,
            }
        })
}

/// Environment, branch, commit and its subject.
fn meta(d: Deploy) -> Div {
    let (c, data) = (d.c, d.data);
    div()
        .named("deploy-status-meta")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .padding_left(26.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(text_bound(move || data.with(|p| p.environment.word().to_owned())))
        .child(show(
            move || data.with(|p| p.branch.is_some()),
            move || {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .child(icon(Icon::GitBranch).size(12.0).aria_hidden(true))
                    .child(
                        text_bound(move || data.with(|p| p.branch.clone().unwrap_or_default()))
                            .font_family(move || c.mono())
                            .truncate(true)
                            .nowrap(true),
                    )
            },
        ))
        .child(show(
            move || data.with(|p| p.commit.is_some()),
            move || {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .min_width(0.0)
                    .child(icon(Icon::GitCommitHorizontal).size(12.0).aria_hidden(true))
                    .child(
                        text_bound(move || data.with(|p| short_sha(p.commit.as_deref().unwrap_or_default())))
                            .named("deploy-status-commit")
                            .font_family(move || c.mono()),
                    )
                    .child(
                        text_bound(move || data.with(|p| p.commit_message.clone().unwrap_or_default()))
                            .text_color(move || c.get().fg_subtle)
                            .truncate(true)
                            .nowrap(true)
                            .min_width(0.0),
                    )
            },
        ))
}

/// One step: a button with its glyph, name and time that opens its log, and the log under it.
fn step_row(d: Deploy, row: Row<DeployStep, String>) -> Div {
    let c = d.c;
    let st = move || row.with_item(|s| s.status);
    let has_log = move || row.with_item(|s| !s.log.is_empty());
    let open = move || {
        let auto = matches!(st(), StepStatus::Running | StepStatus::Failed);
        has_log()
            && row
                .with_item(|s| d.opened.with(|o| o.get(&s.id).copied()))
                .unwrap_or(auto)
    };
    let up = use_elapsed(move || st() == StepStatus::Running);
    let i = Interaction::new();
    let quiet = move || matches!(st(), StepStatus::Queued | StepStatus::Skipped | StepStatus::Canceled);
    div()
        .named("deploy-step")
        .role(Role::ListItem)
        .child(
            div()
                .named("deploy-step-button")
                .role(Role::Button)
                .interaction(i)
                .focusable()
                .tab_stop(has_log)
                .aria_label(move || Some(row.with_item(|s| format!("{}, {}", s.name, s.status.word()))))
                .aria_expanded(move || has_log().then(open))
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(10.0)
                .min_height(32.0)
                .padding_x(8.0)
                .radius(move || c.get().radius.md)
                .cursor(move || if has_log() { Cursor::Pointer } else { Cursor::Default })
                .background(move || (i.hovered() && has_log()).then(|| c.get().fill))
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| toggle(d, row, open()))
                .on_key_down(move |ev| {
                    if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                        toggle(d, row, open());
                        true
                    } else {
                        false
                    }
                })
                .child(mark(c, "deploy-step-mark", st, 15.0))
                .child(
                    text_bound(move || row.with_item(|s| s.name.clone()))
                        .text_size(13.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .truncate(true)
                        .nowrap(true)
                        .text_color(move || if quiet() { c.get().fg_subtle } else { c.get().fg }),
                )
                .child(
                    text_bound(move || {
                        row.with_item(|s| match s.status {
                            StepStatus::Running => format_seconds((s.elapsed_ms / 1_000).saturating_add(up.seconds())),
                            StepStatus::Skipped => "Skipped".to_owned(),
                            _ => s.duration_ms.map(|ms| format_seconds(ms / 1_000)).unwrap_or_default(),
                        })
                    })
                    .named("deploy-step-time")
                    .text_size(12.0)
                    .tabular_nums(true)
                    .text_color(move || match st() {
                        StepStatus::Failed => c.get().status.red.fg,
                        _ => c.get().fg_subtle,
                    }),
                )
                .child(div().width(14.0).flex_shrink(0.0).child(show(has_log, move || {
                    chevron(c, open).rotate(move || if open() { 270.0 } else { 90.0 })
                }))),
        )
        .child(show(open, move || {
            div()
                .named("deploy-step-log")
                .role(Role::Region)
                .aria_label(move || Some(row.with_item(|s| format!("{} log", s.name))))
                .margin_left(30.0)
                .margin_right(8.0)
                .margin_bottom(6.0)
                .radius(move || c.get().radius.md)
                .overflow(Overflow::Hidden)
                .animation(motion::enter(motion::DISCLOSE))
                .child(terminal(move || {
                    row.with_item(|s| {
                        TerminalProps::new("", s.log.clone())
                            .hide_header(true)
                            .running(s.status == StepStatus::Running)
                            .max_height(d.data.with(|p| p.log_max_height))
                    })
                }))
        }))
}

fn toggle(d: Deploy, row: Row<DeployStep, String>, now: bool) {
    let id = row.key();
    d.opened.update(|o| {
        o.insert(id, !now);
    });
}

/// Cancel deploy, Redeploy, and the rollback with its confirm in place.
fn footer(
    d: Deploy,
    source: Value<DeployStatusProps>,
    on_cancel: Option<Callback<()>>,
    on_retry: Option<Callback<()>>,
    on_rollback: Option<Callback<PreviousDeploy>>,
    actions: Option<Rc<dyn Fn() -> Element>>,
) -> Div {
    let (c, data) = (d.c, d.data);
    let status = move || data.with(|p| p.status);
    let (has_cancel, has_retry, has_rollback) = (on_cancel.is_some(), on_retry.is_some(), on_rollback.is_some());
    let can_cancel = move || has_cancel && matches!(status(), DeployState::Queued | DeployState::Building);
    let can_retry = move || has_retry && matches!(status(), DeployState::Failed | DeployState::Canceled);
    let can_rollback = move || {
        has_rollback
            && data.with(|p| {
                p.previous_deploy.is_some()
                    && (p.status == DeployState::Failed
                        || (p.status == DeployState::Ready && p.environment == DeployEnvironment::Production))
            })
    };
    let has_actions = actions.is_some();
    let confirming = Signal::new(false);
    let back = FocusHandle::new();
    let _gone = gui::watch(can_rollback, move |on, _| {
        if !*on {
            confirming.set(false);
        }
    });
    let any = move || can_cancel() || can_retry() || can_rollback() || has_actions;
    // Cancel, Redeploy and Roll back report once per deploy state: the host answers by moving the status, the
    // commit, the previous deploy or `rolling_back`; a press before that is the same request.
    let deploy = move || data.with(|p| (p.status, p.commit.clone(), p.previous_deploy.clone(), p.rolling_back));
    let (cancel_sent, retry_sent, rollback_sent) = (once_per(deploy), once_per(deploy), once_per(deploy));
    div().child(show(any, move || {
        let (cancel, retry, rollback, actions) = (
            on_cancel.clone(),
            on_retry.clone(),
            on_rollback.clone(),
            actions.clone(),
        );
        let source = source.clone();
        div()
            .named("deploy-status-footer")
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .padding_x(12.0)
            .padding_y(8.0)
            .border_top(1.0)
            .border_color(move || c.get().border)
            .children(actions.as_ref().map(|f| f()))
            .child(
                show(
                    move || confirming.get() && can_rollback(),
                    move || {
                        let rollback = rollback.clone();
                        let source = source.clone();
                        let first = FocusHandle::new();
                        gui::on_mounted(move || first.focus());
                        let close = move || {
                            confirming.set(false);
                            back.focus();
                        };
                        let target = move || {
                            data.with(|p| p.previous_deploy.as_ref().map(PreviousDeploy::name).unwrap_or_default())
                        };
                        div()
                            .named("deploy-status-confirm")
                            .role(Role::Group)
                            .aria_label("Confirm rollback")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .flex_grow(1.0)
                            .on_key_down(move |ev| {
                                if ev.is(NamedKey::Escape) {
                                    close();
                                    true
                                } else {
                                    false
                                }
                            })
                            .child(
                                text_bound(move || format!("Roll back to {}?", target()))
                                    .text_size(12.0)
                                    .flex_grow(1.0),
                            )
                            .child(
                                outline("deploy-status-confirm-cancel")
                                    .track_focus(first)
                                    .aria_label("Cancel rollback")
                                    .child(text("Cancel"))
                                    .on_click(move |_| close()),
                            )
                            .child(
                                solid("deploy-status-confirm-rollback")
                                    .aria_label(move || Some(format!("Roll back to {}", target())))
                                    .child(text("Roll back"))
                                    .on_click(move |_| {
                                        confirming.set(false);
                                        let prev = crate::read(&source).previous_deploy;
                                        if let (Some(f), Some(prev)) = (&rollback, prev)
                                            && rollback_sent.take()
                                        {
                                            let _ = f.call(prev);
                                        }
                                    }),
                            )
                    },
                )
                .or_else(move || {
                    let (cancel, retry) = (cancel.clone(), retry.clone());
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .flex_grow(1.0)
                        .child(show(can_rollback, move || {
                            let rolling = move || data.with(|p| p.rolling_back);
                            ghost("deploy-status-rollback")
                                .track_focus(back)
                                .unavailable(move || rolling() || rollback_sent.sent())
                                .aria_label(move || {
                                    Some(data.with(|p| {
                                        format!(
                                            "Roll back to {}",
                                            p.previous_deploy.as_ref().map(PreviousDeploy::name).unwrap_or_default()
                                        )
                                    }))
                                })
                                .on_click(move |_| {
                                    if !rolling() && !rollback_sent.sent() {
                                        confirming.set(true);
                                    }
                                })
                                .child(dynamic_view(rolling, |r| {
                                    if *r {
                                        shadcn::spinner().size(12.0).into_element()
                                    } else {
                                        icon(glyphs::undo()).size(12.0).into_element()
                                    }
                                }))
                                .child(text_bound(move || {
                                    if rolling() {
                                        "Rolling back to".to_owned()
                                    } else {
                                        "Roll back to".to_owned()
                                    }
                                }))
                                .child(
                                    text_bound(move || {
                                        data.with(|p| {
                                            p.previous_deploy.as_ref().map(PreviousDeploy::name).unwrap_or_default()
                                        })
                                    })
                                    .font_family(move || c.mono()),
                                )
                        }))
                        .child(div().flex_grow(1.0))
                        .child(show(can_cancel, move || {
                            let cancel = cancel.clone();
                            outline("deploy-status-cancel")
                                .aria_label("Cancel deploy")
                                .child(text("Cancel deploy"))
                                .unavailable(move || cancel_sent.sent())
                                .on_click(move |_| {
                                    if let Some(f) = &cancel
                                        && cancel_sent.take()
                                    {
                                        let _ = f.call(());
                                    }
                                })
                        }))
                        .child(show(can_retry, move || {
                            let retry = retry.clone();
                            solid("deploy-status-retry")
                                .aria_label("Redeploy")
                                .child(icon(Icon::RotateCcw).size(12.0))
                                .child(text("Redeploy"))
                                .unavailable(move || retry_sent.sent())
                                .on_click(move |_| {
                                    if let Some(f) = &retry
                                        && retry_sent.take()
                                    {
                                        let _ = f.call(());
                                    }
                                })
                        }))
                }),
            )
    }))
}

// --- inline -----------------------------------------------------------------------------------------------------

/// A one-line deploy status being built.
#[must_use]
pub struct DeployStatusInline {
    props: Value<DeployStatusProps>,
    on_retry: Option<Callback<()>>,
    on_open_details: Option<Callback<()>>,
    on_open: Option<Callback<String>>,
}

/// One line for a chat reply: the status, a live counter or the URL, and Open or Redeploy.
pub fn deploy_status_inline<M>(props: impl IntoValue<DeployStatusProps, M>) -> DeployStatusInline {
    DeployStatusInline {
        props: props.into_value(),
        on_retry: None,
        on_open_details: None,
        on_open: None,
    }
}

impl DeployStatusInline {
    /// Shows a Redeploy icon button on failures.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Makes the label a button (to open the pipeline).
    pub fn on_open_details(mut self, f: impl Fn() + 'static) -> Self {
        self.on_open_details = Some(Callback::new(move |()| f()));
        self
    }

    /// Hears Open pressed, with the URL.
    pub fn on_open(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open = Some(Callback::new(f));
        self
    }
}

impl IntoElement for DeployStatusInline {
    fn into_element(self) -> Element {
        let Self {
            props,
            on_retry,
            on_open_details,
            on_open,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let status = move || data.with(|p| p.status);
            let live = use_elapsed(move || data.with(DeployStatusProps::live));
            let label = move || {
                data.with(|p| {
                    if p.title.is_none() && p.status == DeployState::Building {
                        p.steps
                            .iter()
                            .find(|s| s.status == StepStatus::Running)
                            .map_or_else(|| p.label(), |s| s.name.clone())
                    } else {
                        p.label()
                    }
                })
            };
            let has_details = on_open_details.is_some();
            let has_retry = on_retry.is_some();
            div()
                .named("deploy-inline")
                .role(Role::Group)
                .aria_label(move || Some(label()))
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .height(32.0)
                .padding_x(10.0)
                .radius(move || c.get().radius.lg)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .text_size(13.0)
                .child(announcer("deploy-inline-said", move || {
                    data.with(DeployStatusProps::outcome)
                }))
                .child(mark(c, "deploy-inline-mark", move || as_step(status()), 14.0))
                .child(
                    show(
                        move || has_details,
                        move || {
                            let f = on_open_details.clone();
                            div()
                                .named("deploy-inline-details")
                                .role(Role::Button)
                                .focusable()
                                .cursor(Cursor::Pointer)
                                .underline(true)
                                .child(text_bound(label))
                                .on_click(move |_| {
                                    if let Some(f) = &f {
                                        let _ = f.call(());
                                    }
                                })
                        },
                    )
                    .or_else(move || text_bound(label).named("deploy-inline-label").font_weight(500)),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| match p.status {
                            DeployState::Building | DeployState::Queued => {
                                format_seconds((p.elapsed_ms / 1_000).saturating_add(live.seconds()))
                            }
                            DeployState::Ready => p.url.as_deref().map(bare).unwrap_or_default().to_owned(),
                            _ => String::new(),
                        })
                    })
                    .named("deploy-inline-detail")
                    .tabular_nums(true)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
                    .truncate(true)
                    .nowrap(true)
                    .min_width(0.0),
                )
                .child(div().flex_grow(1.0))
                .child(show(
                    move || status() == DeployState::Ready && data.with(|p| p.url.is_some()),
                    move || {
                        let open = on_open.clone();
                        ghost("deploy-inline-open")
                            .role(Role::Link)
                            .aria_label("Open deploy in a new tab")
                            .child(text("Open"))
                            .child(icon(Icon::ArrowUpRight).size(12.0))
                            .on_click(move |_| {
                                if let (Some(f), Some(u)) = (&open, data.with_untracked(|p| p.url.clone())) {
                                    let _ = f.call(u);
                                }
                            })
                    },
                ))
                .child(show(
                    move || has_retry && status() == DeployState::Failed,
                    move || {
                        let retry = on_retry.clone();
                        // One redeploy per failure: the host answers by moving the status or the commit.
                        let sent = once_per(move || data.with(|p| (p.status, p.commit.clone())));
                        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::IconXs)
                            .named("deploy-inline-retry")
                            .into_div()
                            .aria_label("Redeploy")
                            .unavailable(move || sent.sent())
                            .child(icon(Icon::RotateCcw).size(13.0))
                            .on_click(move |_| {
                                if let Some(f) = &retry
                                    && sent.take()
                                {
                                    let _ = f.call(());
                                }
                            })
                    },
                ))
        })
        .into_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_names_the_environment_and_the_failed_step() {
        let p = DeployStatusProps::new(DeployState::Failed).steps(vec![
            DeployStep::new("install", "Install dependencies", StepStatus::Done).duration_ms(Some(14_200)),
            DeployStep::new("build", "Build", StepStatus::Failed).duration_ms(Some(32_000)),
        ]);
        assert_eq!(p.label(), "Build failed");
        assert_eq!(p.total_ms(), Some(46_200));
        let ready = DeployStatusProps::new(DeployState::Ready)
            .environment(DeployEnvironment::Production)
            .url(Some("https://console.example.dev".to_owned()));
        assert_eq!(ready.outcome(), "Deployed to production at console.example.dev");
        assert_eq!(format_seconds(46), "46 s");
        assert_eq!(format_seconds(125), "2m 05s");
    }
}
