//! ANSI output: a test run streaming in colour, then finished; and a failed command.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::content::{AnsiOutputProps, ansi_output};
use crate::gallery::content::streaming_text::text_of;
use crate::gallery::{example, page_frame};
use crate::stream::{ChatcnStream, script as run_of};

/// A test run's output, coloured.
pub const RUN: &str = "\u{1b}[1m> vitest run\u{1b}[0m\n\n \u{1b}[32m✓\u{1b}[0m src/retry.test.ts \u{1b}[2m(4 tests)\u{1b}[0m 12ms\n \u{1b}[32m✓\u{1b}[0m src/session.test.ts \u{1b}[2m(9 tests)\u{1b}[0m 31ms\n \u{1b}[33m↓\u{1b}[0m src/upload.test.ts \u{1b}[2m(2 skipped)\u{1b}[0m\n\n \u{1b}[1;32mTest Files\u{1b}[0m  2 passed | 1 skipped (3)\n \u{1b}[1;32mTests\u{1b}[0m  13 passed | 2 skipped (15)";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let stream = ChatcnStream::play(run_of().wait(Duration::from_millis(300)).assistant().text(RUN).build());
        let (text, streaming) = text_of(stream);
        let finished = streaming.clone();
        let live = ansi_output(
            AnsiOutputProps::default()
                .text(text)
                .command(Some("pnpm test".to_owned()))
                .streaming(streaming)
                .exit_code(move || (!finished()).then_some(0))
                .duration_ms(Some(1_840)),
        );
        let failed = ansi_output(
            AnsiOutputProps::default()
                .text(
                    "\u{1b}[31merror\u{1b}[0m: could not find `Cargo.toml` in `/app` or any parent directory"
                        .to_owned(),
                )
                .command(Some("cargo build".to_owned()))
                .exit_code(Some(101))
                .duration_ms(Some(40)),
        );
        page_frame(
            "ANSI output",
            "Terminal output in its colours: it follows the stream, keeps the last lines, and copies as plain text.",
            [
                example("Streaming", div().width(620.0).child(live)),
                example("Failed", div().width(620.0).child(failed)),
            ],
        )
    })
    .into_element()
}

/// Mid-run and done.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("default")?;
    s.wait(Duration::from_millis(3_000));
    s.frame("done")?;
    Ok(())
}
