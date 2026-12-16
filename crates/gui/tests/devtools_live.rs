//! A live window's devtools socket, driven as an agent drives it
//! (ADR-0010): two clients are served at once, a request its client was
//! told did not run never runs later, an act on a window that draws no
//! frame says that it ran, and a hidden window answers acts and
//! screenshots with frames drawn offscreen (ADR-0056). And text
//! selectors, headless.

#![expect(clippy::expect_used, reason = "a window that cannot start is a failed test")]
#![expect(clippy::arithmetic_side_effects, reason = "durations of seconds, set by the test")]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::thread;
use std::time::{Duration, Instant};

use gui::app::{DebugTools, RunOptions, Scenario};
use gui::compositor::input_log::{Event, Told};
use gui::devtools::{ANSWER_WITHIN, Session};
use gui::element::text;
use gui::prelude::*;
use gui::{Signal, div};

/// What the app answers `line`, waiting longer than it does.
fn ask(line: &str) -> String {
    use std::io::{Read, Write};
    let mut s = std::os::unix::net::UnixStream::connect(gui::devtools::socket_path()).expect("connect");
    s.set_read_timeout(Some(ANSWER_WITHIN * 3)).expect("timeout");
    writeln!(s, "{line}").expect("write");
    s.shutdown(std::net::Shutdown::Write).expect("shutdown");
    let mut a = String::new();
    s.read_to_string(&mut a).expect("the socket answers");
    a
}

/// One window, one socket per process: every live check runs in this test.
#[test]
fn a_live_window_runs_each_request_at_most_once_and_serves_clients_at_once() {
    // `#add` counts; `#stall` holds the UI thread past a client's wait once.
    let added = Arc::new(AtomicUsize::new(0));
    let stalls = Arc::new(AtomicUsize::new(0));
    let (add, stall) = (Arc::clone(&added), Arc::clone(&stalls));
    let mut w = gui::offscreen(
        move || {
            move || {
                let (add, stall) = (Arc::clone(&add), Arc::clone(&stall));
                div()
                    .width(200.)
                    .height(100.)
                    .child(
                        div()
                            .named("add")
                            .width(80.)
                            .height(40.)
                            .on_click(move |_| {
                                add.fetch_add(1, SeqCst);
                            })
                            .child(text("Add")),
                    )
                    .child(
                        div()
                            .named("stall")
                            .width(80.)
                            .height(40.)
                            .on_click(move |_| {
                                if stall.fetch_add(1, SeqCst) == 0 {
                                    thread::sleep(ANSWER_WITHIN + Duration::from_secs(1));
                                }
                            })
                            .child(text("Stall")),
                    )
                    .into_element()
            }
        },
        RunOptions::default().debug(DebugTools::default().attach(true)),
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
    let shown = ask("click #add");
    assert!(shown.contains("handled: click"), "{shown}");
    assert_eq!(added.load(SeqCst), 1);

    // A `record` waiting for frames holds up no other client.
    let recording = thread::spawn(|| ask("record #add --frames=3"));
    thread::sleep(Duration::from_millis(200));
    let started = Instant::now();
    let clicked = ask("click #add");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "a click waited {:?} behind a record: {clicked}",
        started.elapsed()
    );
    assert_eq!(added.load(SeqCst), 2, "{clicked}");
    let recorded = recording.join().expect("the record client");
    assert!(recorded.starts_with("> record #add"), "{recorded}");

    // The UI thread stalls past a client's wait: that client is told its
    // click did not run, and it never runs.
    let stalling = thread::spawn(|| ask("click #stall"));
    thread::sleep(Duration::from_millis(200));
    let late = ask("click #add");
    assert!(late.contains("error: not run"), "{late}");
    let stalled = stalling.join().expect("the stalling client");
    assert!(stalled.contains("error: taken and run"), "{stalled}");
    thread::sleep(Duration::from_millis(500));
    assert_eq!(
        added.load(SeqCst),
        2,
        "the click its client was told did not run never runs"
    );
    assert!(ask("frame").contains("frame"), "the window draws again");

    // Hidden or covered (ADR-0056): the frame a request waits for is drawn
    // offscreen. The click is answered with that frame's report, and a
    // screenshot is that frame's pixels, the window left hidden.
    w.send(Event::Told(Told::Visible(false)));
    thread::sleep(Duration::from_millis(100));
    let hidden = ask("click #add");
    assert!(
        hidden.contains("handled: click") && !hidden.contains("error"),
        "{hidden}"
    );
    assert_eq!(added.load(SeqCst), 3);
    let shot = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("devtools-hidden.png");
    let wrote = ask(&format!("screenshot {}", shot.display()));
    assert!(wrote.contains("wrote") && !wrote.contains("error"), "{wrote}");
    // With no request waiting, the hidden window draws nothing.
    thread::sleep(Duration::from_millis(200));
    let resting = w.presented().frame;
    thread::sleep(Duration::from_millis(300));
    assert_eq!(w.presented().frame, resting, "hidden, no request: no frame");
    w.send(Event::Told(Told::Visible(true)));
    thread::sleep(Duration::from_millis(500));
    assert_eq!(added.load(SeqCst), 3, "shown again, nothing more runs");
}

/// A text selector means the control: a button whose text is the text in
/// another case before a text that contains it, and a text only contained
/// in several controls is refused with the list.
#[test]
fn a_text_selector_prefers_the_control_and_refuses_an_ambiguous_one() {
    let pressed = Signal::labeled("pressed", Vec::<&'static str>::new());
    let button = move |who: &'static str, label: &'static str| {
        div()
            .named(who)
            .height(30.)
            .on_click(move |_| pressed.update(|p| p.push(who)))
            .child(text(label))
    };
    let scenario = Scenario::measuring(
        move || {
            div()
                .size(pct(100.0))
                .child(text("Going back is fine"))
                .child(button("back", "Back"))
                .child(button("feedback", "Send feedback"))
                .child(button("backup", "Backup now"))
                .into_element()
        },
        320,
        240,
        1.0,
    )
    .expect("a scenario");
    let mut s = Session::new(scenario).expect("a session");
    let out = s.run("click back").expect("a button whose text is it in another case");
    assert_eq!(pressed.get_untracked(), ["back"], "{out}");
    let err = s.run("click ack").expect_err("contained in three controls");
    assert!(
        err.contains("3 nodes contain it") && err.contains("Send feedback") && err.contains("Backup now"),
        "{err}"
    );
    let out = s.run("node fine").expect("contained in one node");
    assert!(out.contains("Going back is fine"), "{out}");
}
