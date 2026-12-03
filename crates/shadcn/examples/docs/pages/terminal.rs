//! The commands an agent runs and what they print, each folded under its
//! command line and open while it runs, until the reader opens or closes it.

use gui::prelude::*;
use gui::{Div, Element, Icon, Model, ScenarioError, Signal, div, icon};
use shadcn::{TraceStatus, trace, trace_collapsible, trace_icon, trace_line, trace_title};

use super::thread::{Follow, Script, assistant_turn, chunks, frames, output, replay, thread, user_turn};
use crate::{Render, Shot, demo, page};

const QUESTION: &str = "Run the checks, then build the app.";
const ANSWER: &str = "Lint and tests pass, and the build compiled both routes.";

/// Each command the agent runs and the lines it prints.
const COMMANDS: [(&str, &[&str]); 3] = [
    ("pnpm lint", &["> acme-chat@0.1.0 lint", "> eslint ."]),
    (
        "pnpm test",
        &[
            "> acme-chat@0.1.0 test",
            "> vitest run",
            "",
            " ✓ lib/ai.test.ts (6 tests) 41ms",
            " ✓ components/chat.test.tsx (9 tests) 212ms",
            "",
            " Test Files  2 passed (2)",
            "      Tests  15 passed (15)",
        ],
    ),
    (
        "pnpm build",
        &[
            "> acme-chat@0.1.0 build",
            "> next build",
            "",
            "   ▲ Next.js 16.3.0",
            "   Creating an optimized production build ...",
            " ✓ Compiled successfully in 4.2s",
            " ✓ Generating static pages (12/12)",
            "",
            "Route (app)                Size  First Load JS",
            "┌ ○ /                     1.9 kB       112 kB",
            "└ ƒ /api/chat              141 B       102 kB",
        ],
    ),
];

const LINT_OUTPUT: &str = "> acme-chat@0.1.0 lint
> eslint .

app/api/chat/route.ts
  14:7  error  'model' is assigned a value but never used  no-unused-vars

components/chat.tsx
  42:5  error  React Hook useEffect has a missing dependency: 'messages'  react-hooks/exhaustive-deps

✖ 2 problems (2 errors, 0 warnings)

 ELIFECYCLE  Command failed with exit code 1.";

/// One command as the transcript shows it.
#[derive(Clone, Debug, PartialEq)]
struct Command {
    command: &'static str,
    /// It exited (with code 0); until then it is still running.
    done: bool,
    output: String,
}

/// The agent's turn at one moment of the replay.
#[derive(Clone, Debug, PartialEq)]
struct Turn {
    commands: Vec<Command>,
    text: String,
}

impl Turn {
    /// The finished turn the demo opens with.
    fn finished() -> Self {
        Self {
            commands: COMMANDS
                .iter()
                .map(|&(command, lines)| Command {
                    command,
                    done: true,
                    output: lines.join("\n"),
                })
                .collect(),
            text: ANSWER.to_owned(),
        }
    }

    /// Every moment of the replay and how many ms after the last it comes:
    /// each command prints a line every 200 ms, then the answer streams a
    /// word every 20 ms.
    fn replay() -> Vec<(u64, Self)> {
        let mut steps = Vec::new();
        let mut ran: Vec<Command> = Vec::new();
        for (command, lines) in COMMANDS {
            for shown in 1..=lines.len() {
                let mut commands = ran.clone();
                commands.push(Command {
                    command,
                    done: false,
                    output: lines.get(..shown).unwrap_or_default().join("\n"),
                });
                let delay = if steps.is_empty() { 0 } else { 200 };
                steps.push((
                    delay,
                    Self {
                        commands,
                        text: String::new(),
                    },
                ));
            }
            ran.push(Command {
                command,
                done: true,
                output: lines.join("\n"),
            });
        }
        steps.push((
            200,
            Self {
                commands: ran.clone(),
                text: String::new(),
            },
        ));
        let mut text = String::new();
        for word in chunks(ANSWER) {
            text.push_str(word);
            steps.push((
                20,
                Self {
                    commands: ran.clone(),
                    text: text.clone(),
                },
            ));
        }
        steps
    }
}

/// A command's row, open while it runs and prints until the user opens or
/// closes it (Vue's `openState`).
fn command_row(turn: Signal<Turn>, index: usize, command: &'static str, script: Script, fold: &Follow) -> Element {
    let status = move || {
        let done = turn.with(|t| t.commands.get(index).is_some_and(|c| c.done));
        if done {
            None
        } else if script.busy() {
            Some(TraceStatus::Running)
        } else {
            Some(TraceStatus::Error)
        }
    };
    let failed = status.clone();
    let line = gui::component::dynamic_view(status, move |&state| {
        let verb = match state {
            None => "Ran",
            Some(TraceStatus::Error) => "Failed to run",
            _ => "Running",
        };
        trace_line(state)
            .child(trace_icon(icon(Icon::Terminal)))
            .child(trace_title(format!("{verb} {command}")))
    });
    trace_collapsible()
        .model(Model::bind(fold.open))
        .trigger(move || failed() == Some(TraceStatus::Error), line)
        .content(|body| {
            body.child(gui::component::dynamic_view(
                move || turn.with(|t| t.commands.get(index).map(|c| c.output.clone()).unwrap_or_default()),
                |s| output(s),
            ))
        })
        .into_element()
}

fn terminal_demo(turn: &Signal<Turn>, folds: &[Follow], script: &Script) -> Div {
    let value = *turn;
    let row_folds = folds.to_vec();
    let running = script.clone();
    let rows = gui::component::show(
        move || value.with(|t| !t.commands.is_empty()),
        move || {
            let row_folds = row_folds.clone();
            let running = running.clone();
            trace().child(gui::component::each(
                move || value.with(|t| t.commands.iter().enumerate().map(|(i, c)| (i, c.command)).collect()),
                |(i, _)| *i,
                move |row| {
                    let (i, command) = row.item();
                    row_folds
                        .get(i)
                        .map(|fold| command_row(value, i, command, running.clone(), fold))
                },
            ))
        },
    );
    let (turn, folds, play) = (*turn, folds.to_vec(), script.clone());
    thread()
        .child(user_turn(QUESTION))
        .child(assistant_turn([
            rows.into_element(),
            super::thread::said_bound(move || turn.with(|t| t.text.clone())),
        ]))
        .child(replay(script, move || {
            for f in &folds {
                f.reset(f.open.get());
            }
            let (turn, folds) = (turn, folds.clone());
            play.play(frames(Turn::replay(), move |step: &Turn| {
                for (c, f) in step.commands.iter().zip(&folds) {
                    f.follow(!c.done && !c.output.is_empty());
                }
                turn.set(step.clone());
            }));
        }))
}

fn error_demo(open: &Signal<bool>) -> Div {
    trace()
        .max_width(384.0)
        .child(
            trace_line(None)
                .child(trace_icon(icon(Icon::Terminal)))
                .child(trace_title("Ran pnpm install")),
        )
        .child(
            trace_collapsible()
                .model(Model::bind(*open))
                .trigger(
                    true,
                    trace_line(Some(TraceStatus::Error))
                        .child(trace_icon(icon(Icon::Terminal)))
                        .child(trace_title("pnpm lint exited with code 1")),
                )
                .content(|c| c.child(output(LINT_OUTPUT))),
        )
}

pub fn render() -> Render {
    let turn = Signal::labeled("terminal turn", Turn::finished());
    // Vue opens the last command when the transcript is not streaming.
    let folds = [Follow::new(false), Follow::new(false), Follow::new(true)];
    let script = Script::new("terminal replay");
    let lint = Signal::labeled("lint open", true);
    page(
        "Terminal",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(32.0)
            .child(demo("TerminalDemo.vue", terminal_demo(&turn, &folds, &script)))
            .child(demo("TerminalErrorDemo.vue", error_demo(&lint))),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    s.click_text("Ran pnpm lint")?;
    s.frame("lint opened")?;
    s.click_text("pnpm lint exited with code 1")?;
    s.frame("error closed")?;
    s.click_text("Replay")?;
    s.frame("replay started")?;
    Ok(())
}
