//! What reaches the intake (ADR-0051 §7, FIELD-SEND-A), through a local stub that answers like Datadog's logs intake
//! and decodes every body with the shapes of `tools/fixtures/field/README.md`: deflated bodies, batches, the hard stop,
//! the spool across restarts, late answers and an app that exits mid-send. The end-to-end check runs a gui scenario
//! with profiling on through the worker into the stub and hands what arrived to `tools/field.py`.

#![expect(clippy::unwrap_used, reason = "a failed step is a failed test")]

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use gui::prelude::*;
use gui::{Element, Scenario, Signal, div, once, text};
use gui_telemetry::{Config, Severity, State, Telemetry};
use serde_json::Value;
mod support;
use support::spooled;
#[path = "support/frames.rs"]
mod frame_wire;

const APP: gui::field::App = gui::field::App::new("send-a-check", "1.0.0");
/// The intake's hard stop per log (D304): past about 1 MiB it drops attributes behind a 202.
const HARD_STOP: usize = 1_000_000;
/// A request's most uncompressed JSON and logs (D304).
const BATCH_BYTES: usize = 5_000_000;
const BATCH_LOGS: usize = 1000;

#[path = "support/intake.rs"]
pub mod local;
use local::{Got, Intake};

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
fn field_delta_final_name_spills_fit_the_log_ceiling() {
    const LOG_CEILING: usize = 49_152;
    let dir = folder("final-name-spill");
    let server = Intake::start(&[]);
    let config = || {
        Config::new(gui::field::App::new("review", "1"), &dir)
            .client_token("local-test")
            .rum_application("")
            .endpoint(&server.url)
    };
    let telemetry = Telemetry::start(config());
    let options = telemetry.attach(gui::RunOptions::default());
    let mut scene = Scenario::measuring(|| text("hello"), 100, 100, 1.).unwrap();
    scene.act("pages", || {
        options.profile.unwrap().attach();
        for id in 0..600 {
            gui::profile::page(Box::leak(format!("page-{id}-{}", "x".repeat(1000)).into_boxed_str()));
        }
    });
    scene.settle().unwrap();
    drop(telemetry);
    support::replay(config());
    let logs = server.logs();
    let largest = logs
        .iter()
        .filter(|log| kind(log) == "frames" && log.get("names").is_some())
        .map(|log| serde_json::to_vec(log).unwrap().len())
        .max()
        .unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    println!("largest decorated names spill = {largest}, ceiling = {LOG_CEILING}");
    assert!(
        largest <= LOG_CEILING,
        "largest decorated names spill = {largest}, ceiling = {LOG_CEILING}"
    );
    let pages = logs
        .iter()
        .filter_map(|log| log.pointer("/names/pages")?.as_array())
        .flatten()
        .filter_map(|page| page.get(1)?.as_str())
        .filter(|name| name.starts_with("page-"))
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(pages.len(), 600, "the final spill logs carry every page name");
}

#[test]
fn field_send_c_close_during_batch() {
    let held = Intake::hanging();
    let mut maximum = Duration::ZERO;
    for round in 0..20 {
        let dir = folder(&format!("close-batch-{round}"));
        let spool = dir.join("spool");
        std::fs::create_dir_all(&spool).unwrap();
        for i in 0..3 {
            std::fs::write(spool.join(format!("0000000000001-feed-{i:06}-o1.jsonl")), "{}\n").unwrap();
        }
        let telemetry = Telemetry::start(config(&held.url, &dir));
        held.wait_for("held batch", |got| got.len() > round);
        assert_eq!(held.requests()[round].logs().len(), 4);
        let start = Instant::now();
        drop(telemetry);
        maximum = maximum.max(start.elapsed());
        assert_eq!(spooled(&dir).len(), 4, "round {round}");
        std::fs::remove_dir_all(dir).unwrap();
    }
    println!("20 held POST closes: max {maximum:?}");
    assert!(maximum <= Duration::from_millis(100), "{maximum:?}");
}

#[test]
fn field_send_c_suffix_survives_rewrite_failure_and_close() {
    let intake = Intake::start(&[202, 500]);
    let dir = folder("failed-suffix-rewrite");
    let spool = dir.join("spool");
    std::fs::create_dir_all(&spool).unwrap();
    let name = "0000000000001-feed-000001-o1001.jsonl";
    let body = "{}\n".repeat(1000) + "{\"id\":\"tail\"}\n";
    std::fs::write(spool.join(name), &body).unwrap();
    std::fs::create_dir(spool.join(format!("{name}.tmp"))).unwrap();
    let cfg = config(&intake.url, &dir).interval(Duration::from_secs(3600));
    let first = Telemetry::start(cfg.clone());
    intake.wait_for("500 on the suffix", |got| {
        got.iter()
            .any(|g| g.status == 500 && g.logs().iter().any(|log| log["id"] == "tail"))
    });
    drop(first);
    let original = std::fs::read_to_string(spool.join(name)).ok();
    let next = Telemetry::start(cfg);
    intake.wait_for("restart session", |got| {
        got.iter()
            .filter(|g| g.is_logs() && g.accepted())
            .flat_map(Got::logs)
            .any(|log| log["session_id"] == next.session())
    });
    drop(next);
    assert_eq!(intake.logs().iter().filter(|v| v["id"] == "tail").count(), 1);
    assert_eq!(original.as_ref(), Some(&body));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn carry_survives_interrupted_close() {
    const DIR: &str = "FIELD_CLOSE_CARRY_CHILD";
    if let Ok(dir) = std::env::var(DIR) {
        let telemetry = Telemetry::start(
            config(&std::env::var("FIELD_CLOSE_LOCAL").unwrap(), Path::new(&dir)).interval(Duration::from_secs(3600)),
        );
        std::io::stdin().read_exact(&mut [0]).unwrap();
        telemetry.events().event("closing marker", &[]);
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
    first.events().event("final group", &[]);
    drop(first);
    let next = Telemetry::start(cfg);
    let restart = next.session().to_owned();
    // The logs, not the requests: groups that wait together go in one.
    intake.wait_for("both sessions drained", |got| {
        got.iter()
            .filter(|g| g.is_logs() && g.accepted())
            .flat_map(Got::logs)
            .count()
            >= 3
            && spooled(&dir).is_empty()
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
    const ALPHABET: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz!#$%&()*+-;<=>?@^_`{|}~";
    let mut out = Vec::new();
    for chunk in text.as_bytes().chunks(5) {
        let word = (0..5).fold(0u64, |word, at| {
            let ch = chunk.get(at).copied().unwrap_or(b'~');
            let digit = ALPHABET.iter().position(|&c| c == ch).unwrap();
            word.saturating_mul(85).saturating_add(u64::try_from(digit).unwrap())
        });
        out.extend(
            u32::try_from(word)
                .unwrap()
                .to_be_bytes()
                .into_iter()
                .take(chunk.len().saturating_sub(1)),
        );
    }
    miniz_oxide::inflate::decompress_to_vec_zlib(&out).unwrap()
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
        assert!(got.wire.len() < got.body.len(), "deflate shrinks the body");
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
    assert_eq!(start["telemetry_version"].as_u64(), Some(4));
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
        // D392: `[id, parent, name, kind, code, at]`, kind and code as 16 hex digits.
        for row in names["sites"].as_array().unwrap() {
            let row = row.as_array().unwrap();
            assert_eq!(row.len(), 6, "{row:?}");
            for hex in [&row[3], &row[4]] {
                assert!(hex.as_str().is_some_and(|h| h.len() == 16), "{row:?}");
            }
            assert!(row[5].is_null() || row[5].is_string(), "{row:?}");
        }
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
    let texts: Vec<_> = frames_logs.iter().map(|log| log["blob"].as_str().unwrap()).collect();
    let decoded = frame_wire::decode_blobs(&texts).unwrap();
    for (f, blob) in frames_logs.iter().zip(decoded.as_array().unwrap()) {
        let frames = blob[0].as_array().unwrap();
        let n = u64::try_from(frames.len()).unwrap();
        assert_eq!(Some(n), f["frames"].as_u64());
        for row in frames {
            assert_eq!(frame_wire::read_hex::<1>(row.as_str().unwrap(), 0), [1]);
        }
        let presents = blob[1].as_array().unwrap();
        assert_eq!(
            u64::try_from(presents.len()).unwrap(),
            f["presents"].as_u64().unwrap_or(0)
        );
        for row in presents {
            assert_eq!(frame_wire::read_hex::<1>(row[0].as_str().unwrap(), 0), [2]);
        }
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
    telemetry.events().event("while idle", &[]);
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

/// A log of the app's own reaches the intake with its severity as `status` and each value's JSON type kept.
#[test]
fn a_log_keeps_its_severity_and_the_types_of_its_values() {
    let intake = Intake::start(&[]);
    let dir = folder("log");
    let telemetry = Telemetry::start(config(&intake.url, &dir));
    let values = serde_json::json!({"rows": 12, "ratio": 0.5, "cached": true, "source": "disk"});
    for severity in [Severity::Info, Severity::Warn, Severity::Error] {
        telemetry
            .events()
            .log(severity, format!("{severity:?}"), values.as_object().unwrap().clone());
    }
    drop(telemetry);
    support::replay(config(&intake.url, &dir));
    let logs = intake.logs();
    for (message, status) in [("Info", "info"), ("Warn", "warn"), ("Error", "error")] {
        let sent: Vec<_> = logs.iter().filter(|l| l["message"] == message).collect();
        let [log] = sent.as_slice() else {
            panic!("{message} is sent once: {logs:#?}");
        };
        assert_eq!(kind(log), "log");
        assert_eq!(log["status"], status);
        for (key, value) in values.as_object().unwrap() {
            assert_eq!(log[format!("app.{key}")], *value, "{key}");
        }
    }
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

/// Telemetry goes on when its window has gone, until it is dropped: what the app says of the run's end is kept.
#[test]
fn an_event_after_the_window_ended_reaches_the_spool() {
    let held = Intake::hanging();
    let dir = folder("after-window");
    let telemetry = Telemetry::start(config(&held.url, &dir));
    let (scenario, options) = idle_window(&telemetry);
    drop((scenario, options));
    telemetry.events().event("after the window", &[]);
    drop(telemetry);
    let spooled = std::fs::read_dir(dir.join("spool"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
        .any(|path| std::fs::read_to_string(path).unwrap().contains("after the window"));
    assert!(spooled);
}

#[test]
fn close_does_not_wait_for_a_network_ack() {
    let held = Intake::hanging();
    let dir = folder("held-close");
    let telemetry = Telemetry::start(config(&held.url, &dir).rum_application("close-test"));
    let session = telemetry.session().to_owned();
    held.wait_for("first POST", |got| !got.is_empty());
    let (scenario, options) = idle_window(&telemetry);
    telemetry.events().event("last app event", &[]);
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
    let events = telemetry.events();
    let sender = events.clone();
    std::thread::spawn(move || sender.event("while idle", &[("thread", "worker")]))
        .join()
        .unwrap();
    events.event("while idle", &[("thread", "original")]);
    intake.wait_for("the event, with no frame drawn", |got| {
        ["worker", "original"].iter().all(|thread| {
            got.iter()
                .filter(|g| g.is_logs())
                .flat_map(Got::logs)
                .any(|l| kind(&l) == "event" && l["app.thread"].as_str() == Some(*thread))
        })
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
    telemetry.events().event("pending", &[]);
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
    // What the start and the clicks woke settles: a frame no present joins is held 2 s at most.
    std::thread::sleep(Duration::from_millis(2500));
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
    telemetry
        .events()
        .event("huge", &[("payload", &huge), ("small", "kept")]);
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

/// D304: a request holds at most 5 MB of uncompressed JSON and 1,000 logs. A spool filled offline (6 logs of
/// 900 KB, 1,014 small) goes out on the next run in requests within both limits, each of which splits it, every log
/// once.
#[test]
fn requests_stay_under_five_megabytes_and_a_thousand_logs() {
    // Fewer than the worker's queue holds (1,024), so none is dropped however slow the worker is.
    const EVENTS: u32 = 1020;
    let dir = folder("batches");
    // Nothing goes before the stop, so the events are one group.
    let offline = Telemetry::start(config("http://127.0.0.1:1", &dir).interval(Duration::from_secs(3600)));
    let big = "b".repeat(900_000);
    for i in 0..EVENTS {
        let n = i.to_string();
        let payload = if i < 6 { big.as_str() } else { "s" };
        offline.events().event("batch", &[("n", &n), ("payload", payload)]);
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
            >= 1020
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
    assert_eq!(seen, (0..EVENTS).collect::<Vec<_>>(), "every log once");
    assert!(
        requests.iter().any(|g| g.body.len() > BATCH_BYTES - 900_000),
        "the byte cap split the big logs"
    );
    assert!(
        requests.iter().any(|g| g.logs().len() == BATCH_LOGS),
        "the log cap split the small ones"
    );
}

/// Spool first (ADR-0051 §7): what a run could not send is sent by the next one, and deleted once accepted.
#[test]
fn the_spool_survives_a_restart() {
    let dir = folder("restart");
    let first = Telemetry::start(config("http://127.0.0.1:1", &dir));
    let first_session = first.session().to_owned();
    first.events().event("before restart", &[("run", "first")]);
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
    telemetry.events().event("after the error", &[]);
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
