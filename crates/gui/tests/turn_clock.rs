//! Which clock a UI turn reads is the caller's choice (ADR-0050, failure
//! class 38): a live window pins the instant it records, whatever script a
//! Scenario left on the thread, and a dropped Scenario leaves none.

use gui::prelude::*;
use std::time::{Duration, Instant};

/// HEAD-SCROLL-FAILS r1 Codex: a Scenario made and dropped in a live
/// window's setup; the window's next frame reads the time its turn began
/// at, not the script's 0.
#[test]
fn live_frame_reads_its_turn_sample_after_setup_used_a_script() {
    let (send, recv) = std::sync::mpsc::channel();
    let window = gui::offscreen(
        move || {
            drop(gui::Scenario::measuring(gui::div, 16, 16, 1.0).expect("a scenario"));
            std::thread::sleep(Duration::from_millis(5));
            let setup_finished = Instant::now().duration_since(gui::clock::instant_of(0));
            move || {
                send.send((setup_finished, gui::clock::current_time())).ok();
                gui::div().into_element()
            }
        },
        gui::RunOptions::default().field(None),
        (64, 64),
        1.0,
        Duration::from_millis(16),
    )
    .expect("an offscreen window");
    let (setup_finished, read) = recv.recv_timeout(Duration::from_secs(10)).expect("a frame");
    drop(window);
    assert!(
        read >= setup_finished,
        "frame read {read:?}, setup finished at {setup_finished:?}"
    );
}

/// A Scenario puts an unscripted thread under a script for as long as it
/// lives; two alive at once keep it until the last goes.
#[test]
fn a_dropped_scenario_leaves_no_script_behind() {
    assert!(!gui::clock::scripted(), "a fresh test thread runs live");
    let a = gui::Scenario::measuring(gui::div, 16, 16, 1.0).expect("a scenario");
    assert!(gui::clock::scripted());
    let b = gui::Scenario::measuring(gui::div, 16, 16, 1.0).expect("a scenario");
    drop(a);
    assert!(gui::clock::scripted(), "b still drives the clock");
    gui::clock::advance_to(Duration::from_secs(3));
    assert_eq!(gui::clock::current_time(), Duration::from_secs(3));
    drop(b);
    assert!(!gui::clock::scripted(), "the last scenario took its script with it");
    let live = gui::clock::current_time();
    std::thread::sleep(Duration::from_millis(2));
    assert!(gui::clock::current_time() > live, "the clock runs again");
}
