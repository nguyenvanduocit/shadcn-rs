//! What an agent thinks before it answers: its reasoning, how long it took,
//! and the steps it researched with.

use gui::prelude::*;
use gui::{Div, Element, Icon, Model, ScenarioError, Signal, div, icon, text};
use shadcn::{
    BadgeVariant, CodeBlockContentProps, CodeBlockProps, CodeBlockSize, TraceStatus, badge, code_block,
    code_block_lines, spinner, trace, trace_action, trace_collapsible, trace_description, trace_end_icon, trace_icon,
    trace_line, trace_title,
};

use super::thread::{Follow, Script, Step, after, assistant_turn, replay, stream, thread, user_turn, wait};
use crate::{Render, Shot, demo, page};

const QUESTION: &str = "Why is the checkout deploy so slow?";

/// ReasoningDemo: a reply whose thinking streams first, then folds away.
#[derive(Clone)]
struct Reasoning {
    script: Script,
    /// Whether the agent's turn has started.
    replied: Signal<bool>,
    thought: Signal<String>,
    /// The thinking part is still being written.
    thinking: Signal<bool>,
    answer: Signal<String>,
    open: Follow,
}

const REASONING: &str = "The deploy log has three phases. Install takes 38s and next build takes 52s, both normal for this repo.\n\nImage optimization takes 3m 50s. It reruns on every deploy because its cache key includes the commit hash, so the cache never hits.";
const REASONING_ANSWER: &str = "Image optimization is the bottleneck. Key its cache on the lockfile and the image directory instead of the commit hash, and the deploy should take under two minutes.";

impl Reasoning {
    /// The finished transcript, its thinking open.
    fn new() -> Self {
        Self {
            script: Script::new("reasoning busy"),
            replied: Signal::new(true),
            thought: Signal::new(REASONING.to_owned()),
            thinking: Signal::new(false),
            answer: Signal::new(REASONING_ANSWER.to_owned()),
            open: Follow::new(true),
        }
    }

    fn replay(&self) {
        self.replied.set(false);
        self.thought.set(String::new());
        self.thinking.set(true);
        self.answer.set(String::new());
        self.open.reset(false);
        let (replied, open, thinking) = (self.replied, self.open.clone(), self.thinking);
        let mut steps: Vec<Step> = vec![after(300, move || replied.set(true))];
        let first = open.clone();
        steps.push(after(0, move || first.follow(true)));
        steps.extend(stream(&self.thought, REASONING, 40));
        steps.push(after(40, move || {
            thinking.set(false);
            open.follow(false);
        }));
        steps.extend(
            stream(&self.answer, REASONING_ANSWER, 20)
                .into_iter()
                .enumerate()
                .map(|(i, s)| if i == 0 { s.lead(400) } else { s }),
        );
        self.script.play(steps);
    }

    fn view(&self) -> Div {
        let thought = self.thought;
        let thinking = self.thinking;
        let open = self.open.open;
        let replied = self.replied;
        let answer = self.answer;
        let line = move || {
            gui::component::dynamic_view(
                move || thinking.get(),
                |&live| {
                    trace_line(live.then_some(TraceStatus::Running)).child(trace_title(if live {
                        "Thinking"
                    } else {
                        "Thought for 5s"
                    }))
                },
            )
        };
        let me = self.clone();
        thread()
            .child(user_turn(QUESTION))
            .child(gui::component::show(
                move || replied.get(),
                move || {
                    let row = gui::component::show(
                        move || thought.with(|t| !t.is_empty()),
                        move || {
                            trace_collapsible()
                                .model(Model::bind(open))
                                .trigger(false, line())
                                .content(|c| c.child(gui::text_bound(move || thought.get())))
                        },
                    )
                    .or_else(line);
                    assistant_turn([
                        trace().child(row).into_element(),
                        gui::component::show(
                            move || answer.with(|s| !s.is_empty()),
                            move || gui::text_bound(move || answer.get()),
                        )
                        .into_element(),
                    ])
                },
            ))
            .child(replay(&self.script, move || me.replay()))
    }
}

fn duration() -> Div {
    let line = trace_line(None)
        .child(trace_icon(icon(Icon::CircleCheck)))
        .child(trace_title("Thought"))
        .child(trace_description("12s"));
    trace().max_width(384.0).child(
        trace_collapsible().trigger(false, line).content(|c| {
                c.child(text(
                    "The build log shows install and compile finish in under a minute. Image optimization takes almost four, and it reruns on every deploy because the cache key includes the commit hash.",
                ))
            }),
    )
}

/// What a research step of ChainOfThoughtDemo did and found.
#[derive(Clone, Copy)]
enum Research {
    ReadBuildLog {
        deployment: &'static str,
        log: &'static str,
    },
    SearchWeb {
        query: &'static str,
        results: [&'static str; 2],
    },
    SearchCode {
        query: &'static str,
        files: [&'static str; 2],
    },
}

const RESEARCH: [Research; 3] = [
    Research::ReadBuildLog {
        deployment: "dpl_8Kx2",
        log: "install    41s\ncompile    38s\nimages   3m 52s",
    },
    Research::SearchWeb {
        query: "next.js image cache key",
        results: ["Image component | nextjs.org", "Build cache | vercel.com"],
    },
    Research::SearchCode {
        query: "cacheKey",
        files: ["next.config.ts", "scripts/optimize-images.ts"],
    },
];

const RESEARCH_ANSWER: &str = "Image optimization takes almost four minutes because its cache key includes the commit hash. Key it on the image directory instead.";

impl Research {
    /// The step's line title in `status`.
    fn title(self, status: Option<TraceStatus>) -> String {
        let verb = |running: &str, done: &str, failed: &str| match status {
            Some(TraceStatus::Running) => running.to_owned(),
            Some(TraceStatus::Error) => failed.to_owned(),
            _ => done.to_owned(),
        };
        match self {
            Self::SearchWeb { query, .. } => {
                format!(
                    "{} the web for {query}",
                    verb("Searching", "Searched", "Failed to search")
                )
            }
            Self::ReadBuildLog { deployment, .. } => {
                format!(
                    "{} the build log for {deployment}",
                    verb("Reading", "Read", "Failed to read")
                )
            }
            Self::SearchCode { query, .. } => {
                format!(
                    "{} the code for {query}",
                    verb("Searching", "Searched", "Failed to search")
                )
            }
        }
    }

    /// What the step found.
    fn output(self) -> Div {
        match self {
            Self::ReadBuildLog { log, .. } => {
                let p = CodeBlockProps {
                    size: CodeBlockSize::Sm,
                    ..CodeBlockProps::default()
                };
                let c = CodeBlockContentProps {
                    wrap: true,
                    ..CodeBlockContentProps::default()
                };
                code_block(p, c, code_block_lines(log))
                    .content_style(|c| c.max_height(256.0))
                    .build()
            }
            Self::SearchWeb { results, .. } => trace().children(results.iter().map(|title| {
                trace_action(
                    false,
                    trace_line(None)
                        .child(trace_icon(icon(Icon::Globe)))
                        .child(trace_title(*title))
                        .child(trace_end_icon(icon(Icon::ArrowUpRight))),
                )
            })),
            Self::SearchCode { files, .. } => {
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(6.0)
                    .children(files.iter().map(|f| {
                        badge(BadgeVariant::Secondary)
                            .font_family(FontFamily::GEIST_MONO)
                            .child(*f)
                    }))
            }
        }
    }
}

/// A line with the icon its status takes.
fn status_line(status: Option<TraceStatus>, title: impl Into<String>) -> Div {
    let mark: Element = match status {
        Some(TraceStatus::Running) => spinner().into_element(),
        Some(TraceStatus::Error) => icon(Icon::CircleAlert).into_element(),
        _ => icon(Icon::CircleCheck).into_element(),
    };
    trace_line(status).child(trace_icon(mark)).child(trace_title(title))
}

/// ChainOfThoughtDemo: research steps folded under one summary line.
#[derive(Clone)]
struct ChainOfThought {
    script: Script,
    replied: Signal<bool>,
    /// How many steps have started, and how many of those have finished.
    started: Signal<usize>,
    finished: Signal<usize>,
    answer: Signal<String>,
    summary: Follow,
    /// Each finished step's open state; the build log opens first.
    steps: [Signal<bool>; 3],
}

fn step_opens() -> [Signal<bool>; 3] {
    [Signal::new(true), Signal::new(false), Signal::new(false)]
}

impl ChainOfThought {
    fn new() -> Self {
        Self {
            script: Script::new("chain of thought busy"),
            replied: Signal::new(true),
            started: Signal::new(RESEARCH.len()),
            finished: Signal::new(RESEARCH.len()),
            answer: Signal::new(RESEARCH_ANSWER.to_owned()),
            summary: Follow::new(false),
            steps: step_opens(),
        }
    }

    fn replay(&self) {
        self.replied.set(false);
        self.started.set(0);
        self.finished.set(0);
        self.answer.set(String::new());
        self.summary.reset(false);
        for (open, fresh) in self.steps.iter().zip(step_opens()) {
            open.set(fresh.get());
        }
        let (replied, summary) = (self.replied, self.summary.clone());
        let mut steps = vec![after(300, move || {
            replied.set(true);
            summary.follow(true);
        })];
        for i in 1..=RESEARCH.len() {
            let (started, finished) = (self.started, self.finished);
            steps.push(after(0, move || started.set(i)));
            steps.push(after(900, move || finished.set(i)));
        }
        let summary = self.summary.clone();
        let words = stream(&self.answer, RESEARCH_ANSWER, 20);
        let mut words = words.into_iter();
        if let Some(first) = words.next() {
            steps.push(first);
            steps.push(after(0, move || summary.follow(false)));
        }
        steps.extend(words);
        self.script.play(steps);
    }

    fn view(&self) -> Div {
        let answer = self.answer;
        let started = self.started;
        let finished = self.finished;
        let script = self.script.clone();
        let summary = gui::component::dynamic_view(
            move || (script.busy() && answer.with(String::is_empty), started.get()),
            |&(running, n)| {
                status_line(
                    running.then_some(TraceStatus::Running),
                    if running {
                        "Researching".to_owned()
                    } else {
                        format!("Researched in {n} steps")
                    },
                )
            },
        );
        let rows = RESEARCH
            .into_iter()
            .zip(&self.steps)
            .enumerate()
            .map(|(i, (r, &open))| {
                let script = self.script.clone();
                gui::component::show(
                    move || started.get() > i,
                    move || {
                        let script = script.clone();
                        gui::component::dynamic_view(
                            move || {
                                if i < finished.get() {
                                    None
                                } else if script.busy() {
                                    Some(TraceStatus::Running)
                                } else {
                                    Some(TraceStatus::Error)
                                }
                            },
                            move |&status| {
                                let head = status_line(status, r.title(status));
                                if status.is_some() {
                                    head.into_element()
                                } else {
                                    trace_collapsible()
                                        .model(Model::bind(open))
                                        .trigger(false, head)
                                        .content(|c| c.child(r.output()))
                                        .into_element()
                                }
                            },
                        )
                    },
                )
            });
        let body = {
            trace()
                .child(
                    trace_collapsible()
                        .model(Model::bind(self.summary.open))
                        .trigger(false, summary)
                        .content(|c| c.child(trace().children(rows))),
                )
                .into_element()
        };
        let replied = self.replied;
        let me = self.clone();
        thread()
            .child(user_turn(QUESTION))
            .child(gui::component::show(
                move || replied.get(),
                move || {
                    let body = body.clone();
                    assistant_turn([
                        gui::component::show(move || started.get() > 0, move || body.clone()).into_element(),
                        super::thread::said_bound(move || answer.get()),
                    ])
                },
            ))
            .child(replay(&self.script, move || me.replay()))
    }
}

pub fn render() -> Render {
    let reasoning = Reasoning::new();
    let chain = ChainOfThought::new();
    page(
        "Reasoning",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(40.0)
            .child(demo("ReasoningDemo.vue", reasoning.view()))
            .child(demo("ReasoningDurationDemo.vue", duration()))
            .child(demo("ChainOfThoughtDemo.vue", chain.view())),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    s.click_text("Thought")?;
    s.frame("duration open")?;
    s.click_text("Researched in 3 steps")?;
    s.frame("research open")?;
    let (x, y) = s.locate("Replay")?;
    s.click(x, y);
    wait(s, 400);
    s.frame("thinking")?;
    wait(s, 1200);
    s.frame("thought streaming")?;
    s.locate("Thinking")?;
    let growing = s.last().nodes.iter().any(|node| matches!(&node.content,
        gui::layout::Content::Text { content, .. } if content.starts_with("The deploy log") && content.len() < REASONING.len()
    ));
    if !growing {
        return Err(ScenarioError::TextNotFound("partial reasoning text".to_owned()));
    }
    wait(s, 3500);
    s.frame("answered")?;
    Ok(())
}
