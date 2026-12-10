//! What telemetry costs the UI thread (D300): no observer on a frame (records go through the engine's pool, which
//! neither locks nor allocates), and an input queued for the worker with no allocation of telemetry's own.

#![expect(clippy::unwrap_used, reason = "a failed step is a failed test")]

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use gui::IntoElement;
use gui::inspect::FrameReport;
use gui::observe::InputSeen;
use gui::{Styled, window::Input};
use gui_telemetry::{Config, State, Telemetry};

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

fn config(name: &str) -> (Config, PathBuf) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("telemetry-cost-{name}-{}", std::process::id()));
    let config = Config::new(gui::field::App::new("my-app", "2.1.0"), &dir)
        .client_token("pubtest")
        .rum_application("test-app")
        // Nothing listens there: sends fail and are kept, on the worker's thread.
        .endpoint("http://127.0.0.1:1")
        .interval(Duration::from_secs(3600))
        .enabled(true)
        .record_input(true);
    (config, dir)
}

/// Frames reach telemetry only through the record pool: `attach` hooks no frame observer, and leaves the app's as
/// it was.
#[test]
fn telemetry_hooks_no_observer_into_a_frame() {
    let (config, dir) = config("frame");
    let telemetry = Telemetry::start(config);
    assert_eq!(telemetry.state(), State::Active);
    let options = telemetry.attach(gui::RunOptions::default());
    assert!(options.on_frame.is_none(), "no per-frame observer");
    assert!(options.profile.is_some(), "the window's records go to telemetry's pool");
    let app = gui::FrameObserver::new(|_report: &FrameReport| {});
    let mut own = gui::RunOptions::default();
    own.on_frame = Some(app.clone());
    let own = telemetry.attach(own);
    assert_eq!(
        own.on_frame,
        Some(app),
        "the app's frame observer is its own, untouched"
    );
    drop((options, own));
    drop(telemetry);
    std::fs::remove_dir_all(dir).ok();
}

/// The calling thread owns one buffer. The telemetry owner builds the JSON map.
#[test]
fn app_events_copy_attributes_in_one_allocation() {
    let (config, dir) = config("app-event");
    let telemetry = Telemetry::start(config);
    let events = telemetry.events();
    let attributes = [("screen", "results"), ("operation", "refresh")];
    let (_, heap) = gui::heap::measure(|| events.event("action", &attributes));
    assert_eq!(heap.unwrap().allocations, 1);
    drop(telemetry);
    std::fs::remove_dir_all(dir).ok();
}

/// What a click and a key in a real window are seen as.
fn seen_inputs() -> Vec<InputSeen> {
    let got = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&got);
    let options = gui::RunOptions::default().on_input(Some(gui::observe::InputObserver::new(move |seen| {
        sink.lock().unwrap_or_else(PoisonError::into_inner).push(seen);
    })));
    let mut window = gui::offscreen(
        || {
            let name = gui::TextField::new("");
            move || {
                gui::div()
                    .width(100.)
                    .height(100.)
                    .child(gui::text_input(&name).width(80.).height(30.))
                    .into_element()
            }
        },
        options,
        (100, 100),
        1.,
        Duration::from_millis(16),
    )
    .unwrap();
    let until = Instant::now().checked_add(Duration::from_secs(10)).unwrap();
    while window.presented().frame == 0 {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(20));
    }
    window.input(Input::MouseDown { x: 10., y: 10. });
    window.input(Input::MouseUp { x: 10., y: 10. });
    window.input(Input::Key(gui::KeyEvent::for_test(
        gui::Key::Character("a".into()),
        Some("a".to_owned()),
        gui::Modifiers::default(),
    )));
    while got.lock().unwrap_or_else(PoisonError::into_inner).len() < 2 {
        assert!(Instant::now() < until, "inputs seen");
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(window);
    got.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// D300: telemetry's input observer queues what it is told for the worker and allocates nothing of its own.
#[test]
fn an_input_is_queued_with_no_allocation() {
    let seen = seen_inputs();
    let (config, dir) = config("input");
    let telemetry = Telemetry::start(config);
    let options = telemetry.attach(gui::RunOptions::default());
    let observer = options.on_input.clone().unwrap();
    // Copies made before counting: the engine hands each input over by value.
    let inputs: Vec<InputSeen> = seen.iter().cycle().take(400).cloned().collect();
    let mut inputs = inputs.into_iter();
    // The first tells warm the queue.
    for seen in inputs.by_ref().take(8) {
        assert!(observer.tell(seen));
    }
    let (told, heap) = gui::heap::measure(|| inputs.all(|seen| observer.tell(seen)));
    assert!(told);
    let heap = heap.expect("the counting allocator");
    assert_eq!(heap.allocations, 0, "392 inputs told: {heap:?}");
    drop(options);
    drop(telemetry);
    std::fs::remove_dir_all(dir).ok();
}
