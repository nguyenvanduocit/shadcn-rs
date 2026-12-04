//! Test results: a run as the agent sees it. Failed, passed and skipped counts that double as filters, progress
//! while running (a 2 px bar under the header), tests grouped by file with failing files and failures open by
//! themselves, a failure opening to its message, expected and actual, and its stack (the compact
//! [`stack_trace`](crate::code::stack_trace)), Rerun failed and a rerun per failure. An empty run says where
//! test files are expected to live.
//!
//! Every status has its word beside its glyph; counts are toggle buttons; progress is a progress bar with done
//! and total; the final tally is said once, politely. Files and failures open with a 200 ms fade; the chevron
//! turns over 150 ms; reduced motion snaps.

use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Div, Element, Icon, Model, NamedKey, Role, Signal, div, icon, text, text_bound};

use crate::code::parts::{announcer, card, chevron, format_ms, outline, pressed};
use crate::code::stack_trace::{StackTraceProps, StackTraceVariant, stack_trace};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a test is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TestStatus {
    /// Passed.
    #[default]
    Passed,
    /// Failed.
    Failed,
    /// Skipped.
    Skipped,
    /// Running now.
    Running,
    /// Waiting to run.
    Queued,
}

impl TestStatus {
    /// Its word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Passed => "Passed",
            Self::Failed => "Failed",
            Self::Skipped => "Skipped",
            Self::Running => "Running",
            Self::Queued => "Queued",
        }
    }
}

/// Why a test failed.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct TestError {
    /// The assertion's message.
    pub message: String,
    /// The raw stack.
    pub stack: Option<String>,
    /// What was expected.
    pub expected: Option<String>,
    /// What came.
    pub actual: Option<String>,
}

impl TestError {
    setters!(stack: Option<String>, expected: Option<String>, actual: Option<String>);

    /// A failure saying `message`.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            ..Self::default()
        }
    }
}

/// One test.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct TestCase {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its file: tests group by it.
    pub file: String,
    /// The describe blocks around it.
    pub suite: Vec<String>,
    /// Where it is.
    pub status: TestStatus,
    /// How long it took.
    pub duration_ms: Option<u64>,
    /// Why it failed.
    pub error: Option<TestError>,
}

impl TestCase {
    setters!(suite: Vec<String>, duration_ms: Option<u64>, error: Option<TestError>);

    /// A test of `file` named `name` in `status`.
    #[must_use]
    pub fn new(id: impl Into<String>, file: impl Into<String>, name: impl Into<String>, status: TestStatus) -> Self {
        Self {
            id: id.into(),
            file: file.into(),
            name: name.into(),
            status,
            ..Self::default()
        }
    }

    /// The suite and the name, joined by `›`.
    #[must_use]
    pub fn full_name(&self) -> String {
        let mut parts = self.suite.clone();
        parts.push(self.name.clone());
        parts.join(" \u{203a} ")
    }
}

/// Which tests show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TestFilter {
    /// Every test.
    #[default]
    All,
    /// Failures.
    Failed,
    /// Passes.
    Passed,
    /// Skipped tests.
    Skipped,
}

impl TestFilter {
    fn admits(self, s: TestStatus) -> bool {
        match self {
            Self::All => true,
            Self::Failed => s == TestStatus::Failed,
            Self::Passed => s == TestStatus::Passed,
            Self::Skipped => s == TestStatus::Skipped,
        }
    }
}

/// What a test run shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TestResultsProps {
    /// The tests.
    pub tests: Vec<TestCase>,
    /// Still running.
    pub running: bool,
    /// The tests expected, for progress.
    pub total: Option<usize>,
    /// How long the run took.
    pub duration_ms: Option<u64>,
    /// The heading. Tests by default.
    pub title: String,
    /// Stripped from stack paths.
    pub app_root: Option<String>,
}

impl Default for TestResultsProps {
    fn default() -> Self {
        Self {
            tests: Vec::new(),
            running: false,
            total: None,
            duration_ms: None,
            title: "Tests".to_owned(),
            app_root: None,
        }
    }
}

impl TestResultsProps {
    setters!(
        tests: Vec<TestCase>,
        running: bool,
        total: Option<usize>,
        duration_ms: Option<u64>,
        title: String,
        app_root: Option<String>,
    );

    /// A run of `tests`.
    #[must_use]
    pub fn new(tests: Vec<TestCase>) -> Self {
        Self {
            tests,
            ..Self::default()
        }
    }

    /// How many tests are in `s`.
    #[must_use]
    pub fn count(&self, s: TestStatus) -> usize {
        self.tests.iter().filter(|t| t.status == s).count()
    }

    /// The files in first-seen order.
    fn files(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for t in &self.tests {
            if !out.contains(&t.file) {
                out.push(t.file.clone());
            }
        }
        out
    }

    /// The final tally, once the run is done.
    fn tally(&self) -> String {
        if self.running || self.tests.is_empty() {
            return String::new();
        }
        let (f, p, s) = (
            self.count(TestStatus::Failed),
            self.count(TestStatus::Passed),
            self.count(TestStatus::Skipped),
        );
        let mut out = format!("{f} failed, {p} passed");
        if s > 0 {
            out.push_str(&format!(", {s} skipped"));
        }
        out
    }
}

/// A test run being built.
#[must_use]
pub struct TestResults {
    props: Value<TestResultsProps>,
    filter: Bind<TestFilter>,
    on_rerun_failed: Option<Callback<()>>,
    on_rerun: Option<Callback<TestCase>>,
}

/// A test run showing `props` (a value, or a closure that reads results as they arrive).
pub fn test_results<M>(props: impl IntoValue<TestResultsProps, M>) -> TestResults {
    TestResults {
        props: props.into_value(),
        filter: Bind::default_value(TestFilter::All),
        on_rerun_failed: None,
        on_rerun: None,
    }
}

impl TestResults {
    /// The filter is the caller's, both ways.
    pub fn filter(mut self, model: impl Into<Model<TestFilter>>) -> Self {
        self.filter = self.filter.with_model(model);
        self
    }

    /// The filter at first.
    pub fn default_filter(mut self, f: TestFilter) -> Self {
        self.filter = self.filter.with_default(f);
        self
    }

    /// Hears the filter change.
    pub fn on_filter_change(mut self, f: impl Into<Callback<TestFilter>>) -> Self {
        self.filter = self.filter.on_change(f);
        self
    }

    /// Shows Rerun failed once a finished run has failures.
    pub fn on_rerun_failed(mut self, f: impl Fn() + 'static) -> Self {
        self.on_rerun_failed = Some(Callback::new(move |()| f()));
        self
    }

    /// Rerun one failed test.
    pub fn on_rerun(mut self, f: impl Fn(TestCase) + 'static) -> Self {
        self.on_rerun = Some(Callback::new(f));
        self
    }
}

/// A status glyph in its tint, its word heard.
fn status_glyph(c: ChatcnHandle, s: impl Fn() -> TestStatus + Copy + 'static) -> Div {
    div()
        .named("test-status")
        .role(Role::Image)
        .aria_label(move || Some(s().word().to_owned()))
        .display(Display::Flex)
        .align_items(Align::Center)
        .flex_shrink(0.0)
        .icon_size(14.0)
        .text_color(move || {
            let t = c.get();
            match s() {
                TestStatus::Passed => t.status.green.fg,
                TestStatus::Failed => t.status.red.fg,
                TestStatus::Skipped | TestStatus::Queued => t.fg_subtle,
                TestStatus::Running => t.fg_muted,
            }
        })
        .child(gui::component::dynamic_view(s, |s| match s {
            TestStatus::Passed => icon(Icon::CircleCheck).into_element(),
            TestStatus::Failed => icon(Icon::CircleX).into_element(),
            TestStatus::Skipped => icon(Icon::CircleDashed).into_element(),
            TestStatus::Running => shadcn::spinner().size(14.0).into_element(),
            TestStatus::Queued => icon(Icon::Circle).into_element(),
        }))
}

impl IntoElement for TestResults {
    fn into_element(self) -> Element {
        let Self {
            props,
            filter,
            on_rerun_failed,
            on_rerun,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let filter = once::use_model(filter);
            let rerun = Signal::new(on_rerun);
            let files = Computed::new(move || {
                let f = filter.get().unwrap_or_default();
                data.with(|p| {
                    p.files()
                        .into_iter()
                        .filter(|file| p.tests.iter().any(|t| &t.file == file && f.admits(t.status)))
                        .collect::<Vec<_>>()
                })
            });
            let done = move || {
                data.with(|p| {
                    p.tests
                        .iter()
                        .filter(|t| !matches!(t.status, TestStatus::Running | TestStatus::Queued))
                        .count()
                })
            };
            let count_button = move |name: &'static str, which: TestFilter, s: TestStatus| {
                let on = move || filter.get() == Some(which);
                let i = Interaction::new();
                div()
                    .named(name)
                    .interaction(i)
                    .focusable()
                    .role(Role::Button)
                    .aria_pressed(move || pressed(on()))
                    .aria_label(move || Some(format!("{} {}", data.with(|p| p.count(s)), s.word().to_lowercase())))
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .height(24.0)
                    .padding_x(8.0)
                    .radius(move || c.get().radius.sm)
                    .cursor(Cursor::Pointer)
                    .text_size(12.0)
                    .tabular_nums(true)
                    .background(move || {
                        if on() {
                            Some(c.get().fill_active)
                        } else {
                            i.hovered().then(|| c.get().fill)
                        }
                    })
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| filter.set(if on() { TestFilter::All } else { which }))
                    .on_key_down(move |ev| {
                        if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                            filter.set(if on() { TestFilter::All } else { which });
                            return true;
                        }
                        false
                    })
                    .child(status_glyph(c, move || s).aria_hidden(true))
                    .child(text_bound(move || {
                        format!("{} {}", data.with(|p| p.count(s)), s.word().to_lowercase())
                    }))
            };
            let rerun_failed = on_rerun_failed.clone();
            card(c, "test-results")
                .child(announcer("test-results-status", move || {
                    data.with(TestResultsProps::tally)
                }))
                .child(
                    div()
                        .named("test-results-header")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .min_height(44.0)
                        .padding_x(12.0)
                        .flex_wrap(true)
                        .child(show(
                            move || data.with(|p| p.running),
                            move || shadcn::spinner().size(14.0).named("test-results-spinner"),
                        ))
                        .child(
                            text_bound(move || data.with(|p| p.title.clone()))
                                .role(Role::Heading)
                                .text_size(13.0)
                                .font_weight(600),
                        )
                        .child(show(
                            move || data.with(|p| p.running),
                            move || {
                                text_bound(move || match data.with(|p| p.total) {
                                    Some(t) => format!("{} of {t}", done()),
                                    None => format!("{} done", done()),
                                })
                                .named("test-results-progress-text")
                                .text_size(12.0)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_muted)
                            },
                        ))
                        .child(div().flex_grow(1.0))
                        .child(count_button(
                            "test-results-failed",
                            TestFilter::Failed,
                            TestStatus::Failed,
                        ))
                        .child(count_button(
                            "test-results-passed",
                            TestFilter::Passed,
                            TestStatus::Passed,
                        ))
                        .child(show(
                            move || data.with(|p| p.count(TestStatus::Skipped)) > 0,
                            move || count_button("test-results-skipped", TestFilter::Skipped, TestStatus::Skipped),
                        ))
                        .child(show(
                            move || data.with(|p| !p.running && p.duration_ms.is_some()),
                            move || {
                                text_bound(move || data.with(|p| p.duration_ms.map(format_ms).unwrap_or_default()))
                                    .named("test-results-duration")
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_subtle)
                            },
                        ))
                        .child(show(
                            {
                                let has = on_rerun_failed.is_some();
                                move || has && data.with(|p| !p.running && p.count(TestStatus::Failed) > 0)
                            },
                            move || {
                                let f = rerun_failed.clone();
                                outline("test-results-rerun-failed")
                                    .child(icon(Icon::RotateCcw).size(12.0))
                                    .child("Rerun failed")
                                    .on_click(move |_| {
                                        if let Some(f) = &f {
                                            let _ = f.call(());
                                        }
                                    })
                            },
                        )),
                )
                .child(show(
                    move || data.with(|p| p.running),
                    move || {
                        shadcn::progress(move || {
                            let total = data.with(|p| p.total.unwrap_or(p.tests.len())).max(1);
                            let pct = done().saturating_mul(100).checked_div(total).unwrap_or(0).min(100);
                            f32::from(u8::try_from(pct).unwrap_or(100))
                        })
                        .named("test-results-bar")
                        .height(2.0)
                        .radius(0.0)
                    },
                ))
                .child(
                    show(
                        move || data.with(|p| p.tests.is_empty() && !p.running),
                        move || empty(c),
                    )
                    .or_else(move || {
                        div()
                            .named("test-results-files")
                            .border_top(1.0)
                            .border_color(move || c.get().border)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            // Each file carries its worst status, so the list hands a row every change it shows
                            // (a row that looked it up in the props kept stale structure: GUI-SHOW-DEDUP).
                            .child(each(
                                move || {
                                    let names = files.get();
                                    data.with(|p| {
                                        names
                                            .into_iter()
                                            .map(|f| {
                                                let w = worst_status(p, &f);
                                                (f, w)
                                            })
                                            .collect::<Vec<_>>()
                                    })
                                },
                                |(f, _)| f.clone(),
                                move |row| file_group(c, data, filter, rerun, row),
                            ))
                    }),
                )
        })
        .into_element()
    }
}

fn empty(c: ChatcnHandle) -> Div {
    div()
        .named("test-results-empty")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .padding(16.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(text("No tests found").text_size(13.0).font_weight(500))
        .child(
            text("Test files are expected to match *.test.ts or live under tests/.")
                .text_size(12.0)
                .text_color(move || c.get().fg_muted),
        )
}

/// A file: its row (open by itself when it holds a failure) and its tests under the filter.
fn file_group(
    c: ChatcnHandle,
    data: Computed<TestResultsProps>,
    filter: once::UseModel<TestFilter>,
    rerun: Signal<Option<Callback<TestCase>>>,
    row: Row<(String, TestStatus), String>,
) -> Div {
    let key = Signal::new(row.key());
    let has_failure = move || {
        key.with_untracked(|k| data.with(|p| p.tests.iter().any(|t| &t.file == k && t.status == TestStatus::Failed)))
    };
    let open = Signal::new(gui::untrack(has_failure));
    // A failure arriving opens its file.
    let _w = gui::watch(has_failure, move |now, _| {
        if *now {
            open.set(true);
        }
    });
    let tests = move || {
        let f = filter.get().unwrap_or_default();
        key.with_untracked(|k| {
            data.with(|p| {
                p.tests
                    .iter()
                    .filter(|t| &t.file == k && f.admits(t.status))
                    .cloned()
                    .collect::<Vec<_>>()
            })
        })
    };
    let worst = move || row.with_item(|(_, w)| *w);
    let i = Interaction::new();
    div()
        .named("test-results-file-group")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .named("test-results-file")
                .role(Role::Button)
                .interaction(i)
                .focusable()
                .aria_expanded(move || Some(open.get()))
                .aria_label(move || Some(format!("{}, {}", key.get(), worst().word())))
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .height(36.0)
                .padding_x(12.0)
                .cursor(Cursor::Pointer)
                .background(move || i.hovered().then(|| c.get().fill))
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| open.set(!open.get_untracked()))
                .on_key_down(move |ev| {
                    if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                        open.set(!open.get_untracked());
                        return true;
                    }
                    false
                })
                .child(chevron(c, move || open.get()))
                .child(status_glyph(c, worst).aria_hidden(true))
                .child(
                    text_bound(move || key.get())
                        .font_family(move || c.mono())
                        .text_size(12.0)
                        .nowrap(true)
                        .truncate(true)
                        .min_width(0.0),
                ),
        )
        .child(show(
            move || open.get(),
            move || {
                div()
                    .named("test-results-tests")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .padding_bottom(6.0)
                    .animation(motion::fade_in(motion::DISCLOSE))
                    .child(each(tests, |t| t.id.clone(), move |row| test_row(c, data, rerun, row)))
            },
        ))
}

/// The worst status among `file`'s tests: failed, running, queued, passed, else skipped.
fn worst_status(p: &TestResultsProps, file: &str) -> TestStatus {
    let mine: Vec<TestStatus> = p.tests.iter().filter(|t| t.file == file).map(|t| t.status).collect();
    [
        TestStatus::Failed,
        TestStatus::Running,
        TestStatus::Queued,
        TestStatus::Passed,
    ]
    .into_iter()
    .find(|s| mine.contains(s))
    .unwrap_or(TestStatus::Skipped)
}

/// One test: glyph, name, time; a failure opens to its error.
fn test_row(
    c: ChatcnHandle,
    data: Computed<TestResultsProps>,
    rerun: Signal<Option<Callback<TestCase>>>,
    row: Row<TestCase, String>,
) -> Div {
    let test = Computed::new(move || row.with_item(Clone::clone));
    let status = move || test.with(|t| t.status);
    let failed = move || status() == TestStatus::Failed;
    let open = Signal::new(gui::untrack(failed));
    let i = Interaction::new();
    div()
        .named("test-results-test")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(
            div()
                .named("test-results-test-row")
                .role(move || if failed() { Role::Button } else { Role::ListItem })
                .interaction(i)
                .focusable()
                .tab_stop(failed)
                .aria_expanded(move || failed().then(|| open.get()))
                .aria_label(move || Some(format!("{}, {}", test.with(TestCase::full_name), status().word())))
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .min_height(28.0)
                .padding_left(34.0)
                .padding_right(12.0)
                .cursor(move || if failed() { Cursor::Pointer } else { Cursor::Default })
                .background(move || (failed() && i.hovered()).then(|| c.get().fill))
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| {
                    if failed() {
                        open.set(!open.get_untracked());
                    }
                })
                .on_key_down(move |ev| {
                    if failed() && (ev.is(NamedKey::Enter) || ev.is(NamedKey::Space)) {
                        open.set(!open.get_untracked());
                        return true;
                    }
                    false
                })
                .child(status_glyph(c, status).aria_hidden(true))
                .child(
                    text_bound(move || test.with(TestCase::full_name))
                        .text_size(13.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .text_color(move || {
                            if status() == TestStatus::Skipped {
                                c.get().fg_subtle
                            } else {
                                c.get().fg
                            }
                        }),
                )
                .child(show(
                    move || test.with(|t| t.duration_ms.is_some()),
                    move || {
                        text_bound(move || test.with(|t| t.duration_ms.map(format_ms).unwrap_or_default()))
                            .text_size(12.0)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg_subtle)
                    },
                )),
        )
        .child(show(
            move || failed() && open.get() && test.with(|t| t.error.is_some()),
            move || failure(c, data, test, rerun),
        ))
}

/// A failure: message, expected and actual, the stack, and Rerun.
fn failure(
    c: ChatcnHandle,
    data: Computed<TestResultsProps>,
    test: Computed<TestCase>,
    rerun: Signal<Option<Callback<TestCase>>>,
) -> Div {
    let err = Computed::new(move || test.with(|t| t.error.clone().unwrap_or_default()));
    let line = move |label: &'static str,
                     ink: fn(&crate::theme::ChatcnTokens) -> gui::Color,
                     f: fn(&TestError) -> Option<String>| {
        show(
            move || err.with(|e| f(e).is_some()),
            move || {
                gui::text_spans(move || {
                    let t = c.get();
                    vec![
                        gui::span(format!("{label} ")).text_color(t.fg_subtle),
                        gui::span(err.with(|e| f(e).unwrap_or_default())).text_color(ink(&t)),
                    ]
                })
                .named("test-results-compare")
            },
        )
    };
    div()
        .named("test-results-failure")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .margin_left(34.0)
        .margin_right(12.0)
        .margin_bottom(8.0)
        .padding(12.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .font_family(move || c.mono())
        .text_size(12.0)
        .animation(motion::fade_in(motion::DISCLOSE))
        .child(
            text_bound(move || err.with(|e| e.message.clone()))
                .named("test-results-message")
                .text_color(move || c.get().status.red.fg),
        )
        .child(line("Expected", |t| t.status.green.fg, |e| e.expected.clone()))
        .child(line("Received", |t| t.status.red.fg, |e| e.actual.clone()))
        .child(show(
            move || err.with(|e| e.stack.is_some()),
            move || {
                stack_trace(move || {
                    StackTraceProps::new(err.with(|e| e.stack.clone().unwrap_or_default()))
                        .app_root(data.with(|p| p.app_root.clone()))
                        .variant(StackTraceVariant::Compact)
                })
            },
        ))
        .child(show(
            move || rerun.with(Option::is_some),
            move || {
                div().child(
                    outline("test-results-rerun")
                        .child(icon(Icon::RotateCcw).size(12.0))
                        .child("Rerun")
                        .on_click(move |_| {
                            if let Some(f) = rerun.get_untracked() {
                                let _ = f.call(test.get_untracked());
                            }
                        }),
                )
            },
        ))
}
