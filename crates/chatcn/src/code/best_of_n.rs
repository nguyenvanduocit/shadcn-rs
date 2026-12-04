//! Best of n: several attempts at one task side by side, usually from different models. Tests, diff size, cost and
//! time sit on aligned rows with the best of each marked in words, the same file's diff shows in every column, and
//! one Apply takes the chosen attempt. Only finished attempts compete for Best, and only once two or more have a
//! value for that row.
//!
//! The attempts are a radio group with one tab stop: the arrows, Home and End choose, as do Space and Enter on the
//! focused one; each reads its number, model and test result. The compare bar lists every file any attempt touched,
//! most changed first. The chosen ring moves over 150 ms; nothing else moves.

use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, FocusHandle, Icon, Model, NamedKey, Role, Signal, div, icon, text,
    text_bound,
};
use shadcn::ShimmerExt;

use crate::code::diff::DiffFile;
use crate::code::inline_hunk_review::{Edge, line_list};
use crate::code::parts::{bar, card, counts, once_per, pressed, solid, split_path};
use crate::code::{format_cents, format_seconds, format_tokens};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where an attempt is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AttemptStatus {
    /// Still working.
    #[default]
    Running,
    /// Finished.
    Done,
    /// Stopped with an error.
    Failed,
}

/// One attempt at the task.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct BestOfNAttempt {
    /// Stable id.
    pub id: String,
    /// The model that made it.
    pub model: String,
    /// Where it is.
    pub status: AttemptStatus,
    /// What it is doing now, while running.
    pub activity: Option<String>,
    /// What it did, once done.
    pub summary: String,
    /// Why it stopped.
    pub error: Option<String>,
    /// Tests passed and run.
    pub tests: Option<(u32, u32)>,
    /// The files it changed.
    pub files: Vec<DiffFile>,
    /// What it cost, in cents.
    pub cost_cents: Option<u64>,
    /// How long it took.
    pub duration_ms: Option<u64>,
    /// Tokens it used.
    pub tokens: Option<u64>,
    /// The one to pick unless told otherwise.
    pub recommended: bool,
}

impl BestOfNAttempt {
    /// Attempt `id` by `model`.
    #[must_use]
    pub fn new(id: impl Into<String>, model: impl Into<String>, status: AttemptStatus) -> Self {
        Self {
            id: id.into(),
            model: model.into(),
            status,
            ..Self::default()
        }
    }

    setters!(
        activity: Option<String>,
        summary: String,
        error: Option<String>,
        tests: Option<(u32, u32)>,
        files: Vec<DiffFile>,
        cost_cents: Option<u64>,
        duration_ms: Option<u64>,
        tokens: Option<u64>,
        recommended: bool,
    );

    /// Lines added and removed across its files.
    #[must_use]
    pub fn size(&self) -> (usize, usize) {
        self.files.iter().fold((0, 0), |(a, d), f| {
            let (fa, fd) = f.stats();
            (a.saturating_add(fa), d.saturating_add(fd))
        })
    }
}

/// Which rows an attempt is best on: tests, diff size, cost, time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct BestMarks {
    /// Fewest failing tests, then most passing.
    pub tests: bool,
    /// Smallest diff.
    pub diff: bool,
    /// Cheapest.
    pub cost: bool,
    /// Quickest.
    pub time: bool,
}

/// The best marks of each attempt, in order. A row is marked only among finished attempts, and only when two or
/// more have a value; every attempt that ties the best value is marked.
#[must_use]
pub fn best_marks(attempts: &[BestOfNAttempt]) -> Vec<BestMarks> {
    fn mark<K: Ord + Copy>(attempts: &[BestOfNAttempt], key: impl Fn(&BestOfNAttempt) -> Option<K>) -> Vec<bool> {
        let vals: Vec<Option<K>> = attempts
            .iter()
            .map(|a| if a.status == AttemptStatus::Done { key(a) } else { None })
            .collect();
        let best = vals.iter().flatten().min().copied();
        let enough = vals.iter().flatten().count() >= 2;
        vals.iter().map(|v| enough && v.is_some() && *v == best).collect()
    }
    let tests = mark(attempts, |a| {
        a.tests.map(|(p, t)| (t.saturating_sub(p), std::cmp::Reverse(p)))
    });
    let diff = mark(attempts, |a| {
        let (x, y) = a.size();
        (!a.files.is_empty()).then(|| x.saturating_add(y))
    });
    let cost = mark(attempts, |a| a.cost_cents);
    let time = mark(attempts, |a| a.duration_ms);
    (0..attempts.len())
        .map(|i| BestMarks {
            tests: tests.get(i).copied().unwrap_or(false),
            diff: diff.get(i).copied().unwrap_or(false),
            cost: cost.get(i).copied().unwrap_or(false),
            time: time.get(i).copied().unwrap_or(false),
        })
        .collect()
}

/// Every file any attempt touched, most changed first (lines summed over attempts), then by path.
#[must_use]
pub fn compared_files(attempts: &[BestOfNAttempt]) -> Vec<String> {
    let mut all: Vec<(String, usize)> = Vec::new();
    for f in attempts.iter().flat_map(|a| &a.files) {
        let (x, y) = f.stats();
        let n = x.saturating_add(y);
        match all.iter_mut().find(|(p, _)| p == &f.path) {
            Some((_, t)) => *t = t.saturating_add(n),
            None => all.push((f.path.clone(), n)),
        }
    }
    all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    all.into_iter().map(|(p, _)| p).collect()
}

/// What a best of n shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct BestOfNProps {
    /// The task every attempt ran.
    pub task: String,
    /// The attempts.
    pub attempts: Vec<BestOfNAttempt>,
    /// The attempt being applied.
    pub applying: Option<String>,
    /// The attempt applied.
    pub applied: Option<String>,
    /// Where it was applied.
    pub applied_to: Option<String>,
    /// Each diff's height before it scrolls.
    pub diff_height: f32,
}

impl Default for BestOfNProps {
    fn default() -> Self {
        Self {
            task: String::new(),
            attempts: Vec::new(),
            applying: None,
            applied: None,
            applied_to: None,
            diff_height: 260.0,
        }
    }
}

impl BestOfNProps {
    setters!(
        task: String,
        attempts: Vec<BestOfNAttempt>,
        applying: Option<String>,
        applied: Option<String>,
        applied_to: Option<String>,
        diff_height: f32,
    );

    /// `attempts` at `task`.
    #[must_use]
    pub fn new(task: impl Into<String>, attempts: Vec<BestOfNAttempt>) -> Self {
        Self {
            task: task.into(),
            attempts,
            ..Self::default()
        }
    }
}

/// A best of n being built.
#[must_use]
pub struct BestOfN {
    props: Value<BestOfNProps>,
    value: Bind<String>,
    file: Bind<String>,
    on_apply: Option<Callback<String>>,
}

/// A best of n of `props` (a value, or a closure that reads the attempts as they run).
pub fn best_of_n<M>(props: impl IntoValue<BestOfNProps, M>) -> BestOfN {
    BestOfN {
        props: props.into_value(),
        value: Bind::default(),
        file: Bind::default(),
        on_apply: None,
    }
}

impl BestOfN {
    /// The chosen attempt is the caller's, both ways.
    pub fn value(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The attempt chosen at first (else the recommended one).
    pub fn default_value(mut self, id: impl Into<String>) -> Self {
        self.value = self.value.with_default(id.into());
        self
    }

    /// Hears the choice change.
    pub fn on_value_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// The compared file is the caller's, both ways.
    pub fn file(mut self, model: impl Into<Model<String>>) -> Self {
        self.file = self.file.with_model(model);
        self
    }

    /// The file compared at first (else the most changed).
    pub fn default_file(mut self, path: impl Into<String>) -> Self {
        self.file = self.file.with_default(path.into());
        self
    }

    /// Hears the compared file change.
    pub fn on_file_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.file = self.file.on_change(f);
        self
    }

    /// Hears Apply, with the chosen attempt's id.
    pub fn on_apply(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_apply = Some(Callback::new(f));
        self
    }
}

/// The element's state behind its columns. `Copy`.
#[derive(Clone, Copy)]
struct Board {
    c: ChatcnHandle,
    data: Computed<BestOfNProps>,
    value: once::UseModel<String>,
    file: once::UseModel<String>,
    want: Signal<Option<String>>,
}

impl Board {
    /// The chosen attempt: the one set while it is shown, else the recommended one, else the first.
    fn chosen(self) -> Option<String> {
        let v = self.value.get().filter(|v| !v.is_empty());
        self.data.with(|p| {
            v.filter(|v| p.attempts.iter().any(|a| &a.id == v))
                .or_else(|| p.attempts.iter().find(|a| a.recommended).map(|a| a.id.clone()))
                .or_else(|| p.attempts.first().map(|a| a.id.clone()))
        })
    }

    fn shown_file(self) -> Option<String> {
        let f = self.file.get().filter(|f| !f.is_empty());
        self.data.with(|p| {
            let all = compared_files(&p.attempts);
            f.filter(|f| all.contains(f)).or_else(|| all.first().cloned())
        })
    }

    fn number(self, id: &str) -> usize {
        self.data
            .with(|p| p.attempts.iter().position(|a| a.id == id))
            .map_or(0, |i| i.saturating_add(1))
    }

    fn choose(self, id: String) {
        self.value.set(id);
    }

    fn step(self, from: &str, key: NamedKey) -> bool {
        let ids: Vec<String> = self
            .data
            .with_untracked(|p| p.attempts.iter().map(|a| a.id.clone()).collect());
        let Some(at) = ids.iter().position(|i| i == from) else {
            return false;
        };
        let last = ids.len().saturating_sub(1);
        let to = match key {
            NamedKey::ArrowRight | NamedKey::ArrowDown => {
                if at >= last {
                    0
                } else {
                    at.saturating_add(1)
                }
            }
            NamedKey::ArrowLeft | NamedKey::ArrowUp => {
                if at == 0 {
                    last
                } else {
                    at.saturating_sub(1)
                }
            }
            NamedKey::Home => 0,
            NamedKey::End => last,
            _ => return false,
        };
        if let Some(id) = ids.get(to) {
            self.choose(id.clone());
            self.want.set(Some(id.clone()));
        }
        true
    }
}

impl IntoElement for BestOfN {
    fn into_element(self) -> Element {
        let Self {
            props,
            value,
            file,
            on_apply,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let b = Board {
                c,
                data,
                value: once::use_model(value),
                file: once::use_model(file),
                want: Signal::new(None),
            };
            card(c, "best-of-n").child(header(b, on_apply)).child(
                div()
                    .named("best-of-n-attempts")
                    .role(Role::RadioGroup)
                    .aria_label("Attempts")
                    .display(Display::Flex)
                    .gap(12.0)
                    .padding(12.0)
                    .overflow_x(Overflow::Scroll)
                    .child(each(
                        move || data.with(|p| p.attempts.clone()),
                        |a: &BestOfNAttempt| a.id.clone(),
                        move |row| once::component(move || column(b, row)).into_element(),
                    )),
            )
        })
        .into_element()
    }
}

fn header(b: Board, on_apply: Option<Callback<String>>) -> Div {
    let c = b.c;
    let data = b.data;
    let has_apply = on_apply.is_some();
    div()
        .named("best-of-n-header")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .padding_x(18.0)
        .padding_top(16.0)
        .padding_bottom(12.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(12.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(4.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(
                            text_bound(move || {
                                let n = data.with(|p| p.attempts.len());
                                format!("{n} {}", if n == 1 { "attempt" } else { "attempts" })
                            })
                            .named("best-of-n-title")
                            .role(Role::Heading)
                            .text_size(14.0)
                            .font_weight(600),
                        )
                        .child(
                            text_bound(move || data.with(|p| p.task.clone()))
                                .named("best-of-n-task")
                                .text_size(13.0)
                                .text_color(move || c.get().fg_muted),
                        ),
                )
                .child(show(
                    move || has_apply,
                    move || {
                        let apply = on_apply.clone();
                        let state = move || {
                            let id = b.chosen().unwrap_or_default();
                            data.with(|p| {
                                let done = p.attempts.iter().any(|a| a.id == id && a.status == AttemptStatus::Done);
                                (
                                    id.clone(),
                                    done,
                                    p.applying.as_deref() == Some(id.as_str()),
                                    p.applied.clone(),
                                    p.applied_to.clone(),
                                )
                            })
                        };
                        // One Apply per chosen attempt until the host answers (applying, applied).
                        let sent = once_per(move || (state(), data.with(|p| p.applying.clone())));
                        solid("best-of-n-apply")
                            .aria_label(move || {
                                let (id, _, applying, applied, to) = state();
                                let n = b.number(&id);
                                Some(match (applied, applying) {
                                    (Some(a), _) => match to {
                                        Some(t) => format!("Applied attempt {} to {t}", b.number(&a)),
                                        None => format!("Applied attempt {}", b.number(&a)),
                                    },
                                    (None, true) => format!("Applying attempt {n}"),
                                    (None, false) => format!("Apply attempt {n}"),
                                })
                            })
                            .unavailable(move || {
                                let (_, done, applying, applied, _) = state();
                                !done
                                    || applying
                                    || applied.is_some()
                                    || data.with(|p| p.applying.is_some())
                                    || sent.sent()
                            })
                            .on_click(move |_| {
                                let (id, done, applying, applied, _) = gui::untrack(state);
                                if !done
                                    || applying
                                    || applied.is_some()
                                    || data.with_untracked(|p| p.applying.is_some())
                                {
                                    return;
                                }
                                if let Some(f) = &apply
                                    && sent.take()
                                {
                                    let _ = f.call(id);
                                }
                            })
                            .child(show(
                                move || data.with(|p| p.applied.is_some()),
                                || icon(Icon::Check).size(14.0),
                            ))
                            .child(text_bound(move || {
                                let (id, _, applying, applied, to) = state();
                                match (applied, applying) {
                                    (Some(_), _) => match to {
                                        Some(t) => format!("Applied to {t}"),
                                        None => "Applied".to_owned(),
                                    },
                                    (None, true) => "Applying…".to_owned(),
                                    (None, false) => format!("Apply attempt {}", b.number(&id)),
                                }
                            }))
                    },
                )),
        )
        .child(show(
            move || data.with(|p| !compared_files(&p.attempts).is_empty()),
            move || {
                div()
                    .named("best-of-n-compare")
                    .role(Role::Group)
                    .aria_label("Compare file")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .flex_wrap(true)
                    .gap(4.0)
                    .child(
                        text("Compare")
                            .text_size(12.5)
                            .margin_right(6.0)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(each(
                        move || data.with(|p| compared_files(&p.attempts)),
                        Clone::clone,
                        move |row| {
                            let on = move || row.with_item(|p| b.shown_file().as_deref() == Some(p.as_str()));
                            shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Xs)
                                .named("best-of-n-file")
                                .into_div()
                                .aria_label(move || Some(row.with_item(Clone::clone)))
                                .aria_pressed(move || pressed(on()))
                                .background(move || on().then(|| c.get().fill_active))
                                .font_family(move || c.mono())
                                .on_click(move |_| b.file.set(row.with_item(Clone::clone)))
                                .child(icon(Icon::File).size(13.0).aria_hidden(true))
                                .child(
                                    text_bound(move || row.with_item(|p| split_path(p).1.to_owned()))
                                        .text_color(move || if on() { c.get().fg } else { c.get().fg_muted }),
                                )
                        },
                    ))
            },
        ))
}

fn metric(
    c: ChatcnHandle,
    label: &'static str,
    best: impl Fn() -> bool + Copy + 'static,
    value: impl Fn() -> Div + 'static,
) -> Div {
    div()
        .named("best-of-n-metric")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .height(32.0)
        .padding_x(12.0)
        .text_size(12.5)
        .child(
            text(label)
                .width(56.0)
                .flex_shrink(0.0)
                .text_color(move || c.get().fg_muted),
        )
        .child(value().flex_grow(1.0).min_width(0.0))
        .child(show(best, move || {
            div()
                .named("best-of-n-best")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(3.0)
                .text_size(11.5)
                .text_color(move || c.get().status.green.fg)
                .child(icon(Icon::Check).size(11.0).aria_hidden(true))
                .child(text("Best"))
        }))
}

fn column(b: Board, row: Row<BestOfNAttempt, String>) -> Div {
    let c = b.c;
    let data = b.data;
    let key = Signal::new(row.key());
    let focus = FocusHandle::new();
    let wanted = move || key.with_untracked(|k| b.want.with(|w| w.as_deref() == Some(k.as_str())));
    let _w = gui::watch(wanted, move |hit, _| {
        if *hit {
            focus.focus();
            b.want.set(None);
        }
    });
    let chosen = move || key.with_untracked(|k| b.chosen().as_deref() == Some(k.as_str()));
    let n = move || key.with_untracked(|k| b.number(k));
    let status = move || row.with_item(|a| a.status);
    let marks = move || {
        key.with_untracked(|k| {
            data.with(|p| {
                let i = p.attempts.iter().position(|a| &a.id == k);
                i.and_then(|i| best_marks(&p.attempts).get(i).copied())
                    .unwrap_or_default()
            })
        })
    };
    let heard = move || {
        let tests = row.with_item(|a| match (a.status, a.tests) {
            (AttemptStatus::Running, _) => "running".to_owned(),
            (AttemptStatus::Failed, _) => "failed".to_owned(),
            (_, Some((p, t))) if p >= t => format!("{p} of {t} tests pass"),
            (_, Some((p, t))) => format!("{p} of {t} tests pass, {} failed", t.saturating_sub(p)),
            (_, None) => "no tests".to_owned(),
        });
        let rec = if row.with_item(|a| a.recommended) {
            ", recommended"
        } else {
            ""
        };
        format!("Attempt {}, {}{rec}, {tests}", n(), row.with_item(|a| a.model.clone()))
    };
    let diff_lines = move || {
        let path = b.shown_file();
        row.with_item(|a| {
            path.and_then(|p| a.files.iter().find(|f| f.path == p))
                .map(|f| f.hunks.iter().flat_map(|h| h.lines.iter().cloned()).collect::<Vec<_>>())
                .unwrap_or_default()
        })
    };
    div()
        .named("best-of-n-attempt")
        .role(Role::RadioButton)
        .aria_checked(move || pressed(chosen()))
        .aria_label(move || Some(heard()))
        .track_focus(focus)
        .focusable()
        .tab_stop(chosen)
        .on_click(move |_| b.choose(key.get_untracked()))
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Space) || ev.is(NamedKey::Enter) {
                b.choose(key.get_untracked());
                return true;
            }
            for k in [
                NamedKey::ArrowLeft,
                NamedKey::ArrowRight,
                NamedKey::ArrowUp,
                NamedKey::ArrowDown,
                NamedKey::Home,
                NamedKey::End,
            ] {
                if ev.is(k) {
                    return b.step(&key.get_untracked(), k);
                }
            }
            false
        })
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .flex_grow(1.0)
        .flex_basis(0.0)
        .min_width(280.0)
        .cursor(Cursor::Pointer)
        .radius(move || c.get().radius.lg)
        .border(move || if chosen() { 2.0 } else { 1.0 })
        .border_color(move || if chosen() { c.get().fg } else { c.get().border })
        .transition(Properties::BORDER_COLOR)
        .duration_ms(if motion::reduced() { 0.0 } else { 150.0 })
        .overflow(Overflow::Hidden)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(10.0)
                .padding(12.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(
                    div()
                        .aria_hidden(true)
                        .size(16.0)
                        .margin_top(2.0)
                        .flex_shrink(0.0)
                        .radius(8.0)
                        .border(move || if chosen() { 5.0 } else { 1.5 })
                        .border_color(move || if chosen() { c.get().fg } else { c.get().fg_subtle }),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(2.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .child(
                                    text_bound(move || format!("Attempt {}", n()))
                                        .text_size(13.5)
                                        .font_weight(600),
                                )
                                .child(show(
                                    move || row.with_item(|a| a.recommended),
                                    move || {
                                        text("Recommended")
                                            .named("best-of-n-recommended")
                                            .padding_x(6.0)
                                            .padding_y(1.0)
                                            .radius(move || c.get().radius.sm)
                                            .background(move || c.get().fill)
                                            .text_size(11.0)
                                            .font_weight(500)
                                    },
                                )),
                        )
                        .child(
                            text_bound(move || row.with_item(|a| a.model.clone()))
                                .text_size(12.5)
                                .text_color(move || c.get().fg_muted)
                                .truncate(true)
                                .nowrap(true),
                        ),
                )
                .child(
                    div()
                        .aria_hidden(true)
                        .text_color(move || match status() {
                            AttemptStatus::Done => c.get().status.green.fg,
                            AttemptStatus::Failed => c.get().status.red.fg,
                            AttemptStatus::Running => c.get().fg_subtle,
                        })
                        .child(gui::component::dynamic_view(status, |s| {
                            icon(match s {
                                AttemptStatus::Done => Icon::CircleCheck,
                                AttemptStatus::Failed => Icon::CircleX,
                                AttemptStatus::Running => Icon::LoaderCircle,
                            })
                            .size(14.0)
                        })),
                ),
        )
        .child(
            div()
                .named("best-of-n-metrics")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .padding_y(4.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(metric(
                    c,
                    "Tests",
                    move || marks().tests,
                    move || {
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .child(show(
                                move || row.with_item(|a| a.tests.is_some()),
                                move || {
                                    let failed = move || row.with_item(|a| a.tests.is_some_and(|(p, t)| p < t));
                                    div()
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .gap(6.0)
                                        .child(
                                            div()
                                                .aria_hidden(true)
                                                .text_color(move || {
                                                    if failed() {
                                                        c.get().status.red.fg
                                                    } else {
                                                        c.get().status.green.fg
                                                    }
                                                })
                                                .child(
                                                    show(failed, || icon(Icon::CircleX).size(13.0))
                                                        .or_else(|| icon(Icon::CircleCheck).size(13.0)),
                                                ),
                                        )
                                        .child(
                                            text_bound(move || {
                                                row.with_item(|a| {
                                                    a.tests.map(|(p, t)| format!("{p}/{t}")).unwrap_or_default()
                                                })
                                            })
                                            .tabular_nums(true)
                                            .font_weight(500),
                                        )
                                        .child(show(failed, move || {
                                            text_bound(move || {
                                                row.with_item(|a| {
                                                    a.tests
                                                        .map(|(p, t)| format!("{} failed", t.saturating_sub(p)))
                                                        .unwrap_or_default()
                                                })
                                            })
                                            .text_color(move || c.get().status.red.fg)
                                        }))
                                },
                            ))
                            .child(show(
                                move || row.with_item(|a| a.tests.is_none()),
                                move || text("—").text_color(move || c.get().fg_subtle),
                            ))
                    },
                ))
                .child(metric(
                    c,
                    "Diff",
                    move || marks().diff,
                    move || {
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .child(counts(c, move || row.with_item(BestOfNAttempt::size)))
                            .child(
                                text_bound(move || {
                                    let n = row.with_item(|a| a.files.len());
                                    format!("{n} {}", if n == 1 { "file" } else { "files" })
                                })
                                .text_color(move || c.get().fg_muted),
                            )
                    },
                ))
                .child(metric(
                    c,
                    "Cost",
                    move || marks().cost,
                    move || {
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .child(
                                text_bound(move || {
                                    row.with_item(|a| a.cost_cents.map(format_cents).unwrap_or_else(|| "—".to_owned()))
                                })
                                .tabular_nums(true),
                            )
                            .child(
                                text_bound(move || {
                                    row.with_item(|a| {
                                        a.tokens
                                            .map(|t| format!("{} tokens", format_tokens(t)))
                                            .unwrap_or_default()
                                    })
                                })
                                .text_color(move || c.get().fg_muted),
                            )
                    },
                ))
                .child(metric(
                    c,
                    "Time",
                    move || marks().time,
                    move || {
                        div().child(
                            text_bound(move || {
                                row.with_item(|a| {
                                    a.duration_ms
                                        .map(|ms| format_seconds(ms / 1_000))
                                        .unwrap_or_else(|| "—".to_owned())
                                })
                            })
                            .tabular_nums(true),
                        )
                    },
                )),
        )
        .child(
            div()
                .named("best-of-n-summary")
                .padding(12.0)
                .min_height(72.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .text_size(12.5)
                .line_height(19.0)
                .child(
                    show(
                        move || status() == AttemptStatus::Running,
                        move || {
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(8.0)
                                .child(
                                    text_bound(move || {
                                        row.with_item(|a| a.activity.clone().unwrap_or_else(|| "Working".to_owned()))
                                    })
                                    .named("best-of-n-activity")
                                    .text_color(move || c.get().fg_muted)
                                    .shimmer(motion::shimmer()),
                                )
                                .child(bar(c, 180.0))
                        },
                    )
                    .or_else(move || {
                        show(
                            move || status() == AttemptStatus::Failed,
                            move || {
                                div()
                                    .named("best-of-n-error")
                                    .role(Role::Alert)
                                    .display(Display::Flex)
                                    .gap(6.0)
                                    .text_color(move || c.get().status.red.fg)
                                    .child(icon(Icon::CircleAlert).size(13.0).flex_shrink(0.0).margin_top(3.0))
                                    .child(text_bound(move || {
                                        row.with_item(|a| {
                                            a.error.clone().unwrap_or_else(|| "This attempt failed.".to_owned())
                                        })
                                    }))
                            },
                        )
                        .or_else(move || {
                            text_bound(move || row.with_item(|a| a.summary.clone()))
                                .text_color(move || if chosen() { c.get().fg } else { c.get().fg_muted })
                        })
                    }),
                ),
        )
        .child(
            div()
                .named("best-of-n-diff")
                .max_height(move || data.with(|p| p.diff_height))
                .overflow_y(Overflow::Scroll)
                .child(
                    show(
                        move || {
                            let path = b.shown_file();
                            row.with_item(|a| path.is_some_and(|p| a.files.iter().any(|f| f.path == p)))
                        },
                        move || {
                            line_list(c, diff_lines, Edge::Diff)
                                .padding_y(4.0)
                                .font_family(move || c.mono())
                                .text_size(12.0)
                                .line_height(20.0)
                        },
                    )
                    .or_else(move || {
                        text_bound(move || {
                            if status() == AttemptStatus::Running {
                                "No changes to this file yet".to_owned()
                            } else {
                                "This attempt did not change this file".to_owned()
                            }
                        })
                        .named("best-of-n-untouched")
                        .padding(12.0)
                        .text_size(12.5)
                        .text_color(move || c.get().fg_subtle)
                    }),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code::diff::diff_text;

    #[test]
    fn best_marks_only_finished_attempts_and_only_with_two_values() {
        let a = |id: &str, s: AttemptStatus| BestOfNAttempt::new(id, "m", s);
        let file = |n: usize| diff_text("a\n", &"b\n".repeat(n), "f.ts", 3);
        let all = vec![
            a("1", AttemptStatus::Done)
                .tests(Some((31, 31)))
                .cost_cents(Some(42))
                .files(vec![file(3)]),
            a("2", AttemptStatus::Done)
                .tests(Some((30, 31)))
                .cost_cents(Some(6))
                .files(vec![file(1)]),
            a("3", AttemptStatus::Running).tests(Some((40, 40))).cost_cents(Some(1)),
            a("4", AttemptStatus::Done)
                .tests(Some((32, 32)))
                .duration_ms(Some(9_000)),
        ];
        let m = best_marks(&all);
        assert_eq!(
            m.iter().map(|b| b.tests).collect::<Vec<_>>(),
            [false, false, false, true]
        );
        assert_eq!(
            m.iter().map(|b| b.cost).collect::<Vec<_>>(),
            [false, true, false, false]
        );
        assert_eq!(
            m.iter().map(|b| b.diff).collect::<Vec<_>>(),
            [false, true, false, false]
        );
        assert!(m.iter().all(|b| !b.time), "one value is no contest");
        assert_eq!(compared_files(&all), ["f.ts"]);
    }
}
