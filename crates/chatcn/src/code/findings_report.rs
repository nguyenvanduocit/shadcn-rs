//! Findings report: the bugs and security findings of a review, grouped by severity. Severity is four rising bars
//! filled up to its level, so the order reads without colour; the tint only confirms it. The strip on top counts
//! the open findings per severity and is the filter (toggle buttons). Opening a finding shows the code with its
//! line marked, the steps that reproduce it and Fix, Dismiss (with a reason) and Open file; once fixed its
//! `fix_patch` replaces the excerpt as a diff. A failed fix is an alert that says what to do next.
//!
//! Each severity group is a labelled section and every row starts with its severity in words. An opened finding
//! fades in over 180 ms and the chevron turns in 150 ms; nothing moves when the filter changes.

use std::collections::BTreeSet;

use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Div, Element, Icon, Model, NamedKey, Role, Signal, div, icon, text, text_bound};

use crate::code::parts::{announcer, bar, card, chevron, ghost, outline, pressed, solid};
use crate::code::{DiffTone, DiffViewerProps, diff_viewer, glyphs};
use crate::motion;
use crate::theme::{ChatcnHandle, ChatcnTokens, StatusTone, use_chatcn};

/// How bad a finding is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Severity {
    /// Fix now.
    Critical,
    /// Fix soon.
    High,
    /// Worth fixing.
    Medium,
    /// Minor.
    Low,
}

impl Severity {
    /// All four, worst first.
    pub const ALL: [Self; 4] = [Self::Critical, Self::High, Self::Medium, Self::Low];

    /// Its word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Critical => "Critical",
            Self::High => "High",
            Self::Medium => "Medium",
            Self::Low => "Low",
        }
    }

    /// How many of the four bars it fills.
    #[must_use]
    pub const fn level(self) -> usize {
        match self {
            Self::Critical => 4,
            Self::High => 3,
            Self::Medium => 2,
            Self::Low => 1,
        }
    }

    fn tone(self, t: &ChatcnTokens) -> StatusTone {
        match self {
            Self::Critical | Self::High => t.status.red,
            Self::Medium => t.status.amber,
            Self::Low => t.status.blue,
        }
    }
}

/// What kind of finding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum FindingKind {
    /// A bug.
    #[default]
    Bug,
    /// A security hole.
    Security,
    /// Slow code.
    Performance,
}

impl FindingKind {
    /// Its word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Bug => "Bug",
            Self::Security => "Security",
            Self::Performance => "Performance",
        }
    }
}

/// Where a finding is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum FindingStatus {
    /// Open.
    #[default]
    Open,
    /// The agent is fixing it.
    Fixing,
    /// Fixed.
    Fixed,
    /// The fix failed; `fix_error` says why.
    FixFailed,
    /// Dismissed with a reason.
    Dismissed,
}

/// A finding.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Finding {
    /// Its id.
    pub id: String,
    /// What is wrong.
    pub title: String,
    /// How bad.
    pub severity: Severity,
    /// What kind.
    pub kind: FindingKind,
    /// The file.
    pub file: String,
    /// The line, from 1.
    pub line: usize,
    /// The code around the line.
    pub code: Option<String>,
    /// The number of the code's first line.
    pub code_start: usize,
    /// The steps or command that reproduce it.
    pub repro: Option<String>,
    /// The fix, as a unified diff, once fixed.
    pub fix_patch: Option<String>,
    /// Where it is.
    pub status: FindingStatus,
    /// Why the fix failed and what to do next.
    pub fix_error: Option<String>,
    /// Why it was dismissed.
    pub dismiss_reason: Option<String>,
}

impl Finding {
    setters!(
        id: String,
        title: String,
        severity: Severity,
        kind: FindingKind,
        file: String,
        line: usize,
        code: Option<String>,
        code_start: usize,
        repro: Option<String>,
        fix_patch: Option<String>,
        status: FindingStatus,
        fix_error: Option<String>,
        dismiss_reason: Option<String>,
    );

    /// Finding `id`, `title`, of `severity`, at `file`:`line`.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        severity: Severity,
        file: impl Into<String>,
        line: usize,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            severity,
            kind: FindingKind::Bug,
            file: file.into(),
            line,
            code: None,
            code_start: 1,
            repro: None,
            fix_patch: None,
            status: FindingStatus::Open,
            fix_error: None,
            dismiss_reason: None,
        }
    }

    /// Whether it is fixed or dismissed.
    #[must_use]
    pub const fn resolved(&self) -> bool {
        matches!(self.status, FindingStatus::Fixed | FindingStatus::Dismissed)
    }

    /// How a screen reader hears its row: severity first.
    #[must_use]
    pub fn said(&self) -> String {
        let state = match self.status {
            FindingStatus::Open => "",
            FindingStatus::Fixing => ", fixing",
            FindingStatus::Fixed => ", fixed",
            FindingStatus::FixFailed => ", fix failed",
            FindingStatus::Dismissed => ", dismissed",
        };
        format!(
            "{}. {}: {}, {} line {}{state}",
            self.severity.word(),
            self.kind.word(),
            self.title,
            self.file,
            self.line
        )
    }
}

/// Where the scan is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ScanStatus {
    /// Done.
    #[default]
    Idle,
    /// Nothing yet.
    Loading,
    /// Findings still arriving.
    Scanning,
    /// The scan broke.
    Error,
}

/// What the list shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct FindingsFilter {
    /// The severities shown; all when empty.
    pub severities: Vec<Severity>,
    /// Fixed and dismissed findings show too.
    pub resolved: bool,
}

impl FindingsFilter {
    setters!(severities: Vec<Severity>, resolved: bool);

    /// Whether `f` shows.
    #[must_use]
    pub fn admits(&self, f: &Finding) -> bool {
        (self.severities.is_empty() || self.severities.contains(&f.severity)) && (self.resolved || !f.resolved())
    }
}

/// What a findings report shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct FindingsReportProps {
    /// Its title.
    pub title: String,
    /// The findings.
    pub findings: Vec<Finding>,
    /// Where the scan is.
    pub status: ScanStatus,
    /// Files read so far and the total, while scanning.
    pub scanned: Option<(usize, usize)>,
    /// What broke and how to fix it.
    pub error: Option<String>,
    /// The reasons Dismiss offers.
    pub dismiss_reasons: Vec<String>,
}

impl FindingsReportProps {
    setters!(
        title: String,
        findings: Vec<Finding>,
        status: ScanStatus,
        scanned: Option<(usize, usize)>,
        error: Option<String>,
        dismiss_reasons: Vec<String>,
    );

    /// A report titled `title` of `findings`.
    #[must_use]
    pub fn new(title: impl Into<String>, findings: Vec<Finding>) -> Self {
        Self {
            title: title.into(),
            findings,
            dismiss_reasons: vec![
                "False positive".to_owned(),
                "Won't fix".to_owned(),
                "Accepted risk".to_owned(),
            ],
            ..Self::default()
        }
    }

    /// Open findings of `s`.
    #[must_use]
    pub fn open_count(&self, s: Severity) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == s && !f.resolved())
            .count()
    }

    /// The headline: what the scan found so far.
    #[must_use]
    pub fn headline(&self) -> String {
        let open = self.findings.iter().filter(|f| !f.resolved()).count();
        match self.status {
            ScanStatus::Loading => "Loading findings".to_owned(),
            ScanStatus::Error => "The scan failed".to_owned(),
            ScanStatus::Scanning => match self.scanned {
                Some((d, t)) => format!("Scanning, {d} of {t} files, {open} found"),
                None => format!("Scanning, {open} found"),
            },
            ScanStatus::Idle if self.findings.is_empty() => "No findings".to_owned(),
            ScanStatus::Idle if open == 1 => "1 open finding".to_owned(),
            ScanStatus::Idle => format!("{open} open findings"),
        }
    }
}

/// A findings report being built.
#[must_use]
pub struct FindingsReport {
    props: Value<FindingsReportProps>,
    filter: Bind<FindingsFilter>,
    default_open: Option<String>,
    on_fix: Option<Callback<String>>,
    on_dismiss: Option<Callback<(String, String)>>,
    on_reopen: Option<Callback<String>>,
    on_open_file: Option<Callback<(String, usize)>>,
    on_retry: Option<Callback<()>>,
}

/// A findings report showing `props`.
pub fn findings_report<M>(props: impl IntoValue<FindingsReportProps, M>) -> FindingsReport {
    FindingsReport {
        props: props.into_value(),
        filter: Bind::default_value(FindingsFilter::default()),
        default_open: None,
        on_fix: None,
        on_dismiss: None,
        on_reopen: None,
        on_open_file: None,
        on_retry: None,
    }
}

impl FindingsReport {
    /// The filter is the caller's, both ways.
    pub fn filter(mut self, model: impl Into<Model<FindingsFilter>>) -> Self {
        self.filter = self.filter.with_model(model);
        self
    }

    /// The filter it starts with.
    pub fn default_filter(mut self, f: FindingsFilter) -> Self {
        self.filter = self.filter.with_default(f);
        self
    }

    /// Hears the filter change.
    pub fn on_filter_change(mut self, f: impl Into<Callback<FindingsFilter>>) -> Self {
        self.filter = self.filter.on_change(f);
        self
    }

    /// The finding open at first.
    pub fn default_open_id(mut self, id: impl Into<String>) -> Self {
        self.default_open = Some(id.into());
        self
    }

    /// Shows Fix; hears its id. Report the outcome through the finding's status.
    pub fn on_fix(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_fix = Some(Callback::new(f));
        self
    }

    /// Shows Dismiss; hears the id and the reason.
    pub fn on_dismiss(mut self, f: impl Fn(String, String) + 'static) -> Self {
        self.on_dismiss = Some(Callback::new(move |(id, why)| f(id, why)));
        self
    }

    /// Shows Reopen on resolved findings.
    pub fn on_reopen(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_reopen = Some(Callback::new(f));
        self
    }

    /// Shows Open file; hears the file and the line.
    pub fn on_open_file(mut self, f: impl Fn(String, usize) + 'static) -> Self {
        self.on_open_file = Some(Callback::new(move |(file, line)| f(file, line)));
        self
    }

    /// Shows Try again on a broken scan.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// The four bars of a severity, filled up to its level. Decorative: the word says it.
fn severity_bars(c: ChatcnHandle, s: Severity) -> Div {
    (1..=4_usize).fold(
        div()
            .named("severity-bars")
            .aria_hidden(true)
            .display(Display::Flex)
            .align_items(Align::End)
            .gap(1.0)
            .flex_shrink(0.0),
        move |row, i| {
            let h = f32::from(u8::try_from(i).unwrap_or(4)) * 3.0 + 2.0;
            row.child(div().width(3.0).height(h).radius(1.0).background(move || {
                let t = c.get();
                if i <= s.level() { s.tone(&t).fg } else { t.fill_active }
            }))
        },
    )
}

/// Callbacks a row may show.
#[derive(Clone)]
struct Actions {
    fix: Option<Callback<String>>,
    dismiss: Option<Callback<(String, String)>>,
    reopen: Option<Callback<String>>,
    open_file: Option<Callback<(String, usize)>>,
}

impl IntoElement for FindingsReport {
    fn into_element(self) -> Element {
        let Self {
            props,
            filter,
            default_open,
            on_fix,
            on_dismiss,
            on_reopen,
            on_open_file,
            on_retry,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let filter = once::use_model(filter);
            let flt = Computed::new(move || filter.get().unwrap_or_default());
            let open = Signal::new(default_open.iter().cloned().collect::<BTreeSet<String>>());
            // An open finding that left the report is forgotten.
            let _prune = gui::watch(
                move || data.with(|p| p.findings.iter().map(|f| f.id.clone()).collect::<BTreeSet<String>>()),
                move |ids, _| {
                    if open.with_untracked(|o| !o.is_subset(ids)) {
                        open.update(|o| o.retain(|id| ids.contains(id)));
                    }
                },
            );
            let actions = Actions {
                fix: on_fix.clone(),
                dismiss: on_dismiss.clone(),
                reopen: on_reopen.clone(),
                open_file: on_open_file.clone(),
            };
            let status = move || data.with(|p| p.status);
            let strip_button = move |s: Severity| {
                let on = move || flt.with(|f| f.severities.contains(&s));
                let toggle = move || {
                    let mut f = flt.get_untracked();
                    if !f.severities.contains(&s) {
                        f.severities.push(s);
                    } else {
                        f.severities.retain(|x| *x != s);
                    }
                    filter.set(f);
                };
                ghost("findings-report-filter")
                    .aria_pressed(move || pressed(on()))
                    .aria_label(move || Some(format!("{} {}", data.with(|p| p.open_count(s)), s.word())))
                    .background(move || on().then(|| c.get().fill_active))
                    .on_click(move |_| toggle())
                    .child(severity_bars(c, s))
                    .child(
                        text_bound(move || format!("{} {}", data.with(|p| p.open_count(s)), s.word()))
                            .tabular_nums(true),
                    )
            };
            let retry = on_retry;
            let body = div()
                .named("findings-report-groups")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .children(Severity::ALL.map(|s| {
                    let actions = actions.clone();
                    // A plain closure, not a Computed: a Computed that re-runs to an equal list when the filter
                    // changes leaves the rows' own shows stale (GUI-SHOW-DEDUP).
                    let rows = move || {
                        let f = flt.get();
                        data.with(|p| {
                            p.findings
                                .iter()
                                .filter(|x| x.severity == s && f.admits(x))
                                .cloned()
                                .collect::<Vec<_>>()
                        })
                    };
                    show(
                        move || !rows().is_empty(),
                        move || {
                            let actions = actions.clone();
                            div()
                                .named("findings-report-group")
                                .role(Role::Region)
                                .aria_label(move || Some(format!("{}, {}", s.word(), rows().len())))
                                .border_top(1.0)
                                .border_color(move || c.get().border)
                                .child(
                                    text(s.word())
                                        .role(Role::Heading)
                                        .text_size(11.0)
                                        .font_weight(600)
                                        .padding_x(12.0)
                                        .padding_top(8.0)
                                        .padding_bottom(2.0)
                                        .text_color(move || c.get().fg_subtle),
                                )
                                .child(each(
                                    rows,
                                    |f| f.id.clone(),
                                    move |row| finding_row(c, data, open, actions.clone(), row),
                                ))
                        },
                    )
                }));
            card(c, "findings-report")
                .child(announcer("findings-report-status", move || {
                    data.with(FindingsReportProps::headline)
                }))
                .child(
                    div()
                        .named("findings-report-header")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .min_height(44.0)
                        .padding_x(12.0)
                        .flex_wrap(true)
                        .child(
                            icon(glyphs::bug())
                                .size(14.0)
                                .aria_hidden(true)
                                .text_color(move || c.get().fg_subtle),
                        )
                        .child(
                            text_bound(move || data.with(|p| p.title.clone()))
                                .role(Role::Heading)
                                .text_size(13.0)
                                .font_weight(600),
                        )
                        .child(show(
                            move || status() == ScanStatus::Scanning,
                            || shadcn::spinner().size(12.0),
                        ))
                        .child(
                            text_bound(move || data.with(FindingsReportProps::headline))
                                .named("findings-report-headline")
                                .text_size(12.0)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_muted),
                        ),
                )
                .child(show(
                    move || {
                        matches!(status(), ScanStatus::Idle | ScanStatus::Scanning)
                            && data.with(|p| !p.findings.is_empty())
                    },
                    move || {
                        div()
                            .named("findings-report-strip")
                            .role(Role::Toolbar)
                            .aria_label("Filter by severity")
                            .display(Display::Flex)
                            .flex_wrap(true)
                            .gap(4.0)
                            .padding_x(8.0)
                            .padding_bottom(8.0)
                            .children(Severity::ALL.map(strip_button))
                            .child(div().flex_grow(1.0))
                            .child(
                                ghost("findings-report-resolved")
                                    .aria_pressed(move || pressed(flt.with(|f| f.resolved)))
                                    .on_click(move |_| {
                                        let f = flt.get_untracked();
                                        let on = !f.resolved;
                                        filter.set(f.resolved(on));
                                    })
                                    .child(text("Show resolved")),
                            )
                    },
                ))
                .child(show(
                    move || status() == ScanStatus::Error,
                    move || {
                        let retry = retry.clone();
                        div()
                            .named("findings-report-error")
                            .role(Role::Alert)
                            .display(Display::Flex)
                            .align_items(Align::Start)
                            .gap(8.0)
                            .margin(12.0)
                            .padding(10.0)
                            .radius(move || c.get().radius.md)
                            .border(1.0)
                            .border_color(move || c.get().status.red.border)
                            .background(move || c.get().status.red.bg)
                            .text_size(12.0)
                            .child(icon(Icon::CircleX).size(14.0).text_color(move || c.get().status.red.fg))
                            .child(
                                text_bound(move || {
                                    data.with(|p| p.error.clone().unwrap_or_else(|| "The scan stopped.".to_owned()))
                                })
                                .flex_grow(1.0)
                                .min_width(0.0),
                            )
                            .child(retry.map(|f| {
                                outline("findings-report-retry")
                                    .on_click(move |_| {
                                        f.call(());
                                    })
                                    .child(text("Try again"))
                            }))
                    },
                ))
                .child(show(
                    move || status() == ScanStatus::Loading,
                    move || {
                        div()
                            .named("findings-report-loading")
                            .aria_hidden(true)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(10.0)
                            .padding(12.0)
                            .child(bar(c, 220.0))
                            .child(bar(c, 180.0))
                            .child(bar(c, 240.0))
                    },
                ))
                .child(show(
                    move || status() == ScanStatus::Idle && data.with(|p| p.findings.is_empty()),
                    move || {
                        div()
                            .named("findings-report-clean")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .padding(16.0)
                            .border_top(1.0)
                            .border_color(move || c.get().border)
                            .text_size(13.0)
                            .child(
                                icon(Icon::CircleCheck)
                                    .size(16.0)
                                    .text_color(move || c.get().status.green.fg),
                            )
                            .child(text("No findings. Nothing to fix."))
                    },
                ))
                .child(body)
        })
        .into_element()
    }
}

fn finding_row(
    c: ChatcnHandle,
    data: Computed<FindingsReportProps>,
    open: Signal<BTreeSet<String>>,
    actions: Actions,
    row: Row<Finding, String>,
) -> Div {
    let id = row.key();
    let f = Computed::new(move || row.with_item(Clone::clone));
    let id2 = id.clone();
    let is_open = Computed::new(move || open.with(|o| o.contains(&id2)));
    let flip = {
        move || {
            let id = id.clone();
            open.update(move |o| {
                if !o.remove(&id) {
                    o.insert(id);
                }
            });
        }
    };
    let flip_key = flip.clone();
    let i = Interaction::new();
    let sev = gui::untrack(|| f.with(|f| f.severity));
    div()
        .named("finding")
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .named("finding-row")
                .role(Role::Button)
                .interaction(i)
                .focusable()
                .aria_expanded(move || Some(is_open.get()))
                .aria_label(move || Some(f.with(Finding::said)))
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .min_height(36.0)
                .padding_x(12.0)
                .cursor(Cursor::Pointer)
                .background(move || i.hovered().then(|| c.get().fill))
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .opacity(move || if f.with(Finding::resolved) { 0.6 } else { 1.0 })
                .on_click(move |_| flip())
                .on_key_down(move |ev| {
                    if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                        flip_key();
                        return true;
                    }
                    false
                })
                .child(chevron(c, move || is_open.get()))
                .child(severity_bars(c, sev))
                .child(
                    text_bound(move || f.with(|f| f.title.clone()))
                        .text_size(13.0)
                        .line_through(move || f.with(|f| f.status == FindingStatus::Dismissed))
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .truncate(true)
                        .nowrap(true),
                )
                .child(show(
                    move || f.with(|f| f.status != FindingStatus::Open),
                    move || {
                        text_bound(move || {
                            f.with(|f| match f.status {
                                FindingStatus::Fixing => "Fixing",
                                FindingStatus::Fixed => "Fixed",
                                FindingStatus::FixFailed => "Fix failed",
                                FindingStatus::Dismissed => "Dismissed",
                                FindingStatus::Open => "",
                            })
                            .to_owned()
                        })
                        .named("finding-state")
                        .text_size(11.0)
                        .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(
                    text_bound(move || f.with(|f| format!("{}:{}", f.file, f.line)))
                        .font_family(move || c.mono())
                        .text_size(11.0)
                        .nowrap(true)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(show(
            move || is_open.get(),
            move || finding_body(c, data, f, actions.clone()),
        ))
}

fn finding_body(c: ChatcnHandle, data: Computed<FindingsReportProps>, f: Computed<Finding>, actions: Actions) -> Div {
    let choosing = Signal::new(false);
    let Actions {
        fix,
        dismiss,
        reopen,
        open_file,
    } = actions;
    let (has_fix, has_dismiss, has_reopen) = (fix.is_some(), dismiss.is_some(), reopen.is_some());
    let id = move || f.with(|f| f.id.clone());
    div()
        .named("finding-body")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .padding_left(36.0)
        .padding_right(12.0)
        .padding_bottom(12.0)
        .animation(motion::enter(0.18))
        .child(show(
            move || f.with(|f| f.status == FindingStatus::FixFailed),
            move || {
                div()
                    .named("finding-fix-error")
                    .role(Role::Alert)
                    .padding(10.0)
                    .radius(move || c.get().radius.md)
                    .border(1.0)
                    .border_color(move || c.get().status.red.border)
                    .background(move || c.get().status.red.bg)
                    .text_size(12.0)
                    .child(text_bound(move || {
                        f.with(|f| {
                            f.fix_error
                                .clone()
                                .unwrap_or_else(|| "The fix did not apply. Try again.".to_owned())
                        })
                    }))
            },
        ))
        .child(
            show(
                move || f.with(|f| f.status == FindingStatus::Fixed && f.fix_patch.is_some()),
                move || {
                    diff_viewer(move || {
                        DiffViewerProps::of_patch(f.with(|f| f.fix_patch.clone().unwrap_or_default()))
                            .tone(DiffTone::Color)
                    })
                    .into_element()
                },
            )
            .or_else(move || show(move || f.with(|f| f.code.is_some()), move || excerpt(c, f))),
        )
        .child(show(
            move || f.with(|f| f.repro.is_some()),
            move || {
                div()
                    .named("finding-repro")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .child(
                        text("Reproduce")
                            .text_size(11.0)
                            .font_weight(600)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(
                        text_bound(move || f.with(|f| f.repro.clone().unwrap_or_default()))
                            .font_family(move || c.mono())
                            .text_size(12.0)
                            .padding(8.0)
                            .radius(move || c.get().radius.md)
                            .background(move || c.get().inset),
                    )
            },
        ))
        .child(
            div()
                .named("finding-actions")
                .display(Display::Flex)
                .flex_wrap(true)
                .gap(6.0)
                .child(show(
                    move || has_fix && f.with(|f| matches!(f.status, FindingStatus::Open | FindingStatus::FixFailed)),
                    {
                        move || {
                            let fix = fix.clone();
                            solid("finding-fix")
                                .on_click(move |_| {
                                    if let Some(cb) = &fix {
                                        cb.call(id());
                                    }
                                })
                                .child(text_bound(move || {
                                    if f.with(|f| f.status == FindingStatus::FixFailed) {
                                        "Try again"
                                    } else {
                                        "Fix"
                                    }
                                    .to_owned()
                                }))
                        }
                    },
                ))
                .child(show(
                    move || f.with(|f| f.status == FindingStatus::Fixing),
                    move || {
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .text_size(12.0)
                            .child(shadcn::spinner().size(12.0))
                            .child(text("Fixing"))
                    },
                ))
                .child(show(
                    move || has_dismiss && f.with(|f| !f.resolved() && f.status != FindingStatus::Fixing),
                    {
                        move || {
                            let dismiss = dismiss.clone();
                            div()
                                .display(Display::Flex)
                                .flex_wrap(true)
                                .gap(6.0)
                                .child(
                                    outline("finding-dismiss")
                                        .aria_expanded(move || Some(choosing.get()))
                                        .on_click(move |_| choosing.set(!choosing.get_untracked()))
                                        .child(text("Dismiss")),
                                )
                                .child(show(
                                    move || choosing.get(),
                                    move || {
                                        let dismiss = dismiss.clone();
                                        div()
                                            .named("finding-reasons")
                                            .role(Role::Group)
                                            .aria_label("Why dismiss")
                                            .display(Display::Flex)
                                            .gap(4.0)
                                            .child(each(
                                                move || data.with(|p| p.dismiss_reasons.clone()),
                                                Clone::clone,
                                                move |r| {
                                                    let dismiss = dismiss.clone();
                                                    let why = r.key();
                                                    ghost("finding-reason")
                                                        .on_click(move |_| {
                                                            choosing.set(false);
                                                            if let Some(cb) = &dismiss {
                                                                cb.call((id(), why.clone()));
                                                            }
                                                        })
                                                        .child(text(r.key()))
                                                },
                                            ))
                                    },
                                ))
                        }
                    },
                ))
                .child(show(move || has_reopen && f.with(Finding::resolved), {
                    move || {
                        let reopen = reopen.clone();
                        ghost("finding-reopen")
                            .on_click(move |_| {
                                if let Some(cb) = &reopen {
                                    cb.call(id());
                                }
                            })
                            .child(text("Reopen"))
                    }
                }))
                .child(open_file.map(|cb| {
                    ghost("finding-open-file")
                        .on_click(move |_| {
                            cb.call(f.with(|f| (f.file.clone(), f.line)));
                        })
                        .child(icon(Icon::ExternalLink).size(12.0))
                        .child(text("Open file"))
                })),
        )
}

/// The code around the finding's line, the line marked in its severity's tint.
fn excerpt(c: ChatcnHandle, f: Computed<Finding>) -> Div {
    let lines = move || {
        f.with(|f| {
            f.code
                .clone()
                .unwrap_or_default()
                .lines()
                .enumerate()
                .map(|(i, l)| (f.code_start.saturating_add(i), l.to_owned()))
                .collect::<Vec<_>>()
        })
    };
    div()
        .named("finding-code")
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .padding_y(6.0)
        .overflow(Overflow::Hidden)
        .font_family(move || c.mono())
        .text_size(12.0)
        .child(each(
            lines,
            |(n, _)| *n,
            move |row| {
                let n = row.with_item(|(n, _)| *n);
                let marked = move || f.with(|f| f.line == n);
                div()
                    .named("finding-code-line")
                    .display(Display::Flex)
                    .gap(12.0)
                    .padding_x(8.0)
                    .background(move || marked().then(|| f.with(|f| f.severity.tone(&c.get()).bg)))
                    .border_left(2.0)
                    .border_color(move || {
                        if marked() {
                            f.with(|f| f.severity.tone(&c.get()).fg)
                        } else {
                            gui::Color::TRANSPARENT
                        }
                    })
                    .child(
                        text(n.to_string())
                            .width(28.0)
                            .text_color(move || c.get().fg_subtle)
                            .tabular_nums(true),
                    )
                    .child(text_bound(move || row.with_item(|(_, l)| l.clone())).nowrap(true))
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_headline_counts_open_findings_and_rows_say_severity_first() {
        let p = FindingsReportProps::new(
            "Review",
            vec![
                Finding::new("a", "SQL injection", Severity::Critical, "src/db.ts", 42).kind(FindingKind::Security),
                Finding::new("b", "Off by one", Severity::Low, "src/page.ts", 7).status(FindingStatus::Fixed),
            ],
        );
        assert_eq!(p.headline(), "1 open finding");
        assert_eq!(p.open_count(Severity::Critical), 1);
        assert_eq!(p.open_count(Severity::Low), 0);
        assert_eq!(
            p.findings.first().map(Finding::said).as_deref(),
            Some("Critical. Security: SQL injection, src/db.ts line 42")
        );
        assert!(!FindingsFilter::default().admits(&p.findings[1]));
    }
}
