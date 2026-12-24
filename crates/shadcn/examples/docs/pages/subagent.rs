//! An agent that hands work to a subagent: the subagent's own steps, folded
//! under one line, and what it reported.

use gui::prelude::*;
use gui::{Div, Element, Icon, Model, ScenarioError, Signal, div, icon, text};
use shadcn::{
    BadgeVariant, TraceStatus, badge, spinner, trace, trace_collapsible, trace_description, trace_icon, trace_line,
    trace_title,
};

use super::thread::{Script, after, assistant_turn, output, replay, stream, thread, user_turn, wait};
use crate::{Render, Shot, demo, page};

fn line(status: Option<TraceStatus>, glyph: impl IntoElement, title: &str) -> Div {
    trace_line(status).child(trace_icon(glyph)).child(trace_title(title))
}

fn done(title: &str) -> Div {
    line(None, icon(Icon::CircleCheck), title)
}

fn details(open: &Signal<bool>) -> Div {
    let head = done("Ran the research agent").child(trace_description("48s"));
    trace().max_width(384.0).child(
        trace_collapsible()
            .model(Model::bind(*open))
            .trigger(false, head)
            .content(|c| {
                c.display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(12.0)
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_wrap(true)
                            .gap(6.0)
                            .child(badge(BadgeVariant::Secondary).child("anthropic/claude-sonnet-4.5"))
                            .child(
                                badge(BadgeVariant::Outline)
                                    .font_family(FontFamily::GEIST_MONO)
                                    .child("runCommand"),
                            ),
                    )
                    .child(text("Find out why image optimization reruns on every deploy."))
                    .child(
                        trace()
                            .child(done("Ran grep -rn cacheKey scripts"))
                            .child(done("Ran sed -n 13,15p scripts/optimize-images.ts")),
                    )
                    .child(text("The cache is keyed on the commit SHA."))
            }),
    )
}

fn running(open: &Signal<bool>) -> Div {
    let head = line(
        Some(TraceStatus::Running),
        icon(Icon::LoaderCircle).animation(Animation::spin()),
        "Running the research agent",
    );
    trace().max_width(384.0).child(
        trace_collapsible()
            .model(Model::bind(*open))
            .trigger(false, head)
            .content(|c| {
                c.child(trace().child(done("Ran grep -rn cacheKey scripts")).child(line(
                    Some(TraceStatus::Running),
                    icon(Icon::LoaderCircle).animation(Animation::spin()),
                    "Running sed -n 13,15p scripts/optimize-images.ts",
                )))
            }),
    )
}

const QUESTION: &str = "Why does image optimization rerun on every deploy?";
const REPORT: &str =
    "The cache is keyed on the commit SHA, so every deploy misses it and optimizes all 1,240 images again.";
const ANSWER: &str = "Image optimization reruns because its cache is keyed on the commit SHA, which changes on every deploy. Key the cache on a hash of public/images instead, and unchanged images will be skipped.";

/// The subagent's commands and what each printed.
const STEPS: [(&str, &str); 3] = [
    (
        "grep -rn cacheKey scripts",
        "scripts/optimize-images.ts:14:  const cacheKey = process.env.COMMIT_SHA",
    ),
    (
        "sed -n 13,15p scripts/optimize-images.ts",
        "const cacheDir = \".nuxt/cache/images\"\nconst cacheKey = process.env.COMMIT_SHA\nconst cached = await restoreCache(cacheDir, cacheKey)",
    ),
    ("ls public/images | wc -l", "1240"),
];

/// How far the subagent has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Agent {
    /// Called, nothing back yet.
    Started,
    /// Its first `n` commands ran; the next is running.
    Working(usize),
    /// Every command ran and it reported.
    Reported,
}

/// SubagentDemo: the subagent's steps stream in under its line.
#[derive(Clone)]
struct Research {
    script: Script,
    agent: Signal<Option<Agent>>,
    answer: Signal<String>,
    open: Signal<bool>,
    steps: [Signal<bool>; 3],
}

impl Research {
    fn new() -> Self {
        Self {
            script: Script::new("subagent busy"),
            agent: Signal::new(Some(Agent::Reported)),
            answer: Signal::new(ANSWER.to_owned()),
            open: Signal::new(true),
            steps: std::array::from_fn(|_| Signal::new(false)),
        }
    }

    fn replay(&self) {
        self.agent.set(Some(Agent::Started));
        self.answer.set(String::new());
        self.open.set(true);
        for s in &self.steps {
            s.set(false);
        }
        let mut steps = Vec::new();
        for i in 0..STEPS.len() {
            let agent = self.agent;
            steps.push(after(if i == 0 { 0 } else { 1000 }, move || {
                agent.set(Some(Agent::Working(i)))
            }));
        }
        let agent = self.agent;
        steps.push(after(1000, move || agent.set(Some(Agent::Reported))));
        steps.extend(stream(&self.answer, ANSWER, 20).into_iter().map(|s| s.lead(20)));
        self.script.play(steps);
    }

    /// The subagent's line, and once it is past `started`, its commands under it as they come.
    fn row(&self, started: bool) -> Div {
        let current = self.agent;
        let script = self.script.clone();
        let status = move || {
            if current.get() == Some(Agent::Reported) {
                None
            } else if script.busy() {
                Some(TraceStatus::Running)
            } else {
                Some(TraceStatus::Error)
            }
        };
        let mark = |status| match status {
            None => icon(Icon::CircleCheck).into_element(),
            Some(TraceStatus::Running) => spinner().into_element(),
            _ => icon(Icon::CircleAlert).into_element(),
        };
        let failed = status.clone();
        let head = gui::component::dynamic_view(status, move |&state| {
            let verb = match state {
                None => "Ran",
                Some(TraceStatus::Running) => "Running",
                _ => "Failed to run",
            };
            line(state, mark(state), &format!("{verb} the research subagent"))
        });
        if started {
            return trace().child(head);
        }
        let ran = move || match current.get() {
            Some(Agent::Working(n)) => n,
            Some(Agent::Reported) => STEPS.len(),
            _ => 0,
        };
        let rows = STEPS
            .iter()
            .zip(&self.steps)
            .enumerate()
            .map(|(i, (&(command, out), &open))| {
                let script = self.script.clone();
                gui::component::show(
                    move || i <= ran(),
                    move || {
                        let script = script.clone();
                        gui::component::dynamic_view(
                            move || {
                                if i < ran() {
                                    None
                                } else if script.busy() {
                                    Some(TraceStatus::Running)
                                } else {
                                    Some(TraceStatus::Error)
                                }
                            },
                            move |&state| match state {
                                None => trace_collapsible()
                                    .model(Model::bind(open))
                                    .trigger(false, done(&format!("Ran {command}")))
                                    .content(|c| c.child(output(out)))
                                    .into_element(),
                                Some(s) => line(
                                    Some(s),
                                    mark(Some(s)),
                                    &format!(
                                        "{} {command}",
                                        if s == TraceStatus::Running {
                                            "Running"
                                        } else {
                                            "Failed to run"
                                        }
                                    ),
                                )
                                .into_element(),
                            },
                        )
                    },
                )
            });
        trace().child(
            trace_collapsible()
                .model(Model::bind(self.open))
                .trigger(move || failed() == Some(TraceStatus::Error), head)
                .content(|c| {
                    c.display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(12.0)
                        .child(trace().children(rows))
                        .child(gui::component::show(
                            move || current.get() == Some(Agent::Reported),
                            || text(REPORT),
                        ))
                }),
        )
    }

    fn view(&self) -> Div {
        let answer = self.answer;
        let agent = self.agent;
        let me = self.clone();
        let rows = self.clone();
        thread()
            .child(user_turn(QUESTION))
            .child(gui::component::show(
                move || agent.get().is_some() || !answer.with(String::is_empty),
                move || {
                    let rows = rows.clone();
                    assistant_turn([
                        gui::component::dynamic_view(
                            move || agent.get().map(|a| a == Agent::Started),
                            move |started| started.map_or(Element::Empty, |s| rows.row(s).into_element()),
                        )
                        .into_element(),
                        super::thread::said_bound(move || answer.get()),
                    ])
                },
            ))
            .child(replay(&self.script, move || me.replay()))
    }
}

pub fn render() -> Render {
    let research = Research::new();
    let details_open = Signal::labeled("details open", true);
    let running_open = Signal::labeled("running open", true);
    page(
        "Subagent",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(40.0)
            .child(demo("SubagentDemo.vue", research.view()))
            .child(demo("SubagentDetailsDemo.vue", details(&details_open)))
            .child(demo("SubagentRunningDemo.vue", running(&running_open))),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    s.click_text("Ran ls public/images | wc -l")?;
    s.frame("step output open")?;
    s.click_text("Replay")?;
    wait(s, 1300);
    s.frame("subagent working")?;
    Ok(())
}
