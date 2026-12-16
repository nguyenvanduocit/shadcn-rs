//! The app's own handle on its window's devtools ([`gui::devtools::Local`]):
//! with no socket, its lines run on the window and answer in order.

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
    let early = local.run(vec!["components".into()]);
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

    let answers = local.run(vec!["components".into(), "memory".into()]);
    let components = answers.recv_timeout(ANSWER_WITHIN * 3).expect("components");
    let memory = answers.recv_timeout(ANSWER_WITHIN * 3).expect("memory");
    assert!(!components.contains("error"), "{components}");
    assert!(!memory.contains("error") && memory.contains("resident"), "{memory}");
}
