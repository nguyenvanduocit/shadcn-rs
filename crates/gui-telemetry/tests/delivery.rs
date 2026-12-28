//! FIELD-SEND-A r1 review repros (docs/m10/field-send-a-r1-findings.md, Codex's X1–X8), kept as regressions: each
//! drives a real `Telemetry` against a local intake that answers a script of statuses and keeps what it accepted.
#![expect(clippy::unwrap_used, reason = "a failed step is a failed test")]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use gui::observe::InputObserver;
use gui::prelude::*;
use gui::window::Input;
use gui_telemetry::{Config, Delivery, State, Telemetry};
use serde_json::Value;

#[path = "support/intake.rs"]
pub mod local;
mod support;

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("cdx-{name}-{}", std::process::id()));
    drop(fs::remove_dir_all(&dir));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// An intake answering `statuses` in turn to log posts (202 once they run out), keeping the logs of the 202s.
fn intake(statuses: &'static [u16]) -> (String, Arc<Mutex<Vec<Value>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let got = Arc::new(Mutex::new(Vec::new()));
    let store = Arc::clone(&got);
    thread::spawn(move || {
        let mut statuses = statuses.iter().copied();
        for stream in listener.incoming() {
            let mut r = BufReader::new(stream.unwrap());
            let mut line = String::new();
            r.read_line(&mut line).unwrap();
            let mut len = 0;
            loop {
                let mut header = String::new();
                if r.read_line(&mut header).unwrap() == 0 || header == "\r\n" {
                    break;
                }
                if let Some(n) = header.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = n.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            let status = if line.starts_with("POST /logs?") {
                let status = statuses.next().unwrap_or(202);
                if status == 202 {
                    let json = miniz_oxide::inflate::decompress_to_vec_zlib(&body).unwrap();
                    store
                        .lock()
                        .unwrap()
                        .extend(serde_json::from_slice::<Vec<Value>>(&json).unwrap());
                }
                status
            } else {
                202
            };
            write!(
                r.get_mut(),
                "HTTP/1.1 {status} Result\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
        }
    });
    (url, got)
}

fn config(url: &str, dir: &Path, service: &'static str) -> Config {
    Config::new(gui::field::App::new(service, "1"), dir)
        .client_token("local-test")
        .rum_application("")
        .endpoint(url)
        .interval(Duration::from_secs(60))
        .enabled(true)
}

/// Hold one accepted request open while a second worker walks the same spool.
#[test]
fn field_send_b_live_workers_claim_groups_before_posting() {
    let dir = folder("claims");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (entered, wait) = mpsc::channel();
    let (release, held) = mpsc::channel();
    let accepted = Arc::new(Mutex::new(Vec::<Value>::new()));
    let store = Arc::clone(&accepted);
    thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let first = Arc::clone(&store);
        thread::spawn(move || {
            let mut reader = BufReader::new(stream);
            read_claimed_logs(&mut reader, &first);
            entered.send(()).unwrap();
            held.recv_timeout(Duration::from_secs(8)).unwrap();
            reply_accepted(&mut reader);
        });
        for stream in listener.incoming() {
            let mut reader = BufReader::new(stream.unwrap());
            read_claimed_logs(&mut reader, &store);
            reply_accepted(&mut reader);
        }
    });
    let first = Telemetry::start(config(&url, &dir, "first"));
    wait.recv_timeout(Duration::from_secs(5)).unwrap();
    drop(Telemetry::start(config(&url, &dir, "second")));
    release.send(()).unwrap();
    drop(first);
    let logs = accepted.lock().unwrap();
    for service in ["first", "second"] {
        assert_eq!(logs.iter().filter(|l| l["service"] == service).count(), 1, "{service}");
    }
    fs::remove_dir_all(dir).unwrap();
}

fn read_claimed_logs(reader: &mut BufReader<std::net::TcpStream>, store: &Mutex<Vec<Value>>) {
    let mut len = 0;
    loop {
        let mut line = String::new();
        assert_ne!(reader.read_line(&mut line).unwrap(), 0);
        if line == "\r\n" {
            break;
        }
        if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            len = n.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; len];
    reader.read_exact(&mut body).unwrap();
    let body = miniz_oxide::inflate::decompress_to_vec_zlib(&body).unwrap();
    store
        .lock()
        .unwrap()
        .extend(serde_json::from_slice::<Vec<Value>>(&body).unwrap());
}

fn reply_accepted(reader: &mut BufReader<std::net::TcpStream>) {
    reader
        .get_mut()
        .write_all(b"HTTP/1.1 202 Result\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
        .unwrap();
}

/// X2: a group split over two requests whose second fails is not resent whole: what the intake took stays taken.
#[test]
fn a_batch_prefix_is_not_accepted_twice() {
    let dir = folder("retry");
    let offline = Telemetry::start(config("http://127.0.0.1:1", &dir, "review"));
    assert_eq!(offline.state(), State::Active);
    let payload = "x".repeat(600_000);
    for id in 0..10 {
        offline
            .events()
            .event("retry", &[("id", &id.to_string()), ("payload", &payload)]);
    }
    drop(offline);
    // The session is a separate group. Accept it and the events' first prefix,
    // refuse the suffix once, then let the next run retry what remains.
    let intake = local::Intake::start(&[202, 202, 500]);
    let first = Telemetry::start(config(&intake.url, &dir, "review"));
    // The first run takes the refusal: a run refused with nothing else to send leaves the suffix to the next one.
    intake.wait_for("the refused suffix", |got| got.iter().any(|g| g.status == 500));
    drop(first);
    let next = Telemetry::start(config(&intake.url, &dir, "review"));
    intake.wait_for("every event", |got| {
        got.iter()
            .filter(|g| g.accepted())
            .flat_map(local::Got::logs)
            .filter(|log| log["kind"] == "event")
            .count()
            >= 10
    });
    drop(next);
    let mut counts = [0u32; 10];
    for log in intake.logs().iter().filter(|l| l["kind"] == "event") {
        let id: usize = log["app.id"].as_str().unwrap().parse().unwrap();
        counts[id] = counts[id].saturating_add(1);
    }
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(counts, [1; 10], "accepted copies by app event ID");
}

/// X8: a protected field the app gives (its name) cannot put a log over the intake's limit.
#[test]
fn protected_fields_still_obey_the_log_limit() {
    let dir = folder("hard-stop");
    let (url, got) = intake(&[]);
    let service = Box::leak("s".repeat(1_000_000).into_boxed_str());
    drop(Telemetry::start(config(&url, &dir, service)));
    let size = serde_json::to_vec(&got.lock().unwrap()[0]).unwrap().len();
    fs::remove_dir_all(dir).unwrap();
    assert!(size < 1_000_000, "intake received a {size}-byte session log");
}

/// X3: only a 2xx acknowledges a log: a 304 leaves it spooled for the next send.
#[test]
fn a_non_2xx_does_not_acknowledge_a_log() {
    let dir = folder("status");
    let (url, got) = intake(&[304]);
    let cfg = config(&url, &dir, "review");
    let worker = Telemetry::start(cfg.clone());
    let session = worker.session().to_owned();
    drop(worker);
    assert!(!support::spooled(&dir).is_empty());
    support::replay(cfg);
    let accepted = got
        .lock()
        .unwrap()
        .iter()
        .filter(|log| log["session_id"] == session)
        .count();
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(accepted, 1, "the 304 left the session for the next run");
}

/// X4: files a crash left half written count towards the spool's disk cap, and do not outlive the next start.
#[test]
fn abandoned_spool_writes_count_towards_the_disk_cap() {
    let dir = folder("crash");
    let spool = dir.join("spool");
    fs::create_dir(&spool).unwrap();
    for tag in ["aaaaaaaa", "bbbbbbbb"] {
        let path = spool.join(format!("1765324800000-{tag}-000002-o32.jsonl.tmp"));
        fs::File::create(path).unwrap().set_len(31_457_280).unwrap();
    }
    let (url, _) = intake(&[]);
    drop(Telemetry::start(config(&url, &dir, "review")));
    let bytes: u64 = fs::read_dir(spool)
        .unwrap()
        .map(|e| e.unwrap().metadata().unwrap().len())
        .sum();
    fs::remove_dir_all(dir).unwrap();
    assert!(bytes <= 52_428_800, "restart left {bytes} bytes in the spool");
}

fn frame() {
    let mut s = gui::Scenario::measuring(|| gui::text("hello"), 100, 100, 1.0).unwrap();
    s.settle().unwrap();
}

/// X5: workers of one install, one after the other, share its daily cap: here 4,000 B left of the records' part (D574).
#[test]
fn live_workers_share_one_daily_cap() {
    let dir = folder("daily");
    fs::create_dir(dir.join("spool")).unwrap();
    let day = std::time::UNIX_EPOCH
        .elapsed()
        .unwrap()
        .as_secs()
        .checked_div(86_400)
        .unwrap();
    fs::write(dir.join("spool/volume"), format!("{day} 122876000\n")).unwrap();
    let (url, got) = intake(&[]);
    let first = Telemetry::start(config(&url, &dir, "review"));
    let second = Telemetry::start(config(&url, &dir, "review"));
    for t in [first, second] {
        thread::spawn(move || {
            t.attach(gui::RunOptions::default()).profile.unwrap().attach();
            gui::profile::page(Box::leak("p".repeat(2400).into_boxed_str()));
            frame();
            drop(t);
        })
        .join()
        .unwrap();
    }
    let bytes: usize = got
        .lock()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "window" || l["kind"] == "frames")
        .map(|l| serde_json::to_vec(l).unwrap().len())
        .sum();
    fs::remove_dir_all(dir).unwrap();
    // One worker's window and frames logs (names cut to 256 B, X6) take about 2,600 B: room for one, not two.
    assert!(
        bytes <= 4_000,
        "two workers admitted {bytes} bytes with 4000 bytes left for this install"
    );
}

#[test]
fn field_send_b_concurrent_starts_cannot_overspend_the_daily_cap() {
    let dir = folder("daily-concurrent");
    fs::create_dir(dir.join("spool")).unwrap();
    let day = std::time::UNIX_EPOCH
        .elapsed()
        .unwrap()
        .as_secs()
        .saturating_div(86_400);
    fs::write(dir.join("spool/volume"), format!("{day} 131071100\n")).unwrap();
    let (url, got) = intake(&[]);
    let gate = std::sync::Barrier::new(16);
    thread::scope(|scope| {
        for _ in 0..16 {
            scope.spawn(|| {
                let config = config(&url, &dir, "concurrent");
                gate.wait();
                drop(Telemetry::start(config));
            });
        }
    });
    let bytes: usize = got
        .lock()
        .unwrap()
        .iter()
        .map(|log| serde_json::to_vec(log).unwrap().len())
        .sum();
    assert!((1..=900).contains(&bytes), "admitted {bytes} bytes with 900 remaining");
    fs::remove_dir_all(dir).unwrap();
}

/// X6, X7: a window's names are charged to its share (cut to 256 B each), and every page name reaches the
/// investigator, spills included.
#[test]
fn names_fit_the_window_and_survive_ingestion() {
    let (bytes, read) = send_pages("names", 150);
    assert!(
        bytes <= 85_333 && read == 150,
        "sent {bytes} window bytes (limit 85333) and investigator decoded {read}/150 page names"
    );
}

/// X7: names past one log spill into several `frames` logs of one window, alike but for their names; the
/// investigator keeps every one. (The last window sends all its names, so no byte bound here.)
#[test]
fn spilled_names_survive_ingestion() {
    assert!(include_str!("../README.md").contains("(session_id, kind, window_index, digest(blob), digest(names))"));
    let (_, read) = send_pages("spills", 600);
    assert_eq!(read, 600, "the investigator decoded {read}/600 page names");
}

/// Send one frame after naming `count` pages of 1,000-odd bytes, and stop: the window and frames bytes the intake
/// took, and how many page names the investigator decoded from them.
fn send_pages(name: &str, count: usize) -> (usize, usize) {
    let dir = folder(name);
    let (url, got) = intake(&[]);
    let telemetry = Telemetry::start(config(&url, &dir, "review"));
    let options = telemetry.attach(gui::RunOptions::default());
    let session = telemetry.session().to_owned();
    let mut scene = gui::Scenario::measuring(|| gui::text("hello"), 100, 100, 1.).unwrap();
    scene.act("name pages", || {
        options.profile.unwrap().attach();
        for id in 0..count {
            let page = Box::leak(format!("page-{id}-{}", "x".repeat(1000)).into_boxed_str());
            gui::profile::page(page);
        }
    });
    scene.settle().unwrap();
    drop(telemetry);
    support::replay(config(&url, &dir, "review"));
    gui::profile::pool().0.attach();
    gui::profile::page_clear();
    let got: Vec<_> = got
        .lock()
        .unwrap()
        .iter()
        .filter(|l| l["session_id"] == session)
        .cloned()
        .collect();
    let windows: Vec<_> = got
        .iter()
        .filter(|l| l["kind"] == "window" || l["kind"] == "frames")
        .collect();
    let bytes: usize = windows.iter().map(|l| serde_json::to_vec(l).unwrap().len()).sum();
    let mut child = std::process::Command::new("python3")
        .args([
            "-B",
            "-c",
            "import json, sys; from field_profile import Store; s=Store(); [s.add(x) for x in json.load(sys.stdin)]; \
             r=s.ordered()[0]; r.finish(); print(sum(n.startswith('page-') for n in r.names.pages.values()))",
        ])
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    serde_json::to_writer(child.stdin.take().unwrap(), &*got).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let read: usize = String::from_utf8(out.stdout).unwrap().trim().parse().unwrap();
    fs::remove_dir_all(dir).unwrap();
    (bytes, read)
}

/// X1: a stop wakes the worker waiting on the pool even when inputs, which do not wake it, filled the queue.
#[test]
fn stop_wakes_a_feed_even_when_inputs_fill_the_queue() {
    let dir = folder("stop");
    let (url, got) = intake(&[]);
    let (seen_tx, seen_rx) = mpsc::channel();
    let mut window = gui::offscreen(
        || {
            || {
                gui::div()
                    .width(100.)
                    .height(100.)
                    .child(gui::text("hello"))
                    .into_element()
            }
        },
        gui::RunOptions::default().on_input(Some(InputObserver::new(move |seen| {
            drop(seen_tx.send(seen));
        }))),
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .unwrap();
    let until = Instant::now().checked_add(Duration::from_secs(5)).unwrap();
    while window.presented().frame == 0 {
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(10));
    }
    window.input(Input::MouseDown { x: 5.0, y: 5.0 });
    window.input(Input::MouseUp { x: 5.0, y: 5.0 });
    let seen = seen_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    drop(window);
    let telemetry = Telemetry::start(
        config(&url, &dir, "review")
            .rum_application("local-rum")
            .record_input(true)
            .interval(Duration::from_millis(20)),
    );
    let options = telemetry.attach(gui::RunOptions::default());
    let sink = options.profile.unwrap();
    let input = options.on_input.unwrap();
    telemetry.events().event("feed-ready", &[]);
    let until = Instant::now().checked_add(Duration::from_secs(5)).unwrap();
    while !got.lock().unwrap().iter().any(|l| l["message"] == "feed-ready") {
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(10));
    }
    for _ in 0..1024 {
        assert!(input.tell(seen.clone()));
    }
    let (done_tx, done_rx) = mpsc::channel();
    let stopping = thread::spawn(move || {
        drop(telemetry);
        done_tx.send(()).unwrap();
    });
    let result = done_rx.recv_timeout(Duration::from_secs(2));
    drop(sink);
    stopping.join().unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(
        result,
        Ok(()),
        "stop while the input queue is full and the feed stays open"
    );
}

/// cove T-158: sends failed for hours and nothing said so. The app is told of each that fails, with the reason, and
/// once when they work again.
#[test]
fn the_app_is_told_when_sends_fail_and_when_they_work_again() {
    let dir = folder("told");
    let (url, got) = intake(&[403, 403]);
    let (tx, told) = mpsc::channel();
    let telemetry = Telemetry::start(
        config(&url, &dir, "told")
            .interval(Duration::from_millis(100))
            .on_delivery(move |change| drop(tx.send(change))),
    );
    let events = telemetry.events();
    let begun = Instant::now();
    while got.lock().unwrap().is_empty() {
        assert!(begun.elapsed() < Duration::from_secs(20), "nothing arrived");
        events.event("tick", &[]);
        thread::sleep(Duration::from_millis(50));
    }
    let wait = Duration::from_secs(5);
    for _ in 0..2 {
        assert_eq!(
            told.recv_timeout(wait).unwrap(),
            Delivery::Failing("http status: 403".to_owned())
        );
    }
    assert!(matches!(told.recv_timeout(wait).unwrap(), Delivery::Resumed(_)));
    drop(telemetry);
    assert!(told.try_recv().is_err(), "told again with nothing changed");
}

/// The app's callback runs on the thread that sends: one that panics is not called again, and the sends go on.
#[test]
fn an_observer_that_panics_does_not_end_the_sends() {
    let dir = folder("panics");
    let (url, got) = intake(&[403, 403]);
    let (tx, told) = mpsc::channel();
    let telemetry = Telemetry::start(
        config(&url, &dir, "panics")
            .interval(Duration::from_millis(100))
            .on_delivery(move |change| {
                drop(tx.send(change));
                panic!("the app's callback");
            }),
    );
    let events = telemetry.events();
    let begun = Instant::now();
    while got.lock().unwrap().is_empty() {
        assert!(begun.elapsed() < Duration::from_secs(10), "nothing arrived");
        events.event("tick", &[]);
        thread::sleep(Duration::from_millis(50));
    }
    drop(telemetry);
    assert_eq!(told.try_iter().count(), 1, "called again after it panicked");
}
