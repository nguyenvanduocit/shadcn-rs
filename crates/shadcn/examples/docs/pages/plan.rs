//! What an agent means to do and how far it got: a plan, a to-do queue and
//! the tasks it works through.

use gui::prelude::*;
use gui::{Div, Element, Icon, Model, ScenarioError, Signal, div, icon, text};
use shadcn::{TraceStatus, spinner, trace, trace_collapsible, trace_description, trace_icon, trace_line, trace_title};

use super::thread::{Follow, Script, after, assistant_turn, replay, stream, thread, user_turn, wait};
use crate::{Render, Shot, demo, page};

/// How far a step of a plan or a to-do has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Progress {
    Done,
    Running,
    Pending,
}

impl gui::component::Choice for Progress {}

impl Progress {
    /// Step `index` when `current` steps are done.
    fn of(index: usize, current: usize) -> Self {
        match index.cmp(&current) {
            std::cmp::Ordering::Less => Self::Done,
            std::cmp::Ordering::Equal => Self::Running,
            std::cmp::Ordering::Greater => Self::Pending,
        }
    }

    fn glyph(self) -> Icon {
        match self {
            Self::Done => Icon::CircleCheck,
            Self::Running => Icon::CircleDot,
            Self::Pending => Icon::Circle,
        }
    }
}

/// A collapsible row: `line` and, while `open`, `content`.
fn fold(open: &Signal<bool>, line: impl IntoElement, content: impl FnOnce(Div) -> Div) -> Element {
    trace_collapsible()
        .model(Model::bind(*open))
        .trigger(false, line)
        .content(content)
        .into_element()
}

fn line(status: Option<TraceStatus>, glyph: impl IntoElement, title: &str) -> Div {
    trace_line(status).child(trace_icon(glyph)).child(trace_title(title))
}

const PLAN_STEPS: [&str; 4] = [
    "Install @base-ui/react",
    "Replace the Radix imports",
    "Rename asChild to render",
    "Run the type checker",
];
const PLAN_QUESTION: &str = "Migrate the dialog components to Base UI.";
const PLAN_ANSWER: &str = "Migrated Dialog and AlertDialog. The type checker passes.";

/// PlanDemo: a plan whose steps tick off one by one.
#[derive(Clone)]
struct Plan {
    script: Script,
    replied: Signal<bool>,
    /// Steps done; `None` before the plan arrives.
    done: Signal<Option<usize>>,
    answer: Signal<String>,
    open: Signal<bool>,
}

impl Plan {
    fn new() -> Self {
        Self {
            script: Script::new("plan busy"),
            replied: Signal::new(true),
            done: Signal::new(Some(PLAN_STEPS.len())),
            answer: Signal::new(PLAN_ANSWER.to_owned()),
            open: Signal::new(true),
        }
    }

    fn replay(&self) {
        self.replied.set(false);
        self.done.set(None);
        self.answer.set(String::new());
        self.open.set(true);
        let (replied, done) = (self.replied, self.done);
        let mut steps = vec![after(300, move || {
            replied.set(true);
            done.set(Some(0));
        })];
        for i in 1..=PLAN_STEPS.len() {
            let done = self.done;
            steps.push(after(1200, move || done.set(Some(i))));
        }
        steps.extend(stream(&self.answer, PLAN_ANSWER, 20));
        self.script.play(steps);
    }

    fn view(&self) -> Div {
        let done = self.done;
        let body = {
            let script = self.script.clone();
            let head = gui::component::dynamic_view(
                move || (done.get().unwrap_or_default(), script.busy()),
                |&(n, live)| {
                    let status = (live && n < PLAN_STEPS.len()).then_some(TraceStatus::Running);
                    line(status, icon(Icon::Route), "Plan: migrate to Base UI")
                        .child(trace_description(format!("{n} of {} done", PLAN_STEPS.len())))
                },
            );
            let rows = PLAN_STEPS.iter().enumerate().map(|(i, title)| {
                let script = self.script.clone();
                gui::component::dynamic_view(
                    move || (Progress::of(i, done.get().unwrap_or_default()), script.busy()),
                    move |&(p, live)| {
                        let status = match p {
                            Progress::Pending => Some(TraceStatus::Pending),
                            Progress::Running if live => Some(TraceStatus::Running),
                            _ => None,
                        };
                        line(status, icon(p.glyph()), title)
                    },
                )
            });
            trace()
                .child(fold(&self.open, head, |c| c.child(trace().children(rows))))
                .into_element()
        };
        let replied = self.replied;
        let answer = self.answer;
        let me = self.clone();
        thread()
            .child(user_turn(PLAN_QUESTION))
            .child(gui::component::show(
                move || replied.get(),
                move || {
                    let body = body.clone();
                    assistant_turn([
                        gui::component::show(move || done.get().is_some(), move || body.clone()).into_element(),
                        super::thread::said_bound(move || answer.get()),
                    ])
                },
            ))
            .child(replay(&self.script, move || me.replay()))
    }
}

fn plan_description(open: &Signal<bool>) -> Div {
    const STEPS: [&str; 4] = [
        "Add a dark variant to the theme tokens",
        "Read the theme from a cookie on the server",
        "Add a toggle to the settings page",
        "Check contrast on the charts",
    ];
    let head = line(None, icon(Icon::Route), "Plan: add dark mode")
        .child(trace_description(format!("1 of {} done", STEPS.len())));
    let rows = STEPS.iter().enumerate().map(|(i, step)| {
        let (status, glyph) = if i == 0 {
            (None, Icon::CircleCheck)
        } else {
            (Some(TraceStatus::Pending), Icon::Circle)
        };
        line(status, icon(glyph), step)
    });
    trace().max_width(384.0).child(fold(open, head, |c| {
        c.display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(text(
                "Store the theme in a cookie so the server renders the right one and the page does not flash on load.",
            ))
            .child(trace().children(rows))
    }))
}

const TODOS: [&str; 4] = [
    "Add a dark variant to the theme tokens",
    "Read the theme from a cookie",
    "Add a toggle to the settings page",
    "Check contrast on the charts",
];
const QUEUE_QUESTION: &str = "Add dark mode to the settings page.";
const QUEUE_ANSWER: &str = "Dark mode is in. The toggle is under Settings, Appearance.";

/// QueueDemo: a to-do list the agent rewrites as it works.
#[derive(Clone)]
struct Queue {
    script: Script,
    /// To-dos done in the last list written; `None` before the first.
    done: Signal<Option<usize>>,
    answer: Signal<String>,
    /// The "to do" and "completed" sections' open state.
    open: [Signal<bool>; 2],
}

impl Queue {
    fn new() -> Self {
        Self {
            script: Script::new("queue busy"),
            done: Signal::new(Some(TODOS.len())),
            answer: Signal::new(QUEUE_ANSWER.to_owned()),
            open: [Signal::new(true), Signal::new(true)],
        }
    }

    fn replay(&self) {
        self.done.set(None);
        self.answer.set(String::new());
        for o in &self.open {
            o.set(true);
        }
        let mut steps = Vec::new();
        for i in 0..=TODOS.len() {
            let done = self.done;
            steps.push(after(if i == 0 { 0 } else { 1400 }, move || done.set(Some(i))));
        }
        steps.extend(stream(&self.answer, QUEUE_ANSWER, 20).into_iter().map(|s| s.lead(20)));
        self.script.play(steps);
    }

    fn view(&self) -> Div {
        let answer = self.answer;
        let done = self.done;
        let body = {
            let sections = [(false, Icon::ListTodo), (true, Icon::ListChecks)]
                .into_iter()
                .zip(self.open)
                .map(|((complete, glyph), open)| {
                    let list = move || {
                        TODOS
                            .iter()
                            .enumerate()
                            .filter_map(|(i, &todo)| {
                                let p = Progress::of(i, done.get().unwrap_or_default());
                                ((p == Progress::Done) == complete).then_some((todo, p))
                            })
                            .collect::<Vec<_>>()
                    };
                    let script = self.script.clone();
                    gui::component::show(
                        move || !list().is_empty(),
                        move || {
                            let head = gui::component::dynamic_view(
                                move || list().len(),
                                move |n| {
                                    line(
                                        None,
                                        icon(glyph),
                                        &format!("{n} {}", if complete { "completed" } else { "to do" }),
                                    )
                                },
                            );
                            let script = script.clone();
                            let rows = gui::component::each(
                                list,
                                |(todo, _)| *todo,
                                move |row| {
                                    let script = script.clone();
                                    gui::component::dynamic_view(
                                        move || (row.with_item(|(_, p)| *p), script.busy()),
                                        move |&(p, busy)| {
                                            line(
                                                (busy && p == Progress::Running).then_some(TraceStatus::Running),
                                                icon(p.glyph()),
                                                row.key(),
                                            )
                                        },
                                    )
                                },
                            );
                            fold(&open, head, |c| c.child(trace().child(rows)))
                        },
                    )
                });
            trace().children(sections).into_element()
        };
        let replied = move || done.get().is_some() || !answer.with(String::is_empty);
        let me = self.clone();
        thread()
            .child(user_turn(QUEUE_QUESTION))
            .child(gui::component::show(replied, move || {
                let body = body.clone();
                assistant_turn([
                    gui::component::show(move || done.get().is_some(), move || body.clone()).into_element(),
                    super::thread::said_bound(move || answer.get()),
                ])
            }))
            .child(replay(&self.script, move || me.replay()))
    }
}

/// QueueDescriptionsDemo's to-dos: title, what it is about, whether done.
const DESCRIBED: [(&str, Option<&str>, bool); 5] = [
    (
        "Write the migration guide",
        Some("Cover the renamed props and the new data attributes."),
        true,
    ),
    ("Add a changeset", None, true),
    (
        "Fix the focus ring on the select trigger",
        Some("It is clipped by overflow-hidden on the field."),
        false,
    ),
    ("Update the registry snapshots", None, false),
    (
        "Add tests for the combobox",
        Some("Typing, clearing and keyboard selection."),
        false,
    ),
];

/// The open state of QueueDescriptionsDemo's sections and of each to-do.
struct Described {
    sections: [Signal<bool>; 2],
    todos: [Signal<bool>; 5],
}

impl Described {
    fn new() -> Self {
        Self {
            sections: [Signal::new(true), Signal::new(false)],
            todos: std::array::from_fn(|_| Signal::new(false)),
        }
    }

    fn view(&self) -> Div {
        let todo_row = |(title, description, done): (&str, Option<&str>, bool), open: &Signal<bool>| {
            let row = line(None, icon(if done { Icon::CircleCheck } else { Icon::Circle }), title);
            match description {
                Some(d) => fold(open, row, |c| c.child(text(d))),
                None => row.into_element(),
            }
        };
        let section = |done: bool, glyph: Icon, open: &Signal<bool>| {
            let list: Vec<_> = DESCRIBED
                .iter()
                .zip(&self.todos)
                .filter(|((_, _, d), _)| *d == done)
                .collect();
            let title = if done {
                format!("{} completed", list.len())
            } else {
                format!("{} to do", list.len())
            };
            fold(open, line(None, icon(glyph), &title), |c| {
                c.child(trace().children(list.into_iter().map(|(t, o)| todo_row(*t, o))))
            })
        };
        let [pending, completed] = &self.sections;
        trace()
            .max_width(384.0)
            .child(section(false, Icon::ListTodo, pending))
            .child(section(true, Icon::ListChecks, completed))
    }
}

/// A task's titles while running and when finished, and its steps'.
struct TaskScript {
    title: [&'static str; 2],
    steps: &'static [[&'static str; 2]],
}

const TASKS: [TaskScript; 2] = [
    TaskScript {
        title: ["Finding the project files", "Found the project files"],
        steps: &[
            ["Searching for useSeoMeta", "Searched for useSeoMeta"],
            ["Reading app/layout.tsx", "Read app/layout.tsx"],
            ["Reading app/page.tsx", "Read app/page.tsx"],
        ],
    },
    TaskScript {
        title: ["Updating the page metadata", "Updated the page metadata"],
        steps: &[
            ["Editing app/layout.tsx", "Edited app/layout.tsx"],
            ["Editing app/page.tsx", "Edited app/page.tsx"],
        ],
    },
];
const TASK_QUESTION: &str = "Add Open Graph metadata to the home page.";
const TASK_ANSWER: &str =
    "Added Open Graph defaults to app/layout.tsx and a title, description and image for the home page in app/page.tsx.";

/// TaskDemo: tasks that open while they run and fold once done.
#[derive(Clone)]
struct Tasks {
    script: Script,
    /// Each task's steps done; `None` before it starts.
    done: [Signal<Option<usize>>; 2],
    answer: Signal<String>,
    open: [Follow; 2],
}

impl Tasks {
    fn new() -> Self {
        Self {
            script: Script::new("task busy"),
            done: TASKS.each_ref().map(|t| Signal::new(Some(t.steps.len()))),
            answer: Signal::new(TASK_ANSWER.to_owned()),
            open: [Follow::new(false), Follow::new(false)],
        }
    }

    fn replay(&self) {
        for (d, o) in self.done.iter().zip(&self.open) {
            d.set(None);
            o.reset(false);
        }
        self.answer.set(String::new());
        let mut steps = Vec::new();
        for ((task, done), open) in TASKS.iter().zip(&self.done).zip(&self.open) {
            for n in 0..=task.steps.len() {
                let (done, open) = (*done, open.clone());
                let running = n < task.steps.len();
                steps.push(after(if steps.is_empty() { 0 } else { 900 }, move || {
                    done.set(Some(n));
                    open.follow(running);
                }));
            }
        }
        steps.extend(stream(&self.answer, TASK_ANSWER, 20).into_iter().map(|s| s.lead(900)));
        self.script.play(steps);
    }

    fn view(&self) -> Div {
        let answer = self.answer;
        let rows: Vec<_> = TASKS
            .iter()
            .zip(self.done)
            .zip(&self.open)
            .map(|((task, done), open)| {
                let script = self.script.clone();
                let status = move || {
                    if done.get().is_some_and(|n| n >= task.steps.len()) {
                        None
                    } else if script.busy() {
                        Some(TraceStatus::Running)
                    } else {
                        Some(TraceStatus::Error)
                    }
                };
                let failed = status.clone();
                let head = gui::component::dynamic_view(status, move |&status| {
                    let mark = match status {
                        Some(TraceStatus::Running) => spinner().into_element(),
                        Some(TraceStatus::Error) => icon(Icon::CircleAlert).into_element(),
                        _ => icon(Icon::CircleCheck).into_element(),
                    };
                    let [running, ended] = task.title;
                    trace_line(status)
                        .child(trace_icon(mark))
                        .child(trace_title(if status.is_none() { ended } else { running }))
                });
                let steps = task.steps.iter().enumerate().map(|(i, &[running, ended])| {
                    let script = self.script.clone();
                    gui::component::show(
                        move || done.get().is_some_and(|n| i <= n),
                        move || {
                            let script = script.clone();
                            gui::component::dynamic_view(
                                move || {
                                    if done.get().is_some_and(|n| i < n) {
                                        None
                                    } else if script.busy() {
                                        Some(TraceStatus::Running)
                                    } else {
                                        Some(TraceStatus::Error)
                                    }
                                },
                                move |&status| {
                                    trace_line(status).child(trace_title(if status.is_none() {
                                        ended
                                    } else {
                                        running
                                    }))
                                },
                            )
                        },
                    )
                });
                let row = trace_collapsible()
                    .model(Model::bind(open.open))
                    .trigger(move || failed() == Some(TraceStatus::Error), head)
                    .content(|c| c.child(trace().children(steps)))
                    .into_element();
                gui::component::show(move || done.get().is_some(), move || row.clone())
            })
            .collect();
        let done = self.done;
        let visible = move || done.iter().any(|d| d.get().is_some());
        let replied = move || visible() || !answer.with(String::is_empty);
        let body = trace().children(rows).into_element();
        let me = self.clone();
        thread()
            .child(user_turn(TASK_QUESTION))
            .child(gui::component::show(replied, move || {
                let body = body.clone();
                assistant_turn([
                    gui::component::show(visible, move || body.clone()).into_element(),
                    super::thread::said_bound(move || answer.get()),
                ])
            }))
            .child(replay(&self.script, move || me.replay()))
    }
}

pub fn render() -> Render {
    let plan = Plan::new();
    let described_plan = Signal::labeled("plan open", true);
    let queue = Queue::new();
    let described = Described::new();
    let tasks = Tasks::new();
    page(
        "Plan",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(40.0)
            .child(demo("PlanDemo.vue", plan.view()))
            .child(demo("PlanDescriptionDemo.vue", plan_description(&described_plan)))
            .child(demo("QueueDemo.vue", queue.view()))
            .child(demo("QueueDescriptionsDemo.vue", described.view()))
            .child(demo("TaskDemo.vue", tasks.view())),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    s.click_text("Fix the focus ring on the select trigger")?;
    s.frame("to-do description open")?;
    s.click_text("Found the project files")?;
    s.frame("task open")?;
    let (x, y) = s.locate("Replay")?;
    s.click(x, y);
    wait(s, 1500);
    s.frame("plan running")?;
    Ok(())
}
