use std::path::PathBuf;
use std::time::Duration;

use gui::compositor::input_log::{Event, InputLog, Observation};
use gui::div;
use gui::field::FieldConfig;
use gui::prelude::*;

use std::path::Path;

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

fn directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-log-{}", std::process::id()))
}

#[test]
fn a_live_session_records_redacted_boundary_values() {
    let dir = directory();
    let mut config = FieldConfig::new(&dir, gui::field::app!());
    // Use the same writer with redaction bypassed to exercise the referee.
    if std::env::var_os("GUI_TEST_SKIP_FIELD_REDACTION").is_some() {
        config = config.with_full_content();
    }
    let mut app = gui::offscreen(
        || {
            let first = std::cell::Cell::new(true);
            move || {
                if first.replace(false) {
                    // Keep this session on exit so the referee reads the file.
                    std::thread::sleep(Duration::from_millis(60));
                }
                div().size(100.0).into_element()
            }
        },
        gui::RunOptions {
            field: Some(config),
            ..gui::RunOptions::default()
        },
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .expect("offscreen window");

    gui::random::seed(137);
    let redacted = "秘密🙂Éβ９";
    use gui::compositor::input_log::Told;
    app.send(Event::Told(Told::Chrome(gui::window::Chrome {
        title: redacted.to_owned(),
        ..gui::window::Chrome::default()
    })));
    app.send(Event::Act(accesskit::ActionRequest {
        action: accesskit::Action::SetValue,
        target_tree: accesskit::TreeId::ROOT,
        target_node: accesskit::NodeId(0),
        data: Some(accesskit::ActionData::Value(redacted.into())),
    }));
    let mut secrets = Vec::new();
    for _ in 0..128 {
        let secret = format!("秘密🙂{:016x}", gui::random::next_u64());
        secrets.push(secret.clone());
        app.send(Event::Key {
            key: gui::events::Key::Character(secret.as_str().into()),
            text: Some(secret.clone()),
            repeat: false,
        });
        app.send(Event::Preedit(gui::edit::Preedit {
            cursor: Some((6, 10)),
            text: secret.clone(),
        }));
        app.send(Event::Key {
            key: gui::Key::Dead(Some('β')),
            text: None,
            repeat: false,
        });
        app.send(Event::Told(Told::Paste {
            len: Some(secret.len()),
            text: Some(secret.clone()),
        }));
        app.send(Event::Commit(secret));
    }
    let started = std::time::Instant::now();
    while app.presented().commit == 0 {
        assert!(started.elapsed() < Duration::from_secs(10), "first commit timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(app);

    let start = std::time::Instant::now();
    let text = loop {
        let report = std::fs::read_dir(&dir)
            .expect("recording directory")
            .flatten()
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|ext| ext == "log"));
        if let Some(path) = report {
            break std::fs::read_to_string(path).expect("session");
        }
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "kept report was not published"
        );
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(text.ends_with("end clean\n"));
    for secret in &secrets {
        assert!(!text.contains(secret), "a generated secret reached the file");
    }
    assert!(
        !text.contains(['秘', '密', '🙂']),
        "a generated character reached the file"
    );
    let log = InputLog::parse(&text).expect("parse report");
    assert_eq!(
        log.events
            .iter()
            .filter(|e| matches!(
                &e.event,
                Event::Key {
                    key: gui::Key::Dead(Some('a')),
                    ..
                }
            ))
            .count(),
        128
    );
    assert_eq!(
        log.events
            .iter()
            .filter(|e| matches!(
                &e.event,
                Event::Told(Told::Paste {
                    len: Some(26),
                    text: None
                })
            ))
            .count(),
        128
    );
    assert_eq!(
        log.events
            .iter()
            .filter(|e| matches!(&e.event,
                Event::Key { key: gui::Key::Character(key), text: Some(typed), .. }
                    if key.starts_with("xxx") && typed.starts_with("xxx")
            ))
            .count(),
        128
    );
    assert_eq!(
        log.events
            .iter()
            .filter(|e| matches!(e.event, Event::Commit(_)))
            .count(),
        128
    );
    assert_eq!(
        log.events
            .iter()
            .filter(|e| matches!(&e.event, Event::Preedit(p) if p.cursor == Some((2, 3))))
            .count(),
        128
    );
    assert!(
        log.events
            .iter()
            .any(|e| matches!(&e.event, Event::Told(Told::Chrome(chrome)) if chrome.title == "xxxAa0"))
    );
    assert!(log.events.iter().any(|e| matches!(&e.event, Event::Act(request)
        if matches!(&request.data, Some(accesskit::ActionData::Value(value)) if value.as_ref() == "xxxAa0"))));
    std::fs::remove_dir_all(dir).expect("remove test directory");
}

#[test]
fn field_off_costs_nothing_and_field_on_adds_no_steady_frame_allocations() {
    let measure = |config| gui::field::measure_steady_frames(config, 600).expect("frame probe");
    let (baseline, disabled_writer) = measure(None);
    let baseline = baseline.expect("counting allocator");
    assert_eq!(disabled_writer, None);
    let offscreen = gui::offscreen(
        || || div().into_element(),
        gui::RunOptions::default(),
        (32, 32),
        1.0,
        Duration::from_millis(16),
    )
    .expect("offscreen field-off window");
    assert_eq!(offscreen.field_writer_name(), None);
    drop(offscreen);
    let dir = directory().with_extension("cost");
    let (enabled, writer) = measure(Some(FieldConfig::new(&dir, gui::field::app!())));
    assert_eq!(writer.as_deref(), Some("gui input log"));
    assert_eq!(enabled, Some(baseline));
    assert_eq!(measure(None), (Some(baseline), None));
    println!("600 live frames, each configuration: {baseline:?}");
    assert!(std::fs::read_dir(&dir).expect("session directory").all(|e| {
        e.expect("entry")
            .path()
            .extension()
            .is_none_or(|ext| ext != "log" && ext != "active")
    }));
    std::fs::remove_dir_all(dir).expect("remove test directory");
}

#[test]
fn version_three_boundaries_round_trip() {
    let log = InputLog::parse(concat!(
        "gui-input-log 3\nplatform macos\nwindow 100 100 1\n",
        "build test 0.1.0 -\ngui 0.1.0 -\nprofile debug\nseed 42\nwall 0\ncontent redacted\nenv abcd\n",
        "0 move 1 2\n1 paste 7\n2 lost\n3 settings 1 0 0 1 0\n",
        "4 obs frame 1 000000000000002a\n4.5 incident hang 0123456789abcdef frame 1\nlossy\ntruncated\nend clean\n",
    ))
    .expect("v3 log");
    assert_eq!(log.events.len(), 4);
    assert_eq!(log.observed.first().expect("frame").what, Observation::Frame(1, 42));
    let copy = InputLog::parse(&log.write()).expect("round trip");
    assert_eq!(copy, log);
}

#[test]
fn repeated_layout_script_has_the_same_digest() {
    fn script(dir: &Path) -> [(u64, u64); 2] {
        let mut app = gui::offscreen(
            || {
                || {
                    div()
                        .size(gui::pct(100.0))
                        .child(div().width(gui::pct(75.0)).height(30.0))
                        .into_element()
                }
            },
            gui::RunOptions {
                field: Some(FieldConfig::new(dir, gui::field::app!())),
                ..gui::RunOptions::default()
            },
            (100, 100),
            1.0,
            Duration::from_millis(16),
        )
        .expect("offscreen window");
        wait_for_record(dir, " obs frame 1 ");
        app.send(Event::Told(gui::compositor::input_log::Told::Resized {
            size: (160, 110),
            scale: 1.0,
        }));
        let text = wait_for_record(dir, " obs frame 2 ");
        drop(app);
        let log = InputLog::parse(&text).expect("parse report");
        let mut frames = log.observed.into_iter().filter_map(|o| match o.what {
            Observation::Frame(n, digest) => Some((n, digest)),
            _ => None,
        });
        [
            frames.next().expect("initial frame"),
            frames.next().expect("changed frame"),
        ]
    }
    let base = directory().with_extension("digests");
    let first = script(&base.join("first"));
    let again = script(&base.join("again"));
    assert_eq!(first, again);
    let [initial, changed] = first;
    assert_ne!(initial.1, changed.1);
    let digest = format!("{:016x}", changed.1);
    println!("second digest {digest}");
    assert_eq!(
        digest, "b399a6f76351ca44",
        "the engine changed the recorded layout digest"
    );
    std::fs::remove_dir_all(base).expect("remove test directory");
}

#[test]
fn queued_input_follows_the_focus_settings_read() {
    use gui::compositor::input_log::Told;
    let dir = directory().with_extension("focus-order");
    let (release, blocked) = std::sync::mpsc::channel();
    let mut app = gui::offscreen(
        move || {
            blocked.recv_timeout(Duration::from_secs(10)).expect("release UI");
            || div().size(100.0).into_element()
        },
        gui::RunOptions {
            field: Some(FieldConfig::new(&dir, gui::field::app!())),
            ..Default::default()
        },
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .expect("window");
    app.send(Event::Told(Told::Focused));
    app.send(Event::Commit("test input".to_owned()));
    let start = std::time::Instant::now();
    while app.take_forward_latencies().is_empty() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "render did not forward the IME event"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    // Give a writer that records on forwarding time a chance to flush.
    std::thread::sleep(Duration::from_millis(300));
    release.send(()).expect("release UI");
    let log = wait_for_record(&dir, " commit \"aaaa aaaaa\"");
    let log = if log.contains(" settings ") {
        log
    } else {
        wait_for_record(&dir, " settings ")
    };
    let boundaries: Vec<_> = InputLog::parse(&log)
        .expect("log")
        .events
        .into_iter()
        .filter_map(|e| match e.event {
            Event::Told(Told::Focused) => Some("focus"),
            Event::Told(Told::Settings(_)) => Some("settings"),
            Event::Commit(_) => Some("commit"),
            _ => None,
        })
        .collect();
    assert_eq!(boundaries, ["focus", "settings", "commit"]);
    drop(app);
    std::fs::remove_dir_all(dir).expect("fixture");
}

#[expect(clippy::expect_used, reason = "a missing field fixture fails its test")]
fn wait_for_record(dir: &Path, needle: &str) -> String {
    let start = std::time::Instant::now();
    loop {
        for entry in std::fs::read_dir(dir).expect("session directory").flatten() {
            if let Ok(text) = std::fs::read_to_string(entry.path())
                && text.contains(needle)
            {
                return text;
            }
        }
        assert!(start.elapsed() < Duration::from_secs(10), "missing record {needle:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn ordinary_pointer_bursts_do_not_report_slow_input() {
    let dir = directory().with_extension("hops");
    let mut app = gui::offscreen(
        || || div().size(100.0).into_element(),
        gui::RunOptions {
            field: Some(FieldConfig::new(&dir, gui::field::app!())),
            ..Default::default()
        },
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .expect("window");
    for n in 0..120_u16 {
        app.send(Event::Moved(f32::from(n % 50), 20.0));
        app.send(Event::Primary(true));
        app.send(Event::Primary(false));
        std::thread::sleep(Duration::from_millis(8));
    }
    app.send(Event::Commit("sentinel".to_owned()));
    let log = wait_for_record(&dir, " commit \"aaaaaaaa\"");
    assert!(!log.contains(" incident slow-input "), "{log}");
    drop(app);
    std::fs::remove_dir_all(dir).expect("fixture");
}
