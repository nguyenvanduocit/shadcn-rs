//! What telemetry costs the UI thread: the frame observer it attaches copies the numbers and queues them, with no
//! allocation per frame.

use std::path::PathBuf;
use std::time::Duration;

use gui::inspect::FrameReport;
use gui_telemetry::{Config, State, Telemetry};

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

#[test]
fn the_frame_observer_allocates_nothing_per_frame_on_the_ui_thread() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("telemetry-cost-{}", std::process::id()));
    let config = Config::new(gui::field::App::new("my-app", "2.1.0"), &dir)
        .client_token("pubtest")
        .rum_application("test-app")
        // Nothing listens there: sends fail and are kept, on the worker's thread.
        .endpoint("http://127.0.0.1:1")
        .interval(Duration::from_secs(3600))
        .enabled(true)
        .record_input(true);
    let telemetry = Telemetry::start(config);
    assert_eq!(telemetry.state(), State::Active);
    let options = telemetry.attach(gui::RunOptions::default());
    let observer = options.on_frame.clone().unwrap();
    let report = FrameReport::default();
    // The first sends warm the channel; then each is measured.
    for _ in 0..8 {
        assert!(observer.tell(&report));
    }
    let (told, heap) = gui::heap::measure(|| (0..10_000).all(|_| observer.tell(&report)));
    assert!(told);
    let heap = heap.expect("the counting allocator");
    assert_eq!(heap.allocations, 0, "10 000 frames told: {heap:?}");
    drop(options);
    drop(telemetry);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn an_app_frame_observer_that_panicked_is_not_called_again_through_telemetry() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("telemetry-panic-{}", std::process::id()));
    let config = Config::new(gui::field::App::new("my-app", "2.1.0"), &dir)
        .client_token("pubtest")
        .endpoint("http://127.0.0.1:1")
        .interval(Duration::from_secs(3600))
        .enabled(true);
    let telemetry = Telemetry::start(config);
    assert_eq!(telemetry.state(), State::Active);
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let app = gui::FrameObserver::new(move |_report: &FrameReport| {
        counted.fetch_add(1, Ordering::Relaxed);
        panic!("the app's observer is wrong");
    });
    let mut options = gui::RunOptions::default();
    options.on_frame = Some(app);
    let options = telemetry.attach(options);
    let observer = options.on_frame.clone().unwrap();
    let report = FrameReport::default();
    for _ in 0..100 {
        assert!(observer.tell(&report), "telemetry's own observer keeps running");
    }
    assert_eq!(
        calls.load(Ordering::Relaxed),
        1,
        "the panicking app observer runs once, as the window would drop it"
    );
    drop(options);
    drop(telemetry);
    std::fs::remove_dir_all(dir).ok();
}
