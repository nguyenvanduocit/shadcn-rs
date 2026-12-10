//! What reaches the intake (ADR-0051 §7, FIELD-SEND-A), through a local stub that answers like Datadog's logs intake
//! and decodes every body with the shapes of `tools/fixtures/field/README.md`: deflated bodies, batches, the hard stop,
//! the spool across restarts, late answers and an app that exits mid-send. The end-to-end check runs a gui scenario
//! with profiling on through the worker into the stub and hands what arrived to `tools/field.py`.

#![expect(clippy::unwrap_used, reason = "a failed step is a failed test")]

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use gui::prelude::*;
use gui::{Element, Scenario, Signal, div, once, text};
use gui_telemetry::{Config, State, Telemetry};
use serde_json::Value;
mod support;
use support::spooled;

const APP: gui::field::App = gui::field::App::new("send-a-check", "1.0.0");
/// The intake's hard stop per log (D304): past about 1 MiB it drops attributes behind a 202.
const HARD_STOP: usize = 1_000_000;
/// A request's most uncompressed JSON and logs (D304).
const BATCH_BYTES: usize = 5_000_000;
const BATCH_LOGS: usize = 1000;

/// One request the stub got: its request line, headers, body (inflated when it came deflated), bytes on the wire and
/// the status it answered.
#[derive(Clone, Debug)]
struct Got {
    line: String,
    headers: String,
    body: Vec<u8>,
    wire: usize,
    status: u16,
}

impl Got {
    fn is_logs(&self) -> bool {
        self.line.starts_with("POST /api/v2/logs")
    }

    fn accepted(&self) -> bool {
        (200..300).contains(&self.status)
    }

    fn logs(&self) -> Vec<Value> {
        serde_json::from_slice::<Vec<Value>>(&self.body).unwrap()
    }
}

/// A local intake: answers each logs request with the next scripted status (202 once the script is spent), every
/// other request with 202, or never, when it hangs.
struct Intake {
    url: String,
    got: Arc<Mutex<Vec<Got>>>,
}

impl Intake {
    fn start(statuses: &[u16]) -> Self {
        Self::serve(statuses, false, Duration::ZERO)
    }

    /// Takes each request and never answers it.
    fn hanging() -> Self {
        Self::serve(&[], true, Duration::ZERO)
    }

    fn serve(statuses: &[u16], hang: bool, delay: Duration) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/api/v2", listener.local_addr().unwrap());
        let got = Arc::new(Mutex::new(Vec::new()));
        let script = Arc::new(Mutex::new(statuses.iter().copied().collect::<VecDeque<u16>>()));
        let sink = Arc::clone(&got);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let (sink, script) = (Arc::clone(&sink), Arc::clone(&script));
                std::thread::spawn(move || answer(stream, &sink, &script, hang, delay));
            }
        });
        Self { url, got }
    }

    fn requests(&self) -> Vec<Got> {
        self.got.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Every log of every accepted logs request, in arrival order.
    fn logs(&self) -> Vec<Value> {
        self.requests()
            .iter()
            .filter(|g| g.is_logs() && g.accepted())
            .flat_map(Got::logs)
            .collect()
    }

    fn wait_for(&self, what: &str, done: impl Fn(&[Got]) -> bool) {
        let until = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
        while !done(&self.requests()) {
            assert!(Instant::now() < until, "waited for {what}: {:#?}", self.requests());
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn answer(stream: TcpStream, sink: &Mutex<Vec<Got>>, script: &Mutex<VecDeque<u16>>, hang: bool, delay: Duration) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }
    let (mut headers, mut length, mut deflated) = (String::new(), 0usize, false);
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
            break;
        }
        let lower = header.to_ascii_lowercase();
        if let Some(n) = lower.strip_prefix("content-length:") {
            length = n.trim().parse().unwrap();
        }
        if lower.starts_with("content-encoding:") && lower.contains("deflate") {
            deflated = true;
        }
        headers.push_str(&header);
    }
    let mut wire = vec![0; length];
    if reader.read_exact(&mut wire).is_err() {
        return;
    }
    let body = if deflated {
        miniz_oxide::inflate::decompress_to_vec_zlib(&wire).unwrap()
    } else {
        wire.clone()
    };
    let status = if hang {
        0
    } else if line.starts_with("POST /api/v2/logs") {
        script
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
            .unwrap_or(202)
    } else {
        202
    };
    sink.lock().unwrap_or_else(PoisonError::into_inner).push(Got {
        line,
        headers,
        body,
        wire: length,
        status,
    });
    if hang {
        std::thread::sleep(Duration::from_secs(120));
        return;
    }
    std::thread::sleep(delay);
    let reply = format!("HTTP/1.1 {status} Answer\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
    reader.get_mut().write_all(reply.as_bytes()).ok();
}

/// A fresh folder under this build's own temporary directory.
fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("intake-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn config(url: &str, directory: &Path) -> Config {
    Config::new(APP, directory)
        .client_token("pubtest")
        .rum_application("")
        .endpoint(url)
        .interval(Duration::from_millis(50))
        .enabled(true)
}

fn kind(log: &Value) -> &str {
    log.get("kind").and_then(Value::as_str).unwrap_or_default()
}

#[test]
fn carry_survives_interrupted_close() {
    const DIR: &str = "FIELD_CLOSE_CARRY_CHILD";
    if let Ok(dir) = std::env::var(DIR) {
        let telemetry = Telemetry::start(
            config(&std::env::var("FIELD_CLOSE_LOCAL").unwrap(), Path::new(&dir)).interval(Duration::from_secs(3600)),
        );
        std::io::stdin().read_exact(&mut [0]).unwrap();
        telemetry.event("closing marker", &[]);
        drop(telemetry);
        return;
    }
    let dir = folder("interrupted-close");
    std::fs::create_dir_all(dir.join("spool")).unwrap();
    let carry = dir.join("spool/carry");
    std::fs::write(&carry, "scroll_targets 7\n").unwrap();
    let held = Intake::hanging();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "carry_survives_interrupted_close"])
        .env(DIR, &dir)
        .env("FIELD_CLOSE_LOCAL", &held.url)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    held.wait_for("in-flight POST", |requests| !requests.is_empty());
    child.stdin.take().unwrap().write_all(b"x").unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !spooled(&dir).iter().any(|p| {
        std::fs::read_to_string(p)
            .unwrap_or_default()
            .contains("closing marker")
    }) {
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
    child.kill().unwrap();
    assert!(!child.wait().unwrap().success());
    let carried: u64 = std::fs::read_to_string(carry)
        .unwrap_or_default()
        .lines()
        .filter_map(|s| s.strip_prefix("scroll_targets "))
        .map(|s| s.parse::<u64>().unwrap())
        .sum();
    let staged: u64 = spooled(&dir)
        .iter()
        .map(|p| std::fs::read_to_string(p).unwrap())
        .flat_map(|s| {
            s.lines()
                .map(|l| {
                    serde_json::from_str::<Value>(l).unwrap()["dropped.scroll_targets"]
                        .as_u64()
                        .unwrap_or(0)
                })
                .collect::<Vec<_>>()
        })
        .sum();
    assert_eq!(carried + staged, 7);
}

#[test]
fn a_slow_intake_accepts_the_closing_group_once_after_restart() {
    let dir = folder("slow-close");
    let intake = Intake::serve(&[], false, Duration::from_millis(150));
    let cfg = config(&intake.url, &dir).interval(Duration::from_secs(3600));
    let first = Telemetry::start(cfg.clone());
    let session = first.session().to_owned();
    intake.wait_for("startup ACK applied", |got| !got.is_empty() && spooled(&dir).is_empty());
    first.event("final group", &[]);
    drop(first);
    let next = Telemetry::start(cfg);
    let restart = next.session().to_owned();
    intake.wait_for("both sessions drained", |got| {
        got.len() >= 3 && spooled(&dir).is_empty()
    });
    drop(next);
    let logs = intake.logs();
    for (id, kind_) in [(&session, "session"), (&session, "event"), (&restart, "session")] {
        assert_eq!(
            logs.iter()
                .filter(|l| l["session_id"] == id.as_str() && kind(l) == kind_)
                .count(),
            1,
            "{kind_}"
        );
    }
    assert_eq!(logs.len(), 3);
}

fn inflate_blob(text: &str) -> Vec<u8> {
    miniz_oxide::inflate::decompress_to_vec_zlib(&base64_decode(text)).unwrap()
}

fn base64_decode(text: &str) -> Vec<u8> {
    let digit = |c: u8| -> u32 {
        match c {
            b'A'..=b'Z' => u32::from(c.saturating_sub(b'A')),
            b'a'..=b'z' => u32::from(c.saturating_sub(b'a')).saturating_add(26),
            b'0'..=b'9' => u32::from(c.saturating_sub(b'0')).saturating_add(52),
            b'+' => 62,
            _ => 63,
        }
    };
    let mut out = Vec::new();
    let clean: Vec<u8> = text.bytes().filter(|c| *c != b'=').collect();
    for chunk in clean.chunks(4) {
        let mut word = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            word |= digit(*c)
                .checked_shl(18u32.saturating_sub(u32::try_from(i).unwrap().saturating_mul(6)))
                .unwrap();
        }
        let bytes = word.to_be_bytes();
        out.extend(bytes.iter().skip(1).take(chunk.len().saturating_sub(1)));
    }
    out
}

fn varint(bytes: &[u8], at: &mut usize) -> u64 {
    let mut value = 0u64;
    let mut shift = 0u32;
    loop {
        let b = *bytes.get(*at).unwrap();
        *at = at.saturating_add(1);
        value |= u64::from(b & 0x7F).checked_shl(shift).unwrap();
        if b & 0x80 == 0 {
            return value;
        }
        shift = shift.saturating_add(7);
    }
}

/// One row of the end-to-end app: a value that changes on refresh, a text that reads a tick and gives the same
/// string (waste), and a styled cell.
fn row(i: u32, value: Signal<u32>, tick: Signal<u32>) -> Element {
    once::component(move || {
        div()
            .height(20.0)
            .child(text(format!("r{i}")))
            .child(gui::text_bound(move || format!("{}", value.get())))
            .child(gui::text_bound(move || {
                tick.get();
                "same".to_owned()
            }))
    })
    .named("Row")
    .key(u64::from(i))
    .into_element()
}

fn app() -> Element {
    once::component(|| {
        let tick = Signal::labeled("tick", 0_u32);
        let values: Vec<Signal<u32>> = (0..12).map(|_| Signal::labeled("row value", 0)).collect();
        let rows = values.clone();
        div()
            .width(400.0)
            .child(
                div()
                    .width(80.0)
                    .height(24.0)
                    .child(text("refresh"))
                    .on_click(move |_| {
                        for v in &rows {
                            v.update(|n| *n = n.saturating_add(1));
                        }
                        tick.update(|t| *t = t.saturating_add(1));
                    }),
            )
            .children(
                values
                    .iter()
                    .enumerate()
                    .map(move |(i, v)| row(u32::try_from(i).unwrap_or(0), *v, tick)),
            )
    })
    .named("Dashboard")
    .into_element()
}

/// FIELD-SEND-A end to end: a scenario with profiling on, through the worker into the stub; what arrived decodes
/// with the fixtures README's shapes, is written to `field-cache/` as a logs intake body, and the investigator
/// (`tools/field.py sessions`, `explain`, `rank`) reads it with no data problem.
#[test]
fn the_investigator_reads_what_the_sender_sent() {
    let intake = Intake::start(&[]);
    let dir = folder("e2e");
    let telemetry = Telemetry::start(config(&intake.url, &dir));
    assert_eq!(telemetry.state(), State::Active);
    let options = telemetry.attach(gui::RunOptions::default());
    let sink = options.profile.clone().expect("attach hands the window a profile sink");
    // The scenario draws on this thread: its frames go to telemetry's pool.
    sink.attach();
    let mut s = Scenario::measuring(app, 400, 400, 1.0).unwrap();
    s.act("Home", || gui::profile::page("Home"));
    s.settle().unwrap();
    let (x, y) = s.locate("refresh").unwrap();
    for i in 0..30 {
        if i == 15 {
            s.act("Data", || gui::profile::page("Data"));
        }
        s.click(x, y);
        s.frame("refresh").unwrap();
    }
    for _ in 0..5 {
        s.frame("idle").unwrap();
    }
    // A pool attached anew drops this one's UI side: the feed closes and the last window goes out.
    gui::profile::pool().0.attach();
    gui::profile::page_clear();
    drop(s);
    drop(options);
    let session = telemetry.session().to_owned();
    intake.wait_for("closing frames acknowledged", |got| {
        got.iter()
            .filter(|g| g.is_logs())
            .flat_map(Got::logs)
            .any(|l| kind(&l) == "frames")
            && spooled(&dir).is_empty()
    });
    drop(telemetry);

    let requests = intake.requests();
    let logs_requests: Vec<&Got> = requests.iter().filter(|g| g.is_logs()).collect();
    assert!(!logs_requests.is_empty(), "{requests:#?}");
    for got in &logs_requests {
        assert!(
            got.headers.to_ascii_lowercase().contains("content-encoding: deflate"),
            "a logs body goes deflated: {}",
            got.headers
        );
        assert!(got.wire < got.body.len(), "deflate shrinks the body");
    }
    let logs = intake.logs();
    for log in &logs {
        for key in [
            "ddsource",
            "service",
            "version",
            "commit",
            "session_id",
            "ddtags",
            "date",
            "message",
            "status",
            "kind",
        ] {
            assert!(log.get(key).is_some(), "{key} missing in {log}");
        }
        assert_eq!(log["session_id"], Value::from(session.clone()));
    }
    let sessions: Vec<&Value> = logs.iter().filter(|l| kind(l) == "session").collect();
    assert_eq!(sessions.len(), 1, "{logs:#?}");
    let start = sessions[0];
    for key in [
        "mono0_epoch_ms",
        "os",
        "arch",
        "cpus",
        "displays",
        "telemetry_version",
        "gui",
    ] {
        assert!(start.get(key).is_some(), "session lacks {key}: {start}");
    }
    // D312: '<gui version> <commit or ->'.
    let gui_field = start["gui"].as_str().unwrap();
    assert_eq!(gui_field.split(' ').next(), Some(gui::VERSION), "{gui_field}");
    assert_eq!(gui_field.split(' ').count(), 2, "{gui_field}");
    let windows: Vec<&Value> = logs.iter().filter(|l| kind(l) == "window").collect();
    assert!(!windows.is_empty(), "no window log: {logs:#?}");
    let mut frames_total = 0u64;
    let mut pages = std::collections::BTreeSet::new();
    let mut sites = 0usize;
    for w in &windows {
        let index = w["window_index"].as_u64().expect("window_index is a JSON integer");
        assert_eq!(w["t0_ns"].as_u64(), Some(index.saturating_mul(10_000_000_000)));
        assert!(
            w["dur_ns"].as_u64().is_some_and(|d| d > 0 && d <= 10_000_000_000),
            "{w}"
        );
        frames_total = frames_total.saturating_add(w["frames"].as_u64().unwrap());
        assert!(w["frames_dropped"].as_u64().is_some());
        let profile = inflate_blob(w["profile"].as_str().unwrap());
        let mut at = 0;
        assert_eq!(varint(&profile, &mut at), 1, "profile version");
        assert_eq!(varint(&profile, &mut at), w["profile_folded"].as_u64().unwrap());
        let stacks = varint(&profile, &mut at);
        for _ in 0..stacks.saturating_mul(9) {
            varint(&profile, &mut at);
        }
        assert_eq!(at, profile.len(), "the profile blob is read to its end");
        let names = &w["names"];
        for table in ["sites", "names", "pages"] {
            assert!(names[table].is_array(), "names.{table}: {names}");
        }
        sites = sites.saturating_add(names["sites"].as_array().unwrap().len());
        for (name, page) in w["pages"].as_object().unwrap() {
            pages.insert(name.clone());
            assert!(page["frames"].as_u64().is_some_and(|n| n > 0), "{page}");
            for field in ["ui", "build", "layout", "render", "gpu", "shown"] {
                let spread = &page["phases_us"][field];
                for q in ["p50", "p95", "max"] {
                    assert!(spread[q].is_u64(), "{name}.{field}.{q}: {page}");
                }
            }
            assert!(page["jank"].is_object() && page["missed_vblanks"].is_u64() && page["waste"]["ops"].is_u64());
        }
        eprintln!(
            "window {index}: {} frames, {} bytes, profile {} chars",
            w["frames"],
            serde_json::to_vec(w).unwrap().len(),
            w["profile"].as_str().unwrap().len()
        );
    }
    assert!(frames_total >= 35, "every frame drawn is counted: {frames_total}");
    assert!(
        pages.contains("Home") && pages.contains("Data"),
        "pages keyed by name: {pages:?}"
    );
    assert!(sites > 0, "the names delta carries the sites");
    let frames_logs: Vec<&Value> = logs.iter().filter(|l| kind(l) == "frames").collect();
    assert!(!frames_logs.is_empty(), "no frames log: {logs:#?}");
    let mut records = 0u64;
    for f in &frames_logs {
        let blob = inflate_blob(f["blob"].as_str().unwrap());
        assert_eq!(blob[0], 2, "frames blob version");
        let mut at = 1;
        let n = varint(&blob, &mut at);
        assert_eq!(Some(n), f["frames"].as_u64());
        for _ in 0..n {
            assert_eq!(blob[at], 1, "frame record version");
            let entries = usize::from(u16::from_le_bytes([blob[at + 386], blob[at + 387]]));
            at = at
                .saturating_add(384)
                .saturating_add(8)
                .saturating_add(entries.saturating_mul(28));
        }
        at += 2; // present window id
        let presents = varint(&blob, &mut at);
        for _ in 0..presents {
            assert_eq!(blob[at], 2, "present record version");
            at += 64;
            let members = usize::try_from(varint(&blob, &mut at)).unwrap();
            at += members * 12;
        }
        assert_eq!(at, blob.len(), "the frames blob is read to its end");
        records = records.saturating_add(n);
        eprintln!(
            "frames log: {n} records, {} bytes",
            serde_json::to_vec(f).unwrap().len()
        );
    }
    assert!(records >= 1, "the baseline frame of each second at least");
    assert!(spooled(&dir).is_empty(), "every accepted log left the spool");

    // What arrived, as the logs intake body the investigator reads (fixtures README: `a-logs.json`'s shape).
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cache = dir.join("field-cache");
    std::fs::create_dir_all(&cache).unwrap();
    for old in std::fs::read_dir(&cache).unwrap().flatten() {
        std::fs::remove_file(old.path()).ok();
    }
    std::fs::write(
        cache.join(format!("{session}-logs.json")),
        serde_json::to_vec(&Value::Array(logs)).unwrap(),
    )
    .unwrap();
    let field = |args: &[&str]| {
        let out = Command::new("python3")
            .arg(root.join("tools/field.py"))
            .args(args)
            .arg("--data")
            .arg(&cache)
            .current_dir(&root)
            .output()
            .expect("python3 runs tools/field.py");
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        eprintln!(
            "$ field.py {}\n{text}{}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "field.py {args:?} failed");
        text
    };
    let listed: Value = serde_json::from_str(&field(&["sessions", "--json"])).unwrap();
    let row = listed
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["session"] == session.as_str())
        .expect("the investigator lists the session");
    assert_eq!(
        row["problems"],
        Value::Array(Vec::new()),
        "decoded with no data problem: {row}"
    );
    assert!(row["frames"].as_u64().is_some_and(|n| n >= 35), "{row}");
    let explained = field(&["explain", &session]);
    assert!(!explained.contains("DATA PROBLEM"), "{explained}");
    let ranked = field(&["rank", "--by", "count"]);
    assert!(ranked.contains("Row"), "the rows' work is ranked: {ranked}");
}

/// D311: one worker serves the pool, the app's events and the stop. An app event while the window idles wakes it,
/// counted (it stays visible in the wakes); a stop while the window still draws drains the pool once more and sends
/// the open window, with no grace waited out for a collector.
#[test]
fn a_stop_while_the_window_draws_sends_its_open_window() {
    let intake = Intake::start(&[]);
    let dir = folder("stop-open");
    let telemetry = Telemetry::start(config(&intake.url, &dir));
    let session = telemetry.session().to_owned();
    let options = telemetry.attach(gui::RunOptions::default());
    options.profile.clone().unwrap().attach();
    let mut s = Scenario::measuring(app, 400, 400, 1.0).unwrap();
    s.settle().unwrap();
    let (x, y) = s.locate("refresh").unwrap();
    for _ in 0..3 {
        s.click(x, y);
        s.frame("refresh").unwrap();
    }
    std::thread::sleep(Duration::from_millis(500));
    let idle = telemetry.wakes();
    telemetry.event("while idle", &[]);
    let until = Instant::now().checked_add(Duration::from_secs(5)).unwrap();
    while telemetry.wakes() == idle && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        telemetry.wakes() > idle,
        "the event woke the worker waiting on the pool"
    );
    // The scenario still holds the pool's UI side: only the stop closes the window.
    drop(telemetry);
    support::replay(config(&intake.url, &dir));
    let logs = intake.logs();
    let window = logs
        .iter()
        .find(|l| kind(l) == "window" && l["session_id"] == session.as_str())
        .unwrap_or_else(|| panic!("the open window was sent at the stop: {logs:#?}"));
    assert!(window["frames"].as_u64().unwrap() >= 3, "{window:#?}");
    assert!(logs.iter().any(|l| kind(l) == "event"), "{logs:#?}");
    gui::profile::pool().0.attach();
    drop(s);
    drop(options);
}

/// A window drawing a few frames, then idle, with telemetry's pool attached: the scenario keeps the pool's UI side.
fn idle_window(telemetry: &Telemetry) -> (Scenario, gui::RunOptions) {
    let options = telemetry.attach(gui::RunOptions::default());
    options.profile.clone().unwrap().attach();
    let mut s = Scenario::measuring(app, 400, 400, 1.0).unwrap();
    s.settle().unwrap();
    let (x, y) = s.locate("refresh").unwrap();
    for _ in 0..3 {
        s.click(x, y);
        s.frame("refresh").unwrap();
    }
    std::thread::sleep(Duration::from_millis(500));
    (s, options)
}

#[test]
fn close_does_not_wait_for_a_network_ack() {
    let held = Intake::hanging();
    let dir = folder("held-close");
    let telemetry = Telemetry::start(config(&held.url, &dir).rum_application("close-test"));
    let session = telemetry.session().to_owned();
    held.wait_for("first POST", |got| !got.is_empty());
    let (scenario, options) = idle_window(&telemetry);
    telemetry.event("last app event", &[]);
    let start = Instant::now();
    drop(telemetry);
    assert!(
        start.elapsed() < Duration::from_millis(200),
        "close took {:?}",
        start.elapsed()
    );
    assert!(held.requests().iter().all(|g| !g.accepted()));
    drop((scenario, options));
    let online = Intake::start(&[]);
    support::replay(config(&online.url, &dir).rum_application("close-test"));
    let logs = online.logs();
    for expected in ["session", "window", "event"] {
        assert_eq!(
            logs.iter()
                .filter(|l| kind(l) == expected && l["session_id"] == session)
                .count(),
            1,
            "{expected}"
        );
    }
    let views: Vec<Value> = online
        .requests()
        .iter()
        .filter(|g| !g.is_logs() && g.accepted())
        .flat_map(|g| {
            serde_json::Deserializer::from_slice(&g.body)
                .into_iter::<Value>()
                .map(Result::unwrap)
        })
        .filter(|e| e["session"]["id"] == session && e["type"] == "view" && e["view"]["is_active"] == false)
        .collect();
    assert_eq!(views.len(), 1);
}

#[test]
fn a_held_post_leaves_the_frame_pool_draining() {
    let held = Intake::hanging();
    let dir = folder("held-frames");
    let telemetry = Telemetry::start(config(&held.url, &dir));
    held.wait_for("first POST", |got| !got.is_empty());
    let (mut scenario, options) = idle_window(&telemetry);
    let (x, y) = scenario.locate("refresh").unwrap();
    for _ in 0..96 {
        scenario.click(x, y);
        scenario.frame("refresh").unwrap();
        std::thread::sleep(Duration::from_millis(12));
    }
    assert!(telemetry.wakes() > 0, "the owner never drained during the held POST");
    drop(telemetry);
    drop((scenario, options));
    let online = Intake::start(&[]);
    support::replay(config(&online.url, &dir));
    let logs = online.logs();
    let windows: Vec<_> = logs.iter().filter(|l| kind(l) == "window").collect();
    assert!(windows.iter().map(|l| l["frames"].as_u64().unwrap()).sum::<u64>() >= 96);
    assert!(windows.iter().all(|l| l["frames_dropped"] == 0));
}

/// D313: an app event while the window idles goes out within the interval, though no frame wakes the worker: it
/// waits on the pool for at most what is left of the interval while it holds the event.
#[test]
fn an_event_while_the_window_idles_goes_out_within_the_interval() {
    let intake = Intake::start(&[]);
    let dir = folder("idle-event");
    let telemetry = Telemetry::start(config(&intake.url, &dir));
    let (s, options) = idle_window(&telemetry);
    let sent = Instant::now();
    telemetry.event("while idle", &[]);
    intake.wait_for("the event, with no frame drawn", |got| {
        got.iter()
            .filter(|g| g.is_logs())
            .flat_map(Got::logs)
            .any(|l| kind(&l) == "event")
    });
    // The interval is 50 ms: well within a second, scheduling included.
    assert!(sent.elapsed() < Duration::from_secs(1), "{:?}", sent.elapsed());
    gui::profile::pool().0.attach();
    drop(s);
    drop(options);
    drop(telemetry);
}

/// D313: a stop ends the worker's timed wait on the pool at once, not after what is left of the interval.
#[test]
fn a_stop_ends_a_pending_timed_wait_at_once() {
    let intake = Intake::start(&[]);
    let dir = folder("stop-timed");
    let telemetry = Telemetry::start(config(&intake.url, &dir).interval(Duration::from_secs(60)));
    let (s, options) = idle_window(&telemetry);
    let idle = telemetry.wakes();
    telemetry.event("pending", &[]);
    let until = Instant::now().checked_add(Duration::from_secs(5)).unwrap();
    while telemetry.wakes() == idle && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    // The worker now waits on the pool for up to 60 s, the event held.
    std::thread::sleep(Duration::from_millis(100));
    let stopping = Instant::now();
    drop(telemetry);
    let took = stopping.elapsed();
    support::replay(config(&intake.url, &dir));
    assert!(
        took < Duration::from_secs(10),
        "the stop waited out the interval: {took:?}"
    );
    assert!(
        intake.logs().iter().any(|l| kind(l) == "event"),
        "the held event went at the stop"
    );
    gui::profile::pool().0.attach();
    drop(s);
    drop(options);
}

/// D300: while the app is idle no telemetry thread wakes: steady frames with no cause do not wake the worker, and
/// nothing runs on a timer.
#[test]
fn no_wakeups_while_idle() {
    let intake = Intake::start(&[]);
    let dir = folder("idle");
    let telemetry = Telemetry::start(config(&intake.url, &dir));
    let options = telemetry.attach(gui::RunOptions::default());
    options.profile.clone().unwrap().attach();
    let mut s = Scenario::measuring(app, 400, 400, 1.0).unwrap();
    s.settle().unwrap();
    let (x, y) = s.locate("refresh").unwrap();
    for _ in 0..5 {
        s.click(x, y);
        s.frame("refresh").unwrap();
    }
    // What the start and the clicks woke settles.
    std::thread::sleep(Duration::from_millis(800));
    let active = telemetry.wakes();
    assert!(active > 0, "the clicks woke the collector");
    for _ in 0..20 {
        s.frame("idle").unwrap();
    }
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(telemetry.wakes(), active, "an idle app wakes no telemetry thread");
    gui::profile::pool().0.attach();
    drop(s);
    drop(options);
    drop(telemetry);
}

/// D304: past about 1 MiB the intake drops a log's attributes behind a 202, so no log leaves at or over 1,000,000
/// bytes of JSON: the largest attribute is cut, never a key, and the cut is counted on the log.
#[test]
fn a_log_never_passes_the_hard_stop() {
    let intake = Intake::start(&[]);
    let dir = folder("hard-stop");
    let telemetry = Telemetry::start(config(&intake.url, &dir));
    let huge = "x".repeat(2_000_000);
    telemetry.event("huge", &[("payload", &huge), ("small", "kept")]);
    drop(telemetry);
    support::replay(config(&intake.url, &dir));
    let logs = intake.logs();
    let event = logs
        .iter()
        .find(|l| kind(l) == "event")
        .unwrap_or_else(|| panic!("{logs:#?}"));
    let size = serde_json::to_vec(event).unwrap().len();
    assert!(size < HARD_STOP, "{size} bytes");
    assert_eq!(event["app.small"], Value::from("kept"));
    assert_eq!(event["message"], Value::from("huge"));
    assert!(event["session_id"].is_string() && event["service"] == "send-a-check");
    assert!(
        event["cut"].as_u64().is_some_and(|n| n > 1_000_000),
        "the cut is counted: {}",
        event["cut"]
    );
}

/// D304: a request holds at most 5 MB of uncompressed JSON and 1,000 logs. A spool filled offline (150 logs of
/// 48 KB, 1,100 small) goes out on the next run in requests within both limits, every log once.
#[test]
fn requests_stay_under_five_megabytes_and_a_thousand_logs() {
    let dir = folder("batches");
    let offline = Telemetry::start(config("http://127.0.0.1:1", &dir));
    let big = "b".repeat(48 * 1024);
    for i in 0..1250u32 {
        let n = i.to_string();
        let payload = if i < 150 { big.as_str() } else { "s" };
        offline.event("batch", &[("n", &n), ("payload", payload)]);
        if i % 50 == 0 {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    drop(offline);
    assert!(!spooled(&dir).is_empty(), "the logs wait in the spool");
    let intake = Intake::start(&[]);
    let online = Telemetry::start(config(&intake.url, &dir));
    intake.wait_for("every batch log", |got| {
        got.iter()
            .filter(|g| g.is_logs())
            .flat_map(Got::logs)
            .filter(|l| kind(l) == "event")
            .count()
            >= 1250
    });
    drop(online);
    let requests: Vec<Got> = intake.requests().into_iter().filter(Got::is_logs).collect();
    for got in &requests {
        assert!(got.body.len() <= BATCH_BYTES, "a request of {} bytes", got.body.len());
        assert!(got.logs().len() <= BATCH_LOGS, "a request of {} logs", got.logs().len());
    }
    let mut seen: Vec<u32> = intake
        .logs()
        .iter()
        .filter(|l| kind(l) == "event")
        .map(|l| l["app.n"].as_str().unwrap().parse().unwrap())
        .collect();
    seen.sort_unstable();
    assert_eq!(seen, (0..1250).collect::<Vec<_>>(), "every log once");
    assert!(requests.len() >= 2, "{} requests", requests.len());
    assert!(
        requests.iter().any(|g| g.body.len() > BATCH_BYTES / 2),
        "the byte cap was what split the big logs"
    );
}

/// Spool first (ADR-0051 §7): what a run could not send is sent by the next one, and deleted once accepted.
#[test]
fn the_spool_survives_a_restart() {
    let dir = folder("restart");
    let first = Telemetry::start(config("http://127.0.0.1:1", &dir));
    let first_session = first.session().to_owned();
    first.event("before restart", &[("run", "first")]);
    drop(first);
    assert!(!spooled(&dir).is_empty(), "the first run's logs wait in the spool");
    let intake = Intake::start(&[]);
    let second = Telemetry::start(config(&intake.url, &dir));
    let second_session = second.session().to_owned();
    intake.wait_for("restart session and old groups acknowledged", |got| {
        got.iter()
            .filter(|g| g.is_logs())
            .flat_map(Got::logs)
            .any(|l| l["session_id"] == second_session)
            && spooled(&dir).is_empty()
    });
    drop(second);
    let logs = intake.logs();
    let of = |session: &str, kind_: &str| {
        logs.iter()
            .filter(|l| l["session_id"] == session && kind(l) == kind_)
            .count()
    };
    assert_eq!(of(&first_session, "session"), 1, "{logs:#?}");
    assert_eq!(of(&first_session, "event"), 1, "{logs:#?}");
    assert_eq!(of(&second_session, "session"), 1, "{logs:#?}");
    assert!(
        spooled(&dir).is_empty(),
        "accepted logs leave the spool: {:?}",
        spooled(&dir)
    );
}

/// Class: a late answer. The intake fails the first send (500); the logs stay spooled and go out with the next
/// send, accepted once.
#[test]
fn a_server_error_is_retried_until_the_intake_takes_it() {
    let intake = Intake::start(&[500]);
    let dir = folder("retry");
    let telemetry = Telemetry::start(config(&intake.url, &dir));
    let session = telemetry.session().to_owned();
    intake.wait_for("the refused first send", |got| got.iter().any(|g| g.is_logs()));
    telemetry.event("after the error", &[]);
    intake.wait_for("retry and event acknowledged", |got| {
        got.iter()
            .filter(|g| g.is_logs() && g.accepted())
            .flat_map(Got::logs)
            .any(|l| kind(&l) == "event")
            && spooled(&dir).is_empty()
    });
    drop(telemetry);
    let requests = intake.requests();
    assert!(requests.iter().any(|g| g.is_logs() && g.status == 500), "{requests:#?}");
    let logs = intake.logs();
    let starts = logs
        .iter()
        .filter(|l| kind(l) == "session" && l["session_id"] == session.as_str())
        .count();
    assert_eq!(starts, 1, "the refused session log is accepted once: {logs:#?}");
    let events = logs
        .iter()
        .filter(|l| kind(l) == "event" && l["session_id"] == session.as_str())
        .count();
    assert_eq!(events, 1, "the event is accepted once: {logs:#?}");
    assert!(spooled(&dir).is_empty(), "{:?}", spooled(&dir));
}

/// Class: disposal mid-flight. An app process that ends while its first send hangs loses nothing: its logs were
/// spooled before the send, and the next run sends them.
#[test]
fn an_app_that_exits_mid_send_sends_its_logs_next_run() {
    if let (Ok(url), Ok(directory)) = (
        std::env::var("GUI_TELEMETRY_TEST_CHILD_URL"),
        std::env::var("GUI_TELEMETRY_TEST_CHILD_DIR"),
    ) {
        // The app: its telemetry posts to an intake that never answers, until the process is killed.
        let telemetry = Telemetry::start(config(&url, Path::new(&directory)));
        println!("child session {}", telemetry.session());
        std::thread::sleep(Duration::from_secs(60));
        std::process::exit(0);
    }
    let hanging = Intake::hanging();
    let dir = folder("exit-mid-send");
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "an_app_that_exits_mid_send_sends_its_logs_next_run",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("GUI_TELEMETRY_TEST_CHILD_URL", &hanging.url)
        .env("GUI_TELEMETRY_TEST_CHILD_DIR", &dir)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let child_session = BufReader::new(child.stdout.take().unwrap())
        .lines()
        .map_while(Result::ok)
        // The harness may print the test's name on the same line first.
        .find_map(|l| l.split("child session ").nth(1).map(|s| s.trim().to_owned()))
        .expect("the child printed its session");
    hanging.wait_for("the child's send", |got| got.iter().any(Got::is_logs));
    child.kill().unwrap();
    child.wait().unwrap();
    let mid_send: Vec<Value> = hanging
        .requests()
        .iter()
        .filter(|g| g.is_logs())
        .flat_map(Got::logs)
        .collect();
    assert!(
        mid_send.iter().any(|l| l["session_id"] == child_session.as_str()),
        "the child was killed mid-send: {mid_send:#?}"
    );
    let intake = Intake::start(&[]);
    let next = Telemetry::start(config(&intake.url, &dir));
    intake.wait_for("replay acknowledged", |got| {
        got.iter()
            .filter(|g| g.is_logs())
            .flat_map(Got::logs)
            .any(|l| l["session_id"] == next.session())
            && spooled(&dir).is_empty()
    });
    drop(next);
    let logs = intake.logs();
    let starts = logs
        .iter()
        .filter(|l| kind(l) == "session" && l["session_id"] == child_session.as_str())
        .count();
    assert_eq!(
        starts, 1,
        "the killed run's session log is sent once, by the next run: {logs:#?}"
    );
    assert!(spooled(&dir).is_empty(), "{:?}", spooled(&dir));
}
