//! Error fix card: a build or runtime error with the agent's diagnosis and a one click fix. The lines around the
//! error show with the error line marked from its column; Fix it runs the fix's steps in place with a live clock;
//! once fixed the frame shows the replaced line as removed and the fix as added, the proof it worked and Undo fix.
//!
//! The card is an article named by the error. The error line reads Error here; the fix reads Removed and Added.
//! Steps read Done, Now, Next or Failed. The result is a polite live region, said once; a fix that did not work is
//! an alert that says what to do next. Fix it is described by the fix's title. The fixed message keeps its words
//! under a strike through.

use gui::component::{Row, dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, Role, div, icon, text, text_bound};
use shadcn::ShimmerExt;

use crate::agents::{DiffKind, DiffLine};
use crate::code::inline_hunk_review::{Edge, file_line};
use crate::code::parts::{Once, announcer, card, ghost, once_per, outline};
use crate::hooks::use_elapsed;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What kind of error.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ErrorKind {
    /// The build broke.
    Build,
    /// It threw while running.
    #[default]
    Runtime,
    /// The type checker refused it.
    Type,
    /// A test failed.
    Test,
}

impl ErrorKind {
    /// Its words.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Build => "Build error",
            Self::Runtime => "Runtime error",
            Self::Type => "Type error",
            Self::Test => "Test failure",
        }
    }
}

/// Where the fix is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ErrorFixPhase {
    /// Not started.
    #[default]
    Idle,
    /// Its steps are running.
    Fixing,
    /// It worked.
    Fixed,
    /// It did not work.
    Failed,
}

/// Where an error was thrown.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ErrorLocation {
    /// The file.
    pub path: String,
    /// Its line, from 1.
    pub line: usize,
    /// Its column, from 1.
    pub column: Option<usize>,
}

impl ErrorLocation {
    /// `path` at `line`, `column`.
    #[must_use]
    pub fn new(path: impl Into<String>, line: usize, column: Option<usize>) -> Self {
        Self {
            path: path.into(),
            line,
            column,
        }
    }

    /// The file's name with its line and column (`batch-row.tsx:14:30`).
    #[must_use]
    pub fn short(&self) -> String {
        let name = self.path.rsplit('/').next().unwrap_or(&self.path);
        match self.column {
            Some(col) => format!("{name}:{}:{col}", self.line),
            None => format!("{name}:{}", self.line),
        }
    }
}

/// What an error fix card shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ErrorFixCardProps {
    /// What kind of error.
    pub kind: ErrorKind,
    /// The error's name (`TypeError`).
    pub name: String,
    /// Its message.
    pub message: String,
    /// Where it was thrown.
    pub location: Option<ErrorLocation>,
    /// The lines around it.
    pub code: Option<String>,
    /// The number of the first of them.
    pub code_start: usize,
    /// The line that replaces the error line once fixed.
    pub fix_code: Option<String>,
    /// The agent's diagnosis.
    pub diagnosis: String,
    /// The diagnosis is still streaming.
    pub diagnosing: bool,
    /// The fix in one line.
    pub fix_title: String,
    /// The fix's steps.
    pub steps: Vec<String>,
    /// Where the fix is.
    pub phase: ErrorFixPhase,
    /// Steps done.
    pub steps_done: usize,
    /// What proves the fix worked.
    pub result: Option<String>,
    /// Why it did not, and what to do next.
    pub error: Option<String>,
    /// How often it happened (`12 times in 2 min`).
    pub occurrences: Option<String>,
    /// Read only: no actions.
    pub disabled: bool,
}

impl Default for ErrorFixCardProps {
    fn default() -> Self {
        Self {
            kind: ErrorKind::Runtime,
            name: String::new(),
            message: String::new(),
            location: None,
            code: None,
            code_start: 1,
            fix_code: None,
            diagnosis: String::new(),
            diagnosing: false,
            fix_title: String::new(),
            steps: Vec::new(),
            phase: ErrorFixPhase::Idle,
            steps_done: 0,
            result: None,
            error: None,
            occurrences: None,
            disabled: false,
        }
    }
}

impl ErrorFixCardProps {
    /// Error `name` saying `message`.
    #[must_use]
    pub fn new(name: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            message: message.into(),
            ..Self::default()
        }
    }

    setters!(
        kind: ErrorKind,
        name: String,
        message: String,
        location: Option<ErrorLocation>,
        code: Option<String>,
        code_start: usize,
        fix_code: Option<String>,
        diagnosis: String,
        diagnosing: bool,
        fix_title: String,
        steps: Vec<String>,
        phase: ErrorFixPhase,
        steps_done: usize,
        result: Option<String>,
        error: Option<String>,
        occurrences: Option<String>,
        disabled: bool,
    );
}

/// How a line of the frame shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FrameMark {
    /// A line around the error.
    Context,
    /// The error line, marked from the column.
    Error,
    /// The error line, replaced.
    Removed,
    /// The line that replaced it.
    Added,
}

/// One line of the code frame.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FrameLine {
    /// How it shows.
    pub mark: FrameMark,
    /// Its number.
    pub number: usize,
    /// Its text.
    pub text: String,
}

/// The code frame of `p`: its lines, the error line marked, or once fixed replaced by the fix.
#[must_use]
pub fn frame_lines(p: &ErrorFixCardProps) -> Vec<FrameLine> {
    let Some(code) = &p.code else {
        return Vec::new();
    };
    let at = p.location.as_ref().map(|l| l.line);
    let fixed = p.phase == ErrorFixPhase::Fixed;
    let mut out = Vec::new();
    for (i, t) in code.lines().enumerate() {
        let number = p.code_start.saturating_add(i);
        let line = |mark, text: &str| FrameLine {
            mark,
            number,
            text: text.to_owned(),
        };
        if Some(number) != at {
            out.push(line(FrameMark::Context, t));
        } else if let (true, Some(fix)) = (fixed, &p.fix_code) {
            out.push(line(FrameMark::Removed, t));
            for f in fix.lines() {
                out.push(line(FrameMark::Added, f));
            }
        } else {
            out.push(line(FrameMark::Error, t));
        }
    }
    out
}

/// An error fix card being built.
#[must_use]
pub struct ErrorFixCard {
    props: Value<ErrorFixCardProps>,
    fix: Option<Callback<()>>,
    undo: Option<Callback<()>>,
    locate: Option<Callback<ErrorLocation>>,
}

/// An error fix card of `props`.
pub fn error_fix_card<M>(props: impl IntoValue<ErrorFixCardProps, M>) -> ErrorFixCard {
    ErrorFixCard {
        props: props.into_value(),
        fix: None,
        undo: None,
        locate: None,
    }
}

impl ErrorFixCard {
    /// Hears Fix it and Try another fix.
    pub fn on_fix(mut self, f: impl Fn() + 'static) -> Self {
        self.fix = Some(Callback::new(move |()| f()));
        self
    }

    /// Hears Undo fix.
    pub fn on_undo(mut self, f: impl Fn() + 'static) -> Self {
        self.undo = Some(Callback::new(move |()| f()));
        self
    }

    /// Hears the location chosen.
    pub fn on_location_select(mut self, f: impl Fn(ErrorLocation) + 'static) -> Self {
        self.locate = Some(Callback::new(f));
        self
    }
}

/// Report `f` once for the card's state now (`sent`): a second press before the host answers is the same request.
fn call(f: Option<&Callback<()>>, sent: Once) {
    if let Some(f) = f
        && sent.take()
    {
        let _ = f.call(());
    }
}

impl IntoElement for ErrorFixCard {
    fn into_element(self) -> Element {
        let Self {
            props,
            fix,
            undo,
            locate,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let phase = move || data.with(|p| p.phase);
            let fixed = move || phase() == ErrorFixPhase::Fixed;
            let clock = use_elapsed(move || phase() == ErrorFixPhase::Fixing);
            let (can_fix, can_undo, can_locate) = (fix.is_some(), undo.is_some(), locate.is_some());
            let header = div()
                .display(Display::Flex)
                .gap(10.0)
                .child(
                    div()
                        .margin_top(2.0)
                        .aria_hidden(true)
                        .child(dynamic_view(fixed, move |done| {
                            let done = *done;
                            icon(if done { Icon::CircleCheck } else { Icon::CircleX })
                                .size(16.0)
                                .text_color(move || {
                                    if done {
                                        c.get().status.green.fg
                                    } else {
                                        c.get().status.red.fg
                                    }
                                })
                                .animation(motion::swap_in(0.9))
                        })),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(4.0)
                        .min_width(0.0)
                        .flex_grow(1.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .flex_wrap(true)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .text_size(11.5)
                                .text_color(move || c.get().fg_muted)
                                .child(
                                    text_bound(move || {
                                        data.with(|p| {
                                            let k = p.kind.label();
                                            if p.phase == ErrorFixPhase::Fixed {
                                                format!("{k}, fixed")
                                            } else {
                                                k.to_owned()
                                            }
                                        })
                                    })
                                    .text_color(move || {
                                        if fixed() {
                                            c.get().status.green.fg
                                        } else {
                                            c.get().fg_muted
                                        }
                                    }),
                                )
                                .child(show(
                                    move || data.with(|p| p.location.is_some()),
                                    move || {
                                        let locate = locate.clone();
                                        let short = move || {
                                            data.with(|p| {
                                                p.location.as_ref().map(ErrorLocation::short).unwrap_or_default()
                                            })
                                        };
                                        div()
                                            .display(Display::Flex)
                                            .gap(6.0)
                                            .child(text("\u{00B7}").aria_hidden(true))
                                            .child(
                                                show(
                                                    move || can_locate,
                                                    move || {
                                                        let locate = locate.clone();
                                                        shadcn::button(
                                                            shadcn::ButtonVariant::Link,
                                                            shadcn::ButtonSize::Xs,
                                                        )
                                                        .named("error-fix-location")
                                                        .into_div()
                                                        .aria_label(move || Some(format!("Open {}", short())))
                                                        .height(16.0)
                                                        .padding(0.0)
                                                        .font_family(move || c.mono())
                                                        .text_size(11.5)
                                                        .text_color(move || c.get().fg_muted)
                                                        .on_click(move |_| {
                                                            if let (Some(f), Some(l)) = (
                                                                &locate,
                                                                gui::untrack(|| data.with(|p| p.location.clone())),
                                                            ) {
                                                                let _ = f.call(l);
                                                            }
                                                        })
                                                        .child(text_bound(short))
                                                    },
                                                )
                                                .or_else(move || text_bound(short).font_family(move || c.mono())),
                                            )
                                    },
                                ))
                                .child(show(
                                    move || data.with(|p| p.occurrences.is_some()),
                                    move || {
                                        div()
                                            .display(Display::Flex)
                                            .gap(6.0)
                                            .child(text("\u{00B7}").aria_hidden(true))
                                            .child(text_bound(move || {
                                                data.with(|p| p.occurrences.clone().unwrap_or_default())
                                            }))
                                    },
                                )),
                        )
                        .child(
                            div()
                                .named("error-fix-message")
                                .display(Display::Flex)
                                .flex_wrap(true)
                                .font_family(move || c.mono())
                                .text_size(13.0)
                                .line_height(20.0)
                                .child(
                                    text_bound(move || data.with(|p| format!("{}: {}", p.name, p.message)))
                                        .line_through(fixed)
                                        .text_color(move || if fixed() { c.get().fg_subtle } else { c.get().fg }),
                                ),
                        ),
                );
            let frame = show(
                move || data.with(|p| p.code.is_some()),
                move || {
                    div()
                        .named("error-fix-frame")
                        .role(Role::Table)
                        .aria_label("Code")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .padding_y(6.0)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .radius(move || c.get().radius.lg)
                        .overflow(Overflow::Hidden)
                        .font_family(move || c.mono())
                        .text_size(12.5)
                        .line_height(20.0)
                        .child(each(
                            move || data.with(frame_lines),
                            |l: &FrameLine| (l.mark, l.number),
                            move |row| frame_row(c, data, row),
                        ))
                },
            );
            let diagnosis = div()
                .named("error-fix-diagnosis")
                .display(Display::Flex)
                .gap(8.0)
                .text_size(12.5)
                .line_height(24.0)
                .text_color(move || c.get().fg_muted)
                .child(
                    icon(Icon::Sparkles)
                        .size(12.0)
                        .margin_top(6.0)
                        .flex_shrink(0.0)
                        .aria_hidden(true),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .gap(4.0)
                        .child(text_bound(move || data.with(|p| p.diagnosis.clone())))
                        .child(show(
                            move || data.with(|p| p.diagnosing),
                            || text("Diagnosing").shimmer(motion::shimmer()),
                        )),
                );
            let steps = show(
                move || data.with(|p| p.phase != ErrorFixPhase::Idle && !p.steps.is_empty()),
                move || {
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .child(
                            div()
                                .named("error-fix-steps")
                                .role(Role::List)
                                .aria_label("Fix steps")
                                .display(Display::Flex)
                                .flex_wrap(true)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .flex_grow(1.0)
                                .child(each(
                                    move || data.with(|p| p.steps.iter().cloned().enumerate().collect::<Vec<_>>()),
                                    |s: &(usize, String)| s.0,
                                    move |row| step_item(c, data, row),
                                )),
                        )
                        .child(show(
                            move || phase() == ErrorFixPhase::Fixing,
                            move || {
                                text_bound(move || format!("{} s", clock.seconds()))
                                    .named("error-fix-clock")
                                    .aria_hidden(true)
                                    .text_size(11.5)
                                    .text_color(move || c.get().fg_subtle)
                            },
                        ))
                },
            );
            let footer = show(
                move || !data.with(|p| p.disabled),
                move || {
                    let (fix_a, undo_a) = (fix.clone(), undo.clone());
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(12.0)
                        .child(show(
                            move || phase() == ErrorFixPhase::Failed && data.with(|p| p.error.is_some()),
                            move || {
                                div()
                                    .named("error-fix-error")
                                    .role(Role::Alert)
                                    .padding_x(12.0)
                                    .padding_y(8.0)
                                    .radius(move || c.get().radius.md)
                                    .background(move || c.get().status.red.bg)
                                    .text_size(12.0)
                                    .line_height(20.0)
                                    .child(text_bound(move || data.with(|p| p.error.clone().unwrap_or_default())))
                            },
                        ))
                        .child(show(
                            move || phase() == ErrorFixPhase::Fixing,
                            move || {
                                text_bound(move || data.with(|p| format!("Fixing: {}", p.fix_title)))
                                    .text_size(12.0)
                                    .font_weight(500)
                                    .text_color(move || c.get().fg_muted)
                            },
                        ))
                        .child(show(
                            move || matches!(phase(), ErrorFixPhase::Idle | ErrorFixPhase::Failed) && can_fix,
                            move || {
                                let f = fix_a.clone();
                                let sent = once_per(move || data.get());
                                let again = move || phase() == ErrorFixPhase::Failed;
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(8.0)
                                    .child(
                                        outline("error-fix-fix")
                                            .aria_description(move || data.with(|p| p.fix_title.clone()))
                                            .disabled(move || data.with(|p| p.diagnosing))
                                            .unavailable(move || sent.sent())
                                            .opacity(move || if data.with(|p| p.diagnosing) { 0.5 } else { 1.0 })
                                            .on_click(move |_| {
                                                if !gui::untrack(|| data.with(|p| p.diagnosing)) {
                                                    call(f.as_ref(), sent);
                                                }
                                            })
                                            .child(dynamic_view(again, |a| {
                                                icon(if *a { Icon::RotateCcw } else { Icon::Check }).size(13.0)
                                            }))
                                            .child(text_bound(move || {
                                                if again() { "Try another fix" } else { "Fix it" }.to_owned()
                                            })),
                                    )
                                    .child(
                                        text_bound(move || data.with(|p| p.fix_title.clone()))
                                            .aria_hidden(true)
                                            .text_size(12.0)
                                            .text_color(move || c.get().fg_muted),
                                    )
                            },
                        ))
                        .child(show(fixed, move || {
                            let u = undo_a.clone();
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .text_size(12.0)
                                .child(
                                    icon(Icon::Check)
                                        .size(13.0)
                                        .aria_hidden(true)
                                        .text_color(move || c.get().status.green.fg),
                                )
                                .child(
                                    text_bound(move || {
                                        data.with(|p| p.result.clone().unwrap_or_else(|| "Fixed".to_owned()))
                                    })
                                    .flex_grow(1.0),
                                )
                                .child(show(
                                    move || can_undo,
                                    move || {
                                        let u = u.clone();
                                        let sent = once_per(move || data.get());
                                        ghost("error-fix-undo")
                                            .unavailable(move || sent.sent())
                                            .on_click(move |_| call(u.as_ref(), sent))
                                            .child(icon(crate::code::glyphs::undo()).size(13.0))
                                            .child(text("Undo fix"))
                                    },
                                ))
                        }))
                },
            );
            card(c, "error-fix-card")
                .role(Role::Article)
                .aria_label(move || Some(data.with(|p| format!("{}: {}", p.name, p.message))))
                .position(Position::Relative)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(14.0)
                .padding(16.0)
                .child(announcer("error-fix-said", move || {
                    data.with(|p| match p.phase {
                        ErrorFixPhase::Fixed => p.result.clone().unwrap_or_else(|| "Fixed".to_owned()),
                        _ => String::new(),
                    })
                }))
                .child(header)
                .child(frame)
                .child(diagnosis)
                .child(steps)
                .child(footer)
                .into_element()
        })
        .into_element()
    }
}

fn frame_row(c: ChatcnHandle, data: Computed<ErrorFixCardProps>, row: Row<FrameLine, (FrameMark, usize)>) -> Element {
    dynamic_view(
        move || row.with_item(|l| l.mark),
        move |mark| {
            if *mark == FrameMark::Error {
                return error_row(c, data, row).into_element();
            }
            let kind = match *mark {
                FrameMark::Added => DiffKind::Added,
                FrameMark::Removed => DiffKind::Removed,
                _ => DiffKind::Context,
            };
            file_line(
                c,
                move || {
                    row.with_item(|l| {
                        let n = Some(l.number);
                        DiffLine::new(kind, l.text.clone(), n, n)
                    })
                },
                Edge::Diff,
            )
            .into_element()
        },
    )
    .into_element()
}

/// The error line: a red edge and fill, its words heard as Error here, the run from the column underlined.
fn error_row(c: ChatcnHandle, data: Computed<ErrorFixCardProps>, row: Row<FrameLine, (FrameMark, usize)>) -> Div {
    let col = move || {
        data.with(|p| p.location.as_ref().and_then(|l| l.column))
            .unwrap_or(1)
            .saturating_sub(1)
    };
    let split = move || {
        row.with_item(|l| {
            let at = l.text.char_indices().nth(col()).map_or(l.text.len(), |(i, _)| i);
            let (a, b) = l.text.split_at(at);
            (a.to_owned(), b.to_owned())
        })
    };
    div()
        .named("error-fix-error-line")
        .role(Role::Row)
        .aria_label(move || Some(row.with_item(|l| format!("Error here, line {}: {}", l.number, l.text))))
        .display(Display::Flex)
        .align_items(Align::Start)
        .padding_right(14.0)
        .background(move || c.get().status.red.bg)
        .child(
            div()
                .width(2.0)
                .align_self(Align::Stretch)
                .flex_shrink(0.0)
                .background(move || c.get().status.red.fg),
        )
        .child(
            text_bound(move || row.with_item(|l| l.number.to_string()))
                .aria_hidden(true)
                .width(44.0)
                .flex_shrink(0.0)
                .padding_right(10.0)
                .text_align(TextAlign::Right)
                .tabular_nums(true)
                .text_color(move || c.get().fg_subtle),
        )
        // The sign column the frame's other lines keep.
        .child(div().width(16.0).flex_shrink(0.0))
        .child(
            div()
                .aria_hidden(true)
                .display(Display::Flex)
                .flex_wrap(true)
                .min_width(0.0)
                .child(text_bound(move || split().0))
                .child(
                    text_bound(move || split().1)
                        .underline(true)
                        .text_color(move || c.get().status.red.fg),
                ),
        )
}

fn step_item(c: ChatcnHandle, data: Computed<ErrorFixCardProps>, row: Row<(usize, String), usize>) -> Div {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum At {
        Done,
        Now,
        Next,
        Failed,
    }
    let at = move || {
        let i = row.with_item(|s| s.0);
        data.with(|p| match p.phase {
            ErrorFixPhase::Fixed => At::Done,
            _ if i < p.steps_done => At::Done,
            ErrorFixPhase::Fixing if i == p.steps_done => At::Now,
            ErrorFixPhase::Failed if i == p.steps_done => At::Failed,
            _ => At::Next,
        })
    };
    div()
        .named("error-fix-step")
        .role(Role::ListItem)
        .aria_label(move || {
            let w = match at() {
                At::Done => "Done",
                At::Now => "Now",
                At::Next => "Next",
                At::Failed => "Failed",
            };
            Some(format!("{w}: {}", row.with_item(|s| s.1.clone())))
        })
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .text_size(12.0)
        .child(show(
            move || row.with_item(|s| s.0 > 0),
            move || {
                div()
                    .width(16.0)
                    .height(1.0)
                    .margin_right(2.0)
                    .background(move || c.get().border_strong)
            },
        ))
        .child(div().aria_hidden(true).child(dynamic_view(at, move |a| {
            match *a {
                At::Done => icon(Icon::Check)
                    .size(12.0)
                    .text_color(move || c.get().status.green.fg)
                    .into_element(),
                At::Now => shadcn::spinner().size(12.0).into_element(),
                At::Failed => icon(Icon::CircleX)
                    .size(12.0)
                    .text_color(move || c.get().status.red.fg)
                    .into_element(),
                At::Next => div()
                    .size(4.0)
                    .radius(2.0)
                    .margin_x(4.0)
                    .background(move || c.get().fg_subtle)
                    .into_element(),
            }
        })))
        .child(
            text_bound(move || row.with_item(|s| s.1.clone()))
                .aria_hidden(true)
                .font_weight(move || if at() == At::Now { 500 } else { 400 })
                .text_color(move || match at() {
                    At::Now => c.get().fg,
                    At::Failed => c.get().status.red.fg,
                    At::Done | At::Next => c.get().fg_muted,
                }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_marks_the_error_line_and_once_fixed_replaces_it() {
        let p = ErrorFixCardProps::new("TypeError", "x")
            .location(Some(ErrorLocation::new("a/b.ts", 12, Some(3))))
            .code(Some("a\nb\nc".to_owned()))
            .code_start(11)
            .fix_code(Some("B".to_owned()));
        let marks = |p: &ErrorFixCardProps| frame_lines(p).iter().map(|l| (l.mark, l.number)).collect::<Vec<_>>();
        assert_eq!(
            marks(&p),
            [
                (FrameMark::Context, 11),
                (FrameMark::Error, 12),
                (FrameMark::Context, 13)
            ]
        );
        let fixed = p.clone().phase(ErrorFixPhase::Fixed);
        assert_eq!(
            marks(&fixed),
            [
                (FrameMark::Context, 11),
                (FrameMark::Removed, 12),
                (FrameMark::Added, 12),
                (FrameMark::Context, 13)
            ]
        );
        assert_eq!(ErrorLocation::new("a/b.ts", 12, Some(3)).short(), "b.ts:12:3");
    }
}
