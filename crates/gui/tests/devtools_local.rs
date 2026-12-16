//! The app's own handle on its window's devtools ([`gui::devtools::Local`]):
//! with no socket, each line runs on the window and answers on its own receiver, whatever order they finish in.

#![expect(clippy::expect_used, reason = "a window that cannot start is a failed test")]
#![expect(clippy::arithmetic_side_effects, reason = "durations of seconds, set by the test")]

use std::thread;
use std::time::{Duration, Instant};

use gui::app::RunOptions;
use gui::devtools::{ANSWER_WITHIN, Local};
use gui::div;
use gui::element::text;
use gui::prelude::*;

#[test]
fn an_app_runs_devtools_commands_on_its_own_window() {
    let local = Local::new();
    let early = local.ask("components");
    let said = early.recv().expect("an answer before the window starts");
    assert!(said.starts_with("error: no window"), "{said}");

    let w = gui::offscreen(
        || || div().width(200.).height(100.).child(text("Hello")).into_element(),
        RunOptions::default().devtools(local.clone()),
        (200, 100),
        1.,
        Duration::from_millis(16),
    )
    .expect("an offscreen window");
    let until = Instant::now() + Duration::from_secs(5);
    while w.presented().frame == 0 {
        assert!(Instant::now() < until, "a first frame");
        thread::sleep(Duration::from_millis(2));
    }

    // A screenshot waits for a frame and finishes after the lines asked after it.
    let shot = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("devtools-local.png");
    let wrote = local.ask(format!("screenshot {}", shot.display()));
    let components = local.ask("components");
    let memory = local.ask("memory");
    let components = components.recv_timeout(ANSWER_WITHIN * 3).expect("components");
    let memory = memory.recv_timeout(ANSWER_WITHIN * 3).expect("memory");
    let wrote = wrote.recv_timeout(ANSWER_WITHIN * 3).expect("screenshot");
    assert!(
        components.contains("named nodes") && !components.contains("error"),
        "{components}"
    );
    assert!(memory.contains("resident") && !memory.contains("error"), "{memory}");
    assert!(wrote.contains("wrote") && !wrote.contains("error"), "{wrote}");
}
