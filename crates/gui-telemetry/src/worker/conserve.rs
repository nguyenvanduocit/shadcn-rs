//! The conservation generator (r1 review, C1): seeded runs of the worker against a local intake that answers
//! 202/400/413/500/304 at random, with the install's daily cap nearly spent, a small spool, restarts mid-send and
//! stops, then one clean run that sends what is left. The referee reads only what reached the intake:
//! - every frame drawn is accounted once: in an arrived `frames` log, as `frames_unsent`, or in an arrived
//!   `dropped.volume_frames` / `dropped.lost_frames`;
//! - every log made is accounted once: arrived, or in an arrived `dropped.{spool,cut,volume,rejected}`;
//! - nothing arrives twice, and no `frames` log arrives without its window log.
//!
//! `GUI_TELEMETRY_CONSERVE_SEEDS` sets how many seeds run (default 24); a failing seed is printed.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde_json::{Map, Value};

use super::{AppEvent, Counters, Kind, Message, Worker};
use crate::spool::Spool;
use crate::testkit::{self, Stub};
use crate::volume::{DAY_BYTES, WINDOW_NS};
use crate::wall::Wall;
use crate::window::Windows;
use crate::{Config, epoch_millis};

/// A small seeded generator (xorshift64*).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next().checked_rem(n).unwrap_or(0)
    }
}

const STATUSES: [u16; 5] = [202, 400, 413, 500, 304];

fn offline_worker(name: &str) -> (Worker, Stub) {
    let dir = testkit::folder(name);
    let stub = Stub::start();
    let mut config = Config::new(gui::field::App::new("field", "1"), &dir);
    config.endpoint = stub.url.clone();
    let transport = super::Transport::new(&config).unwrap();
    let mut worker = Worker::new(
        config,
        transport,
        "abc".into(),
        Arc::default(),
        Arc::default(),
        Wall::fixed(0),
    );
    for item in worker.spool.items() {
        worker.spool.remove(&item.name);
    }
    (worker, stub)
}

fn drain(worker: &mut Worker) {
    worker.send(false);
    worker.finish_answers(std::time::Duration::from_secs(30));
    assert!(worker.flight.is_empty());
}

#[test]
fn field_send_c_full_drain() {
    let (mut worker, stub) = offline_worker("batch-drain");
    let line = format!(r#"{{"pad":"{}"}}"#, "x".repeat(998_000));
    for i in 0..52 {
        worker.spool.put(Kind::Other, std::slice::from_ref(&line), i);
    }
    let start = std::time::Instant::now();
    drain(&mut worker);
    let req = stub.requests.lock().unwrap();
    println!("52 offline groups, {} POSTs, {:?}", req.len(), start.elapsed());
    assert!(req.iter().all(|&(bytes, count)| bytes <= 5_000_000 && count <= 1000));
    assert_eq!(req.len(), 11);
    assert_eq!(req.iter().map(|r| r.1).sum::<usize>(), 52);
}

#[test]
fn field_send_c_oversized_group_preserves_small_groups() {
    let (mut worker, stub) = offline_worker("mixed-sizes");
    let mut id = 0;
    for count in [1999, 3, 3] {
        let mut lines = Vec::new();
        for _ in 0..count {
            lines.push(serde_json::json!({"id":id}).to_string());
            id += 1;
        }
        worker.spool.put(Kind::Other, &lines, 1);
    }
    drain(&mut worker);
    let sizes: Vec<_> = stub.requests.lock().unwrap().iter().map(|r| r.1).collect();
    assert_eq!(sizes, [1000, 999, 6]);
    let ids: Vec<_> = stub.logs().iter().map(|v| v["id"].as_i64().unwrap()).collect();
    assert_eq!(ids, (0..id).collect::<Vec<_>>());
}

#[test]
fn field_send_c_replay_hard_stop() {
    let (mut worker, stub) = offline_worker("oversized-replay");
    let line = format!(r#"{{"kind":"event","pad":"{}"}}"#, "x".repeat(1_000_000));
    worker.spool.put(Kind::Other, &[line], 1);
    drain(&mut worker);
    let logs = stub.logs();
    assert_eq!(logs.len(), 1);
    assert!(logs[0]["cut"].as_u64().unwrap_or(0) > 0);
    assert!(serde_json::to_vec(&logs[0]).unwrap().len() < 1_000_000);
}

#[test]
fn field_send_c_generated_retries() {
    for seed in [1, 17, 71] {
        let (mut worker, stub) = offline_worker(&format!("retry-{seed}"));
        let mut rng = Rng(seed);
        let mut ids = Vec::new();
        for group in 0..8 {
            let mut lines = Vec::new();
            let extra = if group < 2 { 0 } else { rng.below(4) };
            for _ in 0..=extra {
                let id = u64::try_from(ids.len()).unwrap();
                let pad = "x".repeat(usize::try_from(700_000 + rng.below(280_000)).unwrap());
                lines.push(serde_json::json!({"id":id,"pad":pad}).to_string());
                ids.push(id);
            }
            worker.spool.put(Kind::Other, &lines, group);
        }
        stub.answer(&[if rng.below(2) == 0 { 429 } else { 500 }]);
        worker.send(false);
        if rng.below(2) == 0 {
            worker.finish_answers(std::time::Duration::from_secs(5));
        }
        worker.finish();
        assert_eq!(worker.spool.items().len(), 8);
        let config = worker.config.clone();
        drop(worker);
        let transport = super::Transport::new(&config).unwrap();
        let mut worker = Worker::new(
            config,
            transport,
            "def".into(),
            Arc::default(),
            Arc::default(),
            Wall::fixed(0),
        );
        drain(&mut worker);
        let requests = stub.requests.lock().unwrap();
        assert!(
            requests
                .iter()
                .all(|&(bytes, count)| bytes <= 5_000_000 && count <= 1000),
            "seed {seed}"
        );
        assert!(requests[0].1 >= 2, "seed {seed}");
        let got: Vec<_> = stub.logs().iter().filter_map(|l| l["id"].as_u64()).collect();
        assert_eq!(got, ids);
    }
}

#[test]
fn field_send_c_rejected_group_isolated() {
    let (mut worker, stub) = offline_worker("isolate");
    for i in 0..3 {
        worker
            .spool
            .put(Kind::Other, &[serde_json::json!({"id":i}).to_string()], i);
    }
    stub.answer(&[413, 202, 400, 202]);
    drain(&mut worker);
    let ids: Vec<_> = stub.logs().iter().map(|l| l["id"].as_u64().unwrap()).collect();
    assert_eq!(ids, [0, 2]);
    assert_eq!(stub.requests.lock().unwrap()[0].1, 3);
    assert_eq!(worker.counters.take_count("rejected"), 1);
}

#[test]
fn field_send_c_daily_rum() {
    for room in [0, 2_000] {
        let (mut worker, _) = offline_worker(&format!("daily-rum-{room}"));
        worker.rum = Some(crate::rum::Rum::new(
            "app".into(),
            "test",
            "1",
            "s".into(),
            Wall::fixed(0),
        ));
        let rum = worker.rum.as_mut().unwrap();
        rum.frame(
            crate::encode::Head::read(&testkit::block(1, 0, 0, 0, 1)).unwrap(),
            || "page".into(),
        );
        rum.error(2, "test", Value::Null);
        let volume = worker.config.directory.join("spool/volume");
        let day = epoch_millis() / 86_400_000;
        let before = DAY_BYTES - room;
        std::fs::write(&volume, format!("{day} {before}\n")).unwrap();
        worker.send(true);
        let lines: Vec<_> = worker
            .spool
            .items()
            .into_iter()
            .flat_map(|i| worker.spool.claim(&i.name).unwrap().1)
            .collect();
        let bytes: usize = lines.iter().map(String::len).sum();
        assert_eq!(
            std::fs::read_to_string(volume).unwrap().trim(),
            format!("{day} {}", before + u64::try_from(bytes).unwrap())
        );
        assert_eq!(lines.len(), if room == 0 { 0 } else { 2 });
        assert_eq!(worker.counters.take_count("rum"), if room == 0 { 2 } else { 0 });
    }
}

#[test]
fn field_send_c_action_requires_view() {
    let (mut worker, _) = offline_worker("action-needs-view");
    let mut rum = crate::rum::Rum::new("app".into(), "test", "1", "s".into(), Wall::fixed(0));
    rum.frame(
        crate::encode::Head::read(&testkit::block(1, 0, 0, 0, 1)).unwrap(),
        || "page".into(),
    );
    let room = u64::try_from(rum.fixture_action()).unwrap();
    worker.rum = Some(rum);
    let volume = worker.config.directory.join("spool/volume");
    let before = format!("{} {}\n", epoch_millis() / 86_400_000, DAY_BYTES - room);
    std::fs::write(&volume, &before).unwrap();
    worker.send(true);
    assert!(worker.spool.items().is_empty());
    assert_eq!(worker.counters.take_count("rum"), 2);
    assert_eq!(std::fs::read_to_string(volume).unwrap(), before);
}

#[test]
fn field_send_c_priority_frames_precede_events_ordinary_follow() {
    let (mut worker, _) = offline_worker("frame-order");
    let mut windows = Windows::new(Arc::clone(&worker.counters), 200);
    windows.block(&testkit::block(1, 0, 2, 0, 1), 0);
    for i in 2..60 {
        windows.block(&testkit::block(i, 0, 0, 16, i), 0);
    }
    windows.close(None, 0);
    worker.windows = windows.take().0;
    let profile_bytes = crate::encode::json_len(&worker.decorate(worker.windows[0].logs[0].clone()));
    let room = u64::try_from(profile_bytes).unwrap() + 2200;
    let volume = worker.config.directory.join("spool/volume");
    std::fs::write(
        volume,
        format!("{} {}\n", epoch_millis() / 86_400_000, DAY_BYTES - room),
    )
    .unwrap();
    worker.events.push(super::base("event", "app event"));
    worker.send(true);
    let logs: Vec<Value> = worker
        .spool
        .items()
        .into_iter()
        .flat_map(|i| worker.spool.claim(&i.name).unwrap().1)
        .map(|line| serde_json::from_str(&line).unwrap())
        .collect();
    assert!(logs.iter().any(|l| l["kind"] == "frames" && l["frames"] == 1));
    assert!(logs.iter().any(|l| l["kind"] == "event"));
    assert_eq!(worker.counters.take_count("volume_frames"), 58);

    // A refused window cannot consume the session's delta. The next day's frame
    // uses the same page ID, which the reader must find among admitted logs.
    let label = "long-page-name".repeat(15);
    let label: &'static str = Box::leak(label.into_boxed_str());
    for id in 20..320 {
        windows.name(gui::profile::NameDelta::Page {
            id,
            name: gui::profile::PageLabel::Named(label),
        });
    }
    windows.name(gui::profile::NameDelta::Page {
        id: 19,
        name: gui::profile::PageLabel::Named("nineteen"),
    });
    let volume = worker.config.directory.join("spool/volume");
    std::fs::write(&volume, format!("{} {DAY_BYTES}\n", epoch_millis() / 86_400_000)).unwrap();
    windows.block(&testkit::block(WINDOW_NS + 1, 19, 0, 0, 1), 0);
    windows.close(None, 0);
    worker.windows = windows.take().0;
    assert!(worker.windows[0].profile_end > 1, "page 19 is defined in a spill");
    worker.send(true);
    std::fs::write(&volume, "0 0\n").unwrap();
    windows.block(&testkit::block(2 * WINDOW_NS + 1, 19, 0, 0, 1), 0);
    windows.close(None, 0);
    worker.windows = windows.take().0;
    worker.send(true);
    let logs: Vec<Value> = worker
        .spool
        .items()
        .into_iter()
        .flat_map(|i| worker.spool.claim(&i.name).unwrap().1)
        .map(|line| serde_json::from_str(&line).unwrap())
        .collect();
    assert!(logs.iter().any(|l| l["window_index"] == 2 && l["kind"] == "frames"));
    let pages: HashSet<_> = logs
        .iter()
        .filter_map(|l| l.pointer("/names/pages")?.as_array())
        .flatten()
        .map(|entry| entry[0].as_u64().unwrap())
        .collect();
    for log in logs.iter().filter(|l| l["kind"] == "frames" && l["frames"] == 1) {
        let records = testkit::decode_blobs(&[log["blob"].as_str().unwrap()]).unwrap();
        let frames = records[0][0].as_array().unwrap();
        assert_eq!(frames.len(), 1);
        let page = u64::from(u16::from_le_bytes(testkit::read_hex(frames[0].as_str().unwrap(), 4)));
        assert!(page == 0 || pages.contains(&page), "missing page {page}");
    }
    for _ in 0..2 {
        windows.name(gui::profile::NameDelta::Page {
            id: 320,
            name: gui::profile::PageLabel::Named("twenty"),
        });
    }
    worker.closed_names = windows.take_names();
    worker.finish();
    let carry = std::fs::read_to_string(worker.config.directory.join("spool/carry")).unwrap_or_default();
    assert!(carry.lines().any(|line| line == "pending_names 1"), "{carry}");
}

/// A subprocess parks at exactly one persistence boundary; the referee kills it there.
pub(crate) fn checkpoint(point: &str) {
    if std::env::var("FIELD_CLOSE_KILL_AT").as_deref() == Ok(point) {
        println!("parked {point}");
        loop {
            std::thread::park();
        }
    }
}

#[test]
fn interrupted_close_conserves_every_carried_count() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    let name = "worker::conserve::interrupted_close_conserves_every_carried_count";
    if let Ok(dir) = std::env::var("FIELD_CLOSE_CUT_DIR") {
        let mut config = Config::new(gui::field::App::new("cut", "1"), &dir);
        config.endpoint = "http://127.0.0.1:1".into();
        config.rum_application = None;
        let counters = Arc::new(Counters::default());
        let (requests, posts) = std::sync::mpsc::channel();
        let (answers, received) = std::sync::mpsc::channel();
        let transport = super::Transport {
            requests,
            answers: received,
        };
        let mut worker = Worker::new(
            config,
            transport,
            "1234".into(),
            Arc::clone(&counters),
            Arc::default(),
            Wall::fixed(0),
        );
        worker.send(false);
        let start = posts.recv().unwrap();
        checkpoint("startup");
        let mut w = Windows::new(counters, 200);
        w.block(&testkit::block(1, 0, 0, 0, 1), 0);
        w.close(None, 0);
        worker.windows = w.take().0;
        worker.take(Message::Event(AppEvent::new("last", &[], &worker.counters)));
        if std::env::var("FIELD_CLOSE_KILL_AT").unwrap().starts_with("refusal") {
            worker.send(false);
            worker.apply(super::Answer {
                id: start.id,
                outcome: super::Outcome::Sent,
            });
            let batch = posts.recv().unwrap();
            worker.apply(super::Answer {
                id: batch.id,
                outcome: super::Outcome::Rejected,
            });
            let window = posts.recv().unwrap();
            assert_eq!(worker.flight.len(), 1);
            assert!(
                worker
                    .flight
                    .iter()
                    .flat_map(|f| f.lines.iter())
                    .any(|line| super::is_window(line))
            );
            answers
                .send(super::Answer {
                    id: window.id,
                    outcome: super::Outcome::Rejected,
                })
                .unwrap();
        }
        worker.finish();
        checkpoint("exit");
        return;
    }
    for point in [
        "startup",
        "prepared",
        "committed",
        "published",
        "windows staged",
        "events staged",
        "staged",
        "waiting",
        "answered",
        "exit",
        "refusal committed",
        "refusal applied",
    ] {
        let dir = testkit::folder(point);
        let path = dir.join("spool");
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("carry"), "scroll_targets 7\n").unwrap();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture"])
            .env("FIELD_CLOSE_CUT_DIR", &dir)
            .env("FIELD_CLOSE_KILL_AT", point)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        assert!(
            BufReader::new(child.stdout.take().unwrap())
                .lines()
                .map_while(Result::ok)
                .any(|line| line.contains(&format!("parked {point}"))),
            "{point}"
        );
        child.kill().unwrap();
        assert!(!child.wait().unwrap().success());
        let spool = Spool::in_folder(&dir, "restart".into());
        let on_disk: u64 = spool
            .items()
            .iter()
            .flat_map(|item| spool.claim(&item.name).unwrap().1)
            .map(|line| {
                serde_json::from_str::<Value>(&line).unwrap()["dropped.scroll_targets"]
                    .as_u64()
                    .unwrap_or(0)
            })
            .sum();
        let carried: u64 = std::fs::read_to_string(path.join("carry"))
            .unwrap_or_default()
            .lines()
            .filter_map(|s| s.strip_prefix("scroll_targets "))
            .map(|s| s.parse::<u64>().unwrap())
            .sum();
        assert_eq!(on_disk + carried, 7, "{point}");
        if point.starts_with("refusal") {
            assert_eq!(carried, 7, "{point}");
        } else if matches!(point, "committed" | "published" | "staged" | "answered" | "exit") {
            assert_eq!(on_disk, 7, "{point}");
        }
    }
}

/// What the generator made, for the referee.
#[derive(Default)]
struct Made {
    frames: u64,
    logs: u64,
}

/// One seed: the steps it took, then the referee's verdict.
fn run(seed: u64) -> Result<String, String> {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let stub = Stub::start();
    let dir = testkit::folder(&format!("conserve-{seed}"));
    let spool_dir = dir.join("spool");
    std::fs::create_dir_all(&spool_dir).map_err(|e| e.to_string())?;
    let today = epoch_millis().checked_div(86_400_000).unwrap_or(0);
    // The day's cap: untouched, or a few windows' worth left.
    let left = if rng.below(2) == 0 {
        DAY_BYTES
    } else {
        rng.below(300_000)
    };
    std::fs::write(
        spool_dir.join("volume"),
        format!("{today} {}\n", DAY_BYTES.saturating_sub(left)),
    )
    .map_err(|e| e.to_string())?;
    let mut steps = vec![format!("day-left {left}")];
    let mut made = Made::default();
    let mut event = 0u64;
    let runs = rng.below(3).saturating_add(1);
    for r in 0..=runs {
        // The last run is the clean one: the day's cap reset, a roomy spool, every post taken.
        let clean = r == runs;
        if clean {
            std::fs::write(spool_dir.join("volume"), format!("{today} 0\n")).map_err(|e| e.to_string())?;
            stub.answer(&[]);
        }
        let counters = Arc::new(Counters::default());
        let mut config = Config::new(gui::field::App::new("conserve", "1.0.0"), &dir);
        config.rum_application = None;
        config.endpoint = stub.url.clone();
        stub.answer(&statuses(&mut rng, clean));
        let session = format!("s{seed}-{r}");
        let transport = super::Transport::new(&config).map_err(|e| e.to_string())?;
        let mut worker = Worker::new(
            config,
            transport,
            session,
            Arc::clone(&counters),
            Arc::default(),
            Wall::fixed(0),
        );
        made.logs = made.logs.saturating_add(1);
        if !clean && rng.below(3) == 0 {
            let cap = rng.below(200_000).saturating_add(20_000);
            worker.spool = Spool::new(spool_dir.clone(), format!("{r}"), cap);
            steps.push(format!("run {r}: spool cap {cap}"));
        }
        let decoration = crate::encode::json_len(&worker.decorate(Map::new()));
        let mut windows = Windows::new(Arc::clone(&counters), decoration);
        let count = if clean { 1 } else { rng.below(4).saturating_add(1) };
        for w in 0..count {
            let frames = if clean { 1 } else { rng.below(500) };
            for f in 0..frames {
                let t0 = w.saturating_mul(WINDOW_NS).saturating_add(f.saturating_mul(16_000_000));
                let missed = u16::from(rng.below(9) == 0);
                let entries = u16::try_from(rng.below(40)).unwrap_or(0);
                windows.block(&testkit::block(t0, 0, missed, entries, rng.next()), 0);
            }
            made.frames = made.frames.saturating_add(frames);
            if !clean && rng.below(2) == 0 {
                event = event.saturating_add(1);
                worker.take(Message::Event(AppEvent::new(
                    "conserve",
                    &[("id", &event.to_string())],
                    &counters,
                )));
                made.logs = made.logs.saturating_add(1);
            }
            windows.close(None, 0);
            for closed in windows.take().0 {
                made.logs = made.logs.saturating_add(u64::try_from(closed.logs.len()).unwrap_or(0));
                worker.spool_logs(Kind::Window, closed.logs);
            }
            if !clean && rng.below(2) == 0 {
                let answers = statuses(&mut rng, false);
                steps.push(format!("run {r} window {w} ({frames} frames): send {answers:?}"));
                stub.answer(&answers);
                worker.send(false);
                // Sometimes allow the transport to finish before the next generated edit.
                if rng.below(2) == 0 {
                    worker.finish_answers(std::time::Duration::from_secs(2));
                }
            } else {
                steps.push(format!("run {r} window {w} ({frames} frames)"));
            }
        }
        let answers = statuses(&mut rng, clean);
        steps.push(format!("run {r}: stop {answers:?}"));
        stub.answer(&answers);
        if clean {
            worker.send(false);
        }
        // This referee counts accepted logs exactly once. The kill-point generator
        // exercises unanswered POSTs separately, under the at-least-once contract.
        worker.finish_answers(std::time::Duration::from_secs(20));
        assert!(worker.flight.is_empty(), "the scripted intake never answered");
        if clean {
            assert!(worker.spool.items().is_empty(), "clean run still has pending groups");
        }
        worker.finish();
    }
    let verdict = referee(&stub.logs(), &made);
    drop(std::fs::remove_dir_all(&dir));
    verdict
        .map(|()| steps.join("; "))
        .map_err(|e| format!("{e}\n  steps: {}", steps.join("; ")))
}

/// Up to three answers for the next posts (then 202s); a clean run gets none.
fn statuses(rng: &mut Rng, clean: bool) -> Vec<u16> {
    if clean {
        return Vec::new();
    }
    (0..rng.below(4))
        .map(|_| STATUSES[usize::try_from(rng.below(5)).unwrap_or(0)])
        .collect()
}

/// The referee: reads only the logs that reached the intake.
fn referee(logs: &[Value], made: &Made) -> Result<(), String> {
    let mut seen = HashSet::new();
    for log in logs {
        if !seen.insert(log.to_string()) {
            return Err(format!("a log arrived twice: {log}"));
        }
    }
    let kind = |l: &Value| l.get("kind").and_then(Value::as_str).unwrap_or_default().to_owned();
    let windows: Vec<&Value> = logs.iter().filter(|l| kind(l) == "window").collect();
    let sum = |key: &str| windows.iter().map(|w| w[key].as_u64().unwrap_or(0)).sum::<u64>();
    let arrived = u64::try_from(logs.len()).unwrap_or(0);
    let dropped = ["spool", "cut", "volume", "rejected"]
        .iter()
        .map(|k| sum(&format!("dropped.{k}")))
        .sum::<u64>();
    if arrived.saturating_add(dropped) != made.logs {
        return Err(format!(
            "logs: made {}, arrived {arrived} + dropped {dropped} = {}",
            made.logs,
            arrived.saturating_add(dropped)
        ));
    }
    let keys: HashMap<(String, u64), ()> = windows
        .iter()
        .map(|w| {
            (
                (w["session_id"].to_string(), w["window_index"].as_u64().unwrap_or(0)),
                (),
            )
        })
        .collect();
    let mut sent = 0u64;
    for frames in logs.iter().filter(|l| kind(l) == "frames") {
        let key = (
            frames["session_id"].to_string(),
            frames["window_index"].as_u64().unwrap_or(0),
        );
        if !keys.contains_key(&key) {
            return Err(format!("a frames log arrived without its window log: {key:?}"));
        }
        sent = sent.saturating_add(frames["frames"].as_u64().unwrap_or(0));
    }
    let accounted = sent
        .saturating_add(sum("frames_unsent"))
        .saturating_add(sum("dropped.volume_frames"))
        .saturating_add(sum("dropped.lost_frames"));
    if accounted != made.frames {
        return Err(format!(
            "frames: drawn {}, accounted {accounted} (sent {sent}, unsent {}, volume {}, lost {})",
            made.frames,
            sum("frames_unsent"),
            sum("dropped.volume_frames"),
            sum("dropped.lost_frames")
        ));
    }
    Ok(())
}

/// Every seed's drawn frames and made logs are accounted exactly once at the intake.
#[test]
fn every_frame_and_drop_count_arrives_exactly_once() {
    let seeds: u64 = std::env::var("GUI_TELEMETRY_CONSERVE_SEEDS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(24);
    let mut failed = Vec::new();
    for seed in 1..=seeds {
        match run(seed) {
            Ok(steps) => println!("CONSERVE seed {seed} ok: {steps}"),
            Err(e) => {
                println!("CONSERVE seed {seed} RED: {e}");
                failed.push(seed);
            }
        }
    }
    assert!(failed.is_empty(), "red seeds: {failed:?}");
}
