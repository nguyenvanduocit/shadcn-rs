use std::path::Path;
use std::time::Duration;

use gui::compositor::input_log::Event;
use gui::div;
use gui::field::FieldConfig;
use gui::prelude::*;

#[expect(clippy::expect_used, reason = "the test waits for published incident evidence")]
fn published_logs(dir: &Path, incident: &str) -> Vec<String> {
    let start = std::time::Instant::now();
    loop {
        let logs: Vec<_> = std::fs::read_dir(dir)
            .expect("session directory")
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "log"))
            .map(|path| std::fs::read_to_string(path).expect("published session log"))
            .collect();
        if logs.iter().any(|body| body.contains(incident)) {
            return logs;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "session did not publish {incident}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[expect(
    clippy::panic,
    clippy::expect_used,
    reason = "an intentional app panic and test assertions"
)]
fn record_panic(dir: &Path, shifted: bool, replace_hook: bool, cleanup: bool) -> (String, String) {
    let mut app = gui::offscreen(
        move || {
            if replace_hook {
                std::panic::set_hook(Box::new(|_| {}));
            }
            move || {
                gui::component::once::component(move || {
                    let body = move || {
                        div()
                            .size(100.0)
                            .on_click(move |_| {
                                let _cleanup = Cleanup(cleanup);
                                if shifted {
                                    panic!("do not write this payload");
                                }
                                panic!("do not write this payload");
                            })
                            .into_element()
                    };
                    // D392: shifted, the component call itself sits on
                    // another line; its body (type and label) is the same.
                    #[expect(clippy::if_same_then_else, reason = "the two calls differ in their line only")]
                    let inner = if shifted {
                        gui::component::once::component(body)
                    } else {
                        gui::component::once::component(body)
                    };
                    inner.named("ProbeInner").into_element()
                })
                .named("ProbeOuter")
                .into_element()
            }
        },
        gui::RunOptions::default().field(Some(FieldConfig::new(dir, gui::field::app!()))),
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .expect("offscreen window");
    let started = std::time::Instant::now();
    while app.presented().commit == 0 {
        assert!(started.elapsed() < Duration::from_secs(5), "first frame timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
    app.send(Event::Moved(10.0, 10.0));
    app.send(Event::Primary(true));
    app.send(Event::Primary(false));
    let started = std::time::Instant::now();
    while !std::fs::read_dir(dir)
        .expect("session")
        .flatten()
        .any(|e| std::fs::read_to_string(e.path()).is_ok_and(|s| s.contains(" incident panic ")))
    {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "panic did not reach the recorder"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(app);
    let body = published_logs(dir, " incident panic ").join("\n");
    assert!(!body.contains("do not write this payload"));
    let panics: Vec<_> = body.lines().filter(|line| line.contains(" incident panic ")).collect();
    assert_eq!(panics.len(), 1, "{body}");
    let incident = panics.first().expect("panic");
    assert!(incident.contains("site Click"), "{incident}");
    assert!(incident.contains("\"ProbeInner\" \"ProbeOuter\""), "{incident}");
    (
        incident.split_whitespace().nth(3).expect("signature").to_owned(),
        (*incident).to_owned(),
    )
}

#[test]
fn panic_signature_survives_a_line_shift() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-incidents-{}", std::process::id()));
    let (first, first_line) = record_panic(&base.join("first"), false, false, false);
    let (same, _) = record_panic(&base.join("same"), false, false, false);
    let (shifted, shifted_line) = record_panic(&base.join("shifted"), true, false, false);
    let (with_cleanup, _) = record_panic(&base.join("cleanup"), false, false, true);
    assert_eq!(first, same);
    assert_eq!(first, shifted);
    assert_eq!(first, with_cleanup);
    let location = |line: &str| line.split(" location ").nth(1).unwrap_or_default().to_owned();
    assert_ne!(location(&first_line), location(&shifted_line));
    std::fs::remove_dir_all(base).expect("remove test directory");
}

#[test]
fn replacing_the_hook_keeps_an_arbiter_record_without_a_location() {
    const CHILD: &str = "GUI_FIELD_NO_HOOK_CHILD";
    if let Some(dir) = std::env::var_os(CHILD) {
        let (_, line) = record_panic(Path::new(&dir), false, true, false);
        assert!(line.contains("location -"), "{line}");
        return;
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-no-hook-{}", std::process::id()));
    let result = std::process::Command::new(std::env::current_exe().expect("test executable"))
        .args([
            "--exact",
            "replacing_the_hook_keeps_an_arbiter_record_without_a_location",
            "--nocapture",
        ])
        .env(CHILD, &dir)
        .output()
        .expect("run child");
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stdout));
    std::fs::remove_dir_all(dir).expect("remove test directory");
}

struct Cleanup(bool);

impl Drop for Cleanup {
    fn drop(&mut self) {
        if self.0 {
            std::panic::catch_unwind(|| {
                let values = std::hint::black_box([255_u8, 1]);
                std::hint::black_box(values.into_iter().sum::<u8>());
            })
            .ok();
        }
    }
}

#[test]
fn drop_does_not_wait_for_a_busy_handler() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-busy-{}", std::process::id()));
    let (entered, running) = std::sync::mpsc::channel();
    let mut app = gui::offscreen(
        move || {
            move || {
                div()
                    .size(100.0)
                    .on_click(move |_| {
                        entered.send(()).ok();
                        std::thread::sleep(Duration::from_secs(3));
                    })
                    .into_element()
            }
        },
        gui::RunOptions::default().field(Some(FieldConfig::new(&dir, gui::field::app!()))),
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .expect("window");
    let started = std::time::Instant::now();
    while app.presented().commit == 0 {
        assert!(started.elapsed() < Duration::from_secs(10), "present timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
    app.send(Event::Moved(10.0, 10.0));
    app.send(Event::Primary(true));
    app.send(Event::Primary(false));
    running.recv_timeout(Duration::from_secs(10)).expect("handler running");
    let dropping = std::time::Instant::now();
    drop(app);
    let elapsed = dropping.elapsed();
    assert!(elapsed < Duration::from_millis(100), "{elapsed:?}");
    println!("busy-handler drop {elapsed:?}");
    let start = std::time::Instant::now();
    loop {
        if std::fs::read_dir(&dir)
            .expect("fixture")
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "log"))
            .any(|p| std::fs::read_to_string(p).is_ok_and(|s| s.ends_with("cut\nend clean\n")))
        {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(2), "missing cut marker");
        std::thread::sleep(Duration::from_millis(5));
    }
    std::fs::remove_dir_all(dir).expect("fixture");
}

#[test]
fn abort_is_recovered_by_the_next_open() {
    const CHILD: &str = "GUI_FIELD_ABORT_CHILD";
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-abort-{}", std::process::id()));
    let open = |path: &Path| {
        gui::offscreen(
            || || div().size(100.0).into_element(),
            gui::RunOptions::default().field(Some(FieldConfig::new(path, gui::field::app!()))),
            (100, 100),
            1.0,
            Duration::from_millis(16),
        )
        .expect("field session")
    };
    if let Some(path) = std::env::var_os(CHILD) {
        let session = open(Path::new(&path));
        let start = std::time::Instant::now();
        while session.presented().commit == 0 {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "child did not present its first frame"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        std::process::abort();
    }
    let result = std::process::Command::new(std::env::current_exe().expect("test executable"))
        .args(["--exact", "abort_is_recovered_by_the_next_open"])
        .env(CHILD, &dir)
        .output()
        .expect("run abort child");
    assert!(!result.status.success());
    let session = open(&dir);
    let start = std::time::Instant::now();
    while session.presented().commit == 0 {
        assert!(start.elapsed() < Duration::from_secs(5), "recovery did not open");
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(session);
    let logs = published_logs(&dir, " incident abort ");
    assert_eq!(
        logs.iter()
            .flat_map(|l| l.lines())
            .filter(|l| l.contains(" incident abort "))
            .count(),
        1
    );
    std::fs::remove_dir_all(dir).expect("remove test directory");
}

#[test]
fn a_sixty_millisecond_live_frame_records_one_hang() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-live-hang-{}", std::process::id()));
    let app = gui::offscreen(
        || {
            let first = std::cell::Cell::new(true);
            move || {
                if first.replace(false) {
                    std::thread::sleep(Duration::from_millis(60));
                }
                div().size(100.0).into_element()
            }
        },
        gui::RunOptions::default().field(Some(FieldConfig::new(&dir, gui::field::app!()))),
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .expect("offscreen window");
    let started = std::time::Instant::now();
    while app.presented().commit == 0 {
        assert!(started.elapsed() < Duration::from_secs(10), "present timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
    let started = std::time::Instant::now();
    while !std::fs::read_dir(&dir)
        .expect("session")
        .flatten()
        .any(|e| std::fs::read_to_string(e.path()).is_ok_and(|s| s.contains(" incident hang ")))
    {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "hang did not reach the recorder"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(app);
    let hangs = published_logs(&dir, " incident hang ")
        .into_iter()
        .map(|s| {
            s.lines()
                .filter(|l| l.contains(" incident hang ") && l.contains(" frame 1 "))
                .count()
        })
        .sum::<usize>();
    assert_eq!(hangs, 1, "the slow first frame is reported once");
    std::fs::remove_dir_all(dir).expect("remove test directory");
}
