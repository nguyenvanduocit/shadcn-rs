//! Shell tool: a command whose output streams in (Stop ends it), and a failed command with its exit code.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::agents::{ToolBashProps, tool_bash};
use crate::contract::ToolDisplayState;
use crate::gallery::agents::samples::stack;
use crate::gallery::{example, page_frame};

const BUILD: [&str; 8] = [
    "> web@0.1.0 build /repo/apps/web",
    "> next build",
    "",
    "  Creating an optimized production build ...",
    "✓ Compiled successfully",
    "✓ Linting and checking validity of types",
    "✓ Generating static pages (24/24)",
    "  Finalizing page optimization ...",
];

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let lines = Signal::new(0_usize);
        let stopped = Signal::new(false);
        for i in 1..=BUILD.len() {
            let at = Duration::from_millis(350).saturating_mul(u32::try_from(i).unwrap_or(u32::MAX));
            let _t = gui::clock::after(at, move || {
                if !stopped.get_untracked() {
                    lines.set(i);
                }
            });
        }
        let live = stack(560.0, 8.0).child(tool_bash(move || {
            let n = lines.get();
            let state = if stopped.get() {
                ToolDisplayState::Cancelled
            } else if n >= BUILD.len() {
                ToolDisplayState::OutputAvailable
            } else {
                ToolDisplayState::InputAvailable
            };
            ToolBashProps::new("pnpm build --filter web", state)
                .output(BUILD.iter().take(n).copied().collect::<Vec<_>>().join("\n"))
                .exit_code((state == ToolDisplayState::OutputAvailable).then_some(0))
                .on_stop(move || stopped.set(true))
        }));
        let failed = stack(560.0, 8.0).child(
            tool_bash(
                ToolBashProps::new("pnpm typecheck --filter web", ToolDisplayState::OutputAvailable)
                    .output(
                        "> web@0.1.0 typecheck /repo/apps/web\n> tsc --noEmit\n\nsrc/app/runs/layout.tsx(9,30): error TS2322: Type 'Promise<Project[]>' is not assignable to type 'Project[]'.\n\nFound 1 error in 1 file."
                            .to_owned(),
                    )
                    .exit_code(Some(2))
                    .duration(Some(Duration::from_millis(4_800)))
                    .on_retry(|| ()),
            )
            .default_open(true),
        );
        page_frame(
            "Shell tool",
            "A shell command: output streams into a monochrome terminal; Stop ends it.",
            [example("Shell command", live), example("Failed command", failed)],
        )
    })
    .into_element()
}

/// The build streams and finishes.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("running")?;
    s.wait(Duration::from_millis(1_200));
    s.frame("streaming")?;
    s.wait(Duration::from_secs(3));
    s.frame("done")?;
    Ok(())
}
