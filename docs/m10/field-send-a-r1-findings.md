# FIELD-SEND-A r1: merged review findings (Codex FAIL, Claude FAIL)

Both reviewers ran their repros against local stub intakes. The orchestrator checked each finding against the code.
The decisions per finding are in the fix brief (the SendMessage to the engineer). This file holds the evidence.

## Claude (tag cl)

C1. IMPORTANT, architectural, conservation. Drop counters are lost when the window log that carries them is
refused or evicted. `window.rs:478` `Windows::close` takes the counters (resetting them to 0) and writes them as
`dropped.*`; `window.rs:481-484` does the same for `unreadable`; `window.rs:438-439` advances `dropped_seen`. A
refused window log (`worker.rs:411`, `take_day` fails) adds only `volume += 1` and `volume_frames += frames`
(`worker.rs:412-417`). The same happens for a spool group larger than the spool (`spool.rs:154-156`) and for
`make_room` evictions (`spool.rs:188`). Repro shape:
- the stub intake answers the session log with 400, so `rejected = 1`;
- `<dir>/spool/volume` is seeded with today and 10,000 B left;
- window 0 has 41 frames and 40 pages (a log of about 32 KB);
- after 10.5 s, window 1 has 3 frames.

Observed:
`CAPPED window 2 frames 3 rejected 0 volume 2 volume_frames 82` (expected `rejected == 1`).

C2. IMPORTANT, minor. `dropped.volume_frames` double counts when the window log is refused: `worker.rs:414-415`
adds the window log's `frames` (the window total, `window.rs:444`) and each refused frames log's `frames` (a
subset, `window.rs:499-502`). Same run: 41 frames gave `volume_frames 82`. The unit test
`the_daily_cap_never_keeps_frames_without_their_window` gives its window log no `frames` field, so it misses this.
Codex flagged the same as PLAUSIBLE.

C-NIT. `.jsonl.tmp` files left by a crash are never listed, counted or removed (see X4). A group that
straddles a batch boundary is resent whole (see X2). `exits_mid_send` and the retry tests check `any`, not that a
log arrived once.

C-OUT. App events and incidents (`Kind::Other`) are not under the daily cap (`worker.rs:411`).

## Codex (tag cdx): 7 public repro tests, all failed (`cargo test -p gui-telemetry --test repro_cdx`, exit 101)

X1. Shutdown hangs with a full input queue (architectural). Input callbacks fill all 1,024 queue slots without
waking the feed (`lib.rs:366`). `Drop` blocks enqueuing `Stop` before it calls `wake()` (`lib.rs:409`), and the
worker parks on the feed before reading the queue (`worker.rs:243`). Observed: `left: Err(Timeout) right: Ok(())`.

X2. A partial retry resends acknowledged logs (architectural). Acks live in a per-send `left` array
(`worker.rs:449`), but the spool keeps the whole group until its last batch (`worker.rs:487`). With responses
202, 500, 202, 202, 8 of 10 events arrived twice: `[2,2,2,2,2,2,2,2,1,1]`.

X3. A non-2xx response deletes the only spooled copy (systemic). `post()` (`worker.rs:526`) treats ureq `Ok` as an
ack, and ureq returns `Ok` for 304. `flush()` deletes the log (`worker.rs:497`). Observed: 0 sessions accepted
after a 304, expected 1.

X4. Interrupted writes escape the spool cap (systemic). `.jsonl.tmp` (`spool.rs:157`) is never counted
(`spool.rs:175`, filter at `spool.rs:203`). Two 30 MiB `.tmp` files left 62,914,560 B against a 52,428,800 B cap.

X5. Two workers overspend one install's daily cap (architectural). Each reads the ledger at start
(`spool.rs:82`), then admits against its own snapshot and overwrites the file (`spool.rs:109`, `worker.rs:409`).
Two sequential workers with 8,000 B left admitted 13,622 B.

X6. Name spills bypass the active-minute budget (systemic). Window close emits every names spill before it works
out the frame budget (`window.rs:458`, first-frame exception `window.rs:565`). A window with 150 page names of
about 1 KB each sent 156,538 B against its 85,333 B share.

X7. Name spills collide in the investigator (systemic). Spills in one window carry the same empty frames blob
(`window.rs:462`, `:495`). `tools/field_profile.py:448` `event_key` hashes the blob but not the names delta, so
`fresh()` (`:609`, `:643`) drops the later spills. Recovered 94 of 150 names.

X8. A protected field can put a log over the intake limit (systemic). `Config`'s service string is unbounded;
decoration makes `service` protected (`worker.rs:90`, `encode.rs:215`), so `hard_stop()` (`encode.rs:245`) runs
out of removable attributes and returns a log that is still too big. Spool and batch accept it (`worker.rs:395`,
`:130`). A 1,000,000 B service gave a 1,000,227 B session log.

### Codex's full repro file (crates/gui-telemetry/tests/repro_cdx.rs, deleted after the run)

The full code is in the Codex reviewer's final message (paseo agent db4f9a3f-005b-4ebd-81de-ee0397a77738,
`get_agent_activity` limit 1). The tests are:
- `a_batch_prefix_is_not_accepted_twice` (X2)
- `protected_fields_still_obey_the_log_limit` (X8)
- `a_non_2xx_does_not_acknowledge_a_log` (X3)
- `abandoned_spool_writes_count_towards_the_disk_cap` (X4)
- `live_workers_share_one_daily_cap` (X5)
- `names_fit_the_window_and_survive_ingestion` (X6, X7)
- `stop_wakes_a_feed_even_when_inputs_fill_the_queue` (X1)

The code, verbatim:

```rust
use gui::observe::InputObserver;
use gui::prelude::*;
use gui::window::Input;
use gui_telemetry::{Config, State, Telemetry};
use serde_json::Value;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("cdx-{name}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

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
                    store.lock().unwrap().extend(serde_json::from_slice::<Vec<Value>>(&json).unwrap());
                }
                status
            } else {
                202
            };
            write!(r.get_mut(), "HTTP/1.1 {status} Result\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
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

#[test]
fn a_batch_prefix_is_not_accepted_twice() {
    let dir = folder("retry");
    let offline = Telemetry::start(config("http://127.0.0.1:1", &dir, "review"));
    assert_eq!(offline.state(), State::Active);
    let payload = "x".repeat(600_000);
    for id in 0..10 {
        offline.event("retry", &[("id", &id.to_string()), ("payload", &payload)]);
    }
    drop(offline);
    let (url, got) = intake(&[202, 500]);
    drop(Telemetry::start(config(&url, &dir, "review")));
    let mut counts = [0; 10];
    for log in got.lock().unwrap().iter().filter(|l| l["kind"] == "event") {
        let id: usize = log["app.id"].as_str().unwrap().parse().unwrap();
        counts[id] += 1;
    }
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(counts, [1; 10], "accepted copies by app event ID");
}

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

#[test]
fn a_non_2xx_does_not_acknowledge_a_log() {
    let dir = folder("status");
    let (url, got) = intake(&[304]);
    drop(Telemetry::start(config(&url, &dir, "review")));
    let accepted = got.lock().unwrap().len();
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(accepted, 1, "session should retry on stop and reach the 202 response");
}

#[test]
fn abandoned_spool_writes_count_towards_the_disk_cap() {
    let dir = folder("crash");
    let spool = dir.join("spool");
    fs::create_dir(&spool).unwrap();
    for tag in ["aaaaaaaa", "bbbbbbbb"] {
        let path = spool.join(format!("1765324800000-{tag}-000002-o32.jsonl.tmp"));
        fs::File::create(path).unwrap().set_len(30 * 1024 * 1024).unwrap();
    }
    let (url, _) = intake(&[]);
    drop(Telemetry::start(config(&url, &dir, "review")));
    let bytes: u64 = fs::read_dir(spool).unwrap()
        .map(|e| e.unwrap().metadata().unwrap().len()).sum();
    fs::remove_dir_all(dir).unwrap();
    assert!(bytes <= 50 * 1024 * 1024, "restart left {bytes} bytes in the spool");
}

fn frame() {
    let mut s = gui::Scenario::measuring(|| gui::text("hello"), 100, 100, 1.0).unwrap();
    s.settle().unwrap();
}

#[test]
fn live_workers_share_one_daily_cap() {
    let dir = folder("daily");
    fs::create_dir(dir.join("spool")).unwrap();
    let day = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() / 86_400;
    fs::write(dir.join("spool/volume"), format!("{day} {}\n", 131_072_000 - 8_000)).unwrap();
    let (url, got) = intake(&[]);
    let first = Telemetry::start(config(&url, &dir, "review"));
    let second = Telemetry::start(config(&url, &dir, "review"));
    for t in [first, second] {
        thread::spawn(move || {
            t.attach(gui::RunOptions::default()).profile.unwrap().attach();
            gui::profile::page(Box::leak("p".repeat(2400).into_boxed_str()));
            frame();
            drop(t);
        }).join().unwrap();
    }
    let bytes: usize = got.lock().unwrap().iter()
        .filter(|l| l["kind"] == "window" || l["kind"] == "frames")
        .map(|l| serde_json::to_vec(l).unwrap().len()).sum();
    fs::remove_dir_all(dir).unwrap();
    assert!(bytes <= 8_000, "two workers admitted {bytes} bytes with 8000 bytes left for this install");
}

#[test]
fn names_fit_the_window_and_survive_ingestion() {
    let dir = folder("names");
    let (url, got) = intake(&[]);
    let telemetry = Telemetry::start(config(&url, &dir, "review"));
    let options = telemetry.attach(gui::RunOptions::default());
    options.profile.unwrap().attach();
    for id in 0..150 {
        let page = Box::leak(format!("page-{id}-{}", "x".repeat(1000)).into_boxed_str());
        gui::profile::page(page);
    }
    frame();
    drop(telemetry);
    gui::profile::pool().0.attach();
    gui::profile::page_clear();
    let got = got.lock().unwrap();
    let windows: Vec<_> = got.iter().filter(|l| l["kind"] == "window" || l["kind"] == "frames").collect();
    let bytes: usize = windows.iter().map(|l| serde_json::to_vec(l).unwrap().len()).sum();
    let mut child = std::process::Command::new("python3")
        .args(["-B", "-c", "import json, sys; from field_profile import Store; s=Store(); [s.add(x) for x in json.load(sys.stdin)]; r=s.ordered()[0]; r.finish(); print(sum(n.startswith('page-') for n in r.names.pages.values()))"])
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools"))
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    serde_json::to_writer(child.stdin.take().unwrap(), &*got).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let read: usize = String::from_utf8(out.stdout).unwrap().trim().parse().unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert!(bytes <= 512_000 / 6 && read == 150,
        "sent {bytes} window bytes (limit {}) and investigator decoded {read}/150 page names", 512_000 / 6);
}

#[test]
fn stop_wakes_a_feed_even_when_inputs_fill_the_queue() {
    let dir = folder("stop");
    let (url, got) = intake(&[]);
    let (seen_tx, seen_rx) = mpsc::channel();
    let mut window = gui::offscreen(
        || || gui::div().width(100.).height(100.).child(gui::text("hello")).into_element(),
        gui::RunOptions::default().on_input(Some(InputObserver::new(move |seen| {
            let _ = seen_tx.send(seen);
        }))),
        (100, 100), 1.0, Duration::from_millis(16),
    ).unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    while window.presented().frame == 0 {
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(10));
    }
    window.input(Input::MouseDown { x: 5.0, y: 5.0 });
    window.input(Input::MouseUp { x: 5.0, y: 5.0 });
    let seen = seen_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    drop(window);
    let telemetry = Telemetry::start(config(&url, &dir, "review").rum_application("local-rum").record_input(true).interval(Duration::from_millis(20)));
    let options = telemetry.attach(gui::RunOptions::default());
    let sink = options.profile.unwrap();
    let input = options.on_input.unwrap();
    telemetry.event("feed-ready", &[]);
    let until = Instant::now() + Duration::from_secs(5);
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
    assert_eq!(result, Ok(()), "stop while the input queue is full and the feed stays open");
}
```
