//! Terminal: a scripted `pnpm test` run fails on one assertion; an interactive line drives a small scripted
//! shell; then waiting for output, a clean exit and a failed build.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{TerminalProps, terminal};
use crate::gallery::code::tick;
use crate::gallery::{example, page_frame};

/// The lines of the scripted test run.
pub const TEST_RUN: &[&str] = &[
    "\u{1b}[2m> checkout@0.4.0 test\u{1b}[0m\n",
    "\u{1b}[2m> vitest run\u{1b}[0m\n\n",
    " \u{1b}[32m✓\u{1b}[0m tests/cart.test.ts \u{1b}[2m(12 tests)\u{1b}[0m 41ms\n",
    " \u{1b}[32m✓\u{1b}[0m tests/pricing.test.ts \u{1b}[2m(8 tests)\u{1b}[0m 18ms\n",
    " \u{1b}[31m✗\u{1b}[0m tests/webhooks.test.ts \u{1b}[2m(5 tests | 1 failed)\u{1b}[0m 63ms\n",
    "   \u{1b}[31m✗\u{1b}[0m deliver > retries with backoff\n",
    "     \u{1b}[31mAssertionError: expected 3 calls, got 2\u{1b}[0m\n\n",
    " \u{1b}[1mTest Files\u{1b}[0m  \u{1b}[31m1 failed\u{1b}[0m | \u{1b}[32m2 passed\u{1b}[0m (3)\n",
    "      \u{1b}[1mTests\u{1b}[0m  \u{1b}[31m1 failed\u{1b}[0m | \u{1b}[32m24 passed\u{1b}[0m (25)\n",
];

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let shown = Signal::new(0_usize);
        tick(Duration::from_millis(250), move || {
            let n = shown.get_untracked();
            if n >= TEST_RUN.len() {
                return false;
            }
            shown.set(n.saturating_add(1));
            true
        });
        let demo = terminal(move || {
            let n = shown.get();
            let done = n >= TEST_RUN.len();
            TerminalProps::new("pnpm test", TEST_RUN.iter().take(n).copied().collect::<String>())
                .cwd(Some("~/code/checkout".to_owned()))
                .running(!done)
                .exit_code(done.then_some(1))
        });
        let log = Signal::new(String::from("Type help, ls or date.\n"));
        let shell = terminal(move || TerminalProps::default().title(Some("zsh".to_owned())).text(log.get()))
            .on_command(move |cmd: String| {
                let answer = match cmd.trim() {
                    "" => String::new(),
                    "help" => "commands: help, ls, date\n".to_owned(),
                    "ls" => "package.json  src  tests\n".to_owned(),
                    "date" => "Thu Dec  4 09:30:00 UTC 2026\n".to_owned(),
                    other => format!("zsh: command not found: {other}\n"),
                };
                log.update(|l| l.push_str(&format!("$ {cmd}\n{answer}")));
            })
            .on_clear(move || log.set(String::new()));
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(terminal(TerminalProps::new("pnpm install", "").running(true)))
            .child(terminal(
                TerminalProps::new("pnpm build", "\u{1b}[32m✓\u{1b}[0m Compiled in 4.2s\n")
                    .exit_code(Some(0))
                    .duration_ms(Some(4_210)),
            ))
            .child(terminal(
                TerminalProps::new(
                    "pnpm build",
                    "\u{1b}[31mType error:\u{1b}[0m Property 'cursor' does not exist on type 'RunsPage'.\n  \u{1b}[2msrc/app/runs/page.tsx:9:41\u{1b}[0m\n",
                )
                .exit_code(Some(1))
                .duration_ms(Some(2_870)),
            ));
        page_frame(
            "Terminal",
            "Streaming command output with ANSI colours, a command header, exit code and duration.",
            [
                example("Test run", demo),
                example("Interactive", shell),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Let the run finish, then type a command.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("running")?;
    s.wait(Duration::from_secs(3));
    s.settle()?;
    s.frame("failed")?;
    crate::gallery::click_named(s, "terminal-field")?;
    s.type_text("ls");
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.frame("ls")?;
    Ok(())
}
