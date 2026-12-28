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
use crate::volume::{RECORDS_DAY_BYTES, WINDOW_NS};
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
const PAGE_NAMES: [&str; 4] = ["Home", "Search", "Settings", "Details"];

pub(super) fn offline_worker(name: &str) -> (Worker, Stub) {
    let stub = Stub::start();
    let dir = testkit::folder(name);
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

pub(super) fn drain(worker: &mut Worker) {
    worker.send(false);
    worker.finish_answers(std::time::Duration::from_secs(30));
    assert!(worker.flight.is_empty());
}

/// Drive the worker's real POST/answer channels without a socket, scheduler, or clock.
struct Relay {
    posts: std::sync::mpsc::Receiver<super::Post>,
    answers: std::sync::mpsc::Sender<super::Answer>,
}

impl Relay {
    fn worker(config: Config, session: &str) -> (Worker, Self) {
        let (requests, posts) = std::sync::mpsc::channel();
        let (answers, received) = std::sync::mpsc::channel();
        let transport = super::Transport {
            requests,
            answers: received,
        };
        let worker = Worker::new(
            config,
            transport,
            session.into(),
            Arc::default(),
            Arc::default(),
            Wall::fixed(0),
        );
        (worker, Self { posts, answers })
    }

    fn receive(&self) -> (String, Vec<Value>) {
        let post = self.posts.try_recv().expect("worker submitted a POST");
        assert!(!post.rum);
        let lines: Vec<_> = post
            .groups
            .iter()
            .flat_map(|(group, range)| &group[range.clone()])
            .collect();
        let body = format!(
            "[{}]",
            lines.into_iter().map(String::as_str).collect::<Vec<_>>().join(",")
        );
        let logs: Vec<Value> = serde_json::from_str(&body).unwrap();
        assert!(body.len() <= 5_000_000 && logs.len() <= 1000);
        (post.id, logs)
    }

    fn answer(&self, id: String, outcome: super::Outcome) {
        self.answers.send(super::Answer { id, outcome }).unwrap();
    }
}

/// Every physical repeat must form exactly the one committed batch whose ACK was suppressed.
fn replay_order(batches: &[Vec<Value>], suppressed: &[Value]) -> Result<Vec<u64>, &'static str> {
    let mut seen = HashSet::new();
    let mut ordered = Vec::new();
    let mut repeats = 0usize;
    for batch in batches {
        let mut copies = 0usize;
        for log in batch {
            let key = if log["kind"] == "session" {
                (log["session_id"].as_str(), None)
            } else {
                (None, Some(log["id"].as_u64().ok_or("missing fixture id")?))
            };
            if seen.insert(key) {
                ordered.extend(key.1);
            } else {
                copies = copies.saturating_add(1);
            }
        }
        if copies > 0 {
            if copies != batch.len() || batch != suppressed {
                return Err("the replay differs from the batch whose ACK was suppressed");
            }
            repeats = repeats.saturating_add(1);
        }
    }
    if repeats != 1 || batches.iter().filter(|batch| batch.as_slice() == suppressed).count() != 2 {
        return Err("expected the identical suppressed batch twice");
    }
    Ok(ordered)
}

#[test]
fn replay_of_an_acknowledged_group_cannot_stand_in_for_the_lost_ack() {
    let zero = vec![serde_json::json!({"id":0})];
    let two = vec![serde_json::json!({"id":2})];
    assert!(replay_order(&[zero.clone(), two.clone(), two.clone()], &zero).is_err());
    assert_eq!(replay_order(&[zero.clone(), zero.clone(), two], &zero), Ok(vec![0, 2]));
}

#[test]
fn held_session_ack_at_exit_is_uncertain() {
    const CHILD: &str = "TELEMETRY_HELD_SESSION_ACK";
    if let Ok(mode) = std::env::var(CHILD) {
        let dir = testkit::folder("held-session");
        std::fs::create_dir_all(&dir).unwrap();
        let spool = dir.join("spool");
        std::fs::write(&spool, b"refuse groups").unwrap();
        let (received, receipt) = std::sync::mpsc::channel();
        let (release, held) = std::sync::mpsc::channel();
        let stub = Stub::before_log_reply(move || {
            received.send(()).unwrap();
            held.recv().unwrap();
        });
        let config = Config::new(gui::field::App::new("held", "1"), &dir)
            .endpoint(&stub.url)
            .rum_application("");
        let telemetry = crate::Telemetry::start(config.clone());
        receipt.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
        let posted = stub.logs();
        assert_eq!(posted.len(), 1);
        assert_eq!(posted[0]["session_id"], telemetry.session());
        if mode == "carry" {
            std::fs::remove_file(&spool).unwrap();
            std::fs::create_dir(&spool).unwrap();
        }
        drop(telemetry);
        release.send(()).unwrap();
        if mode == "carry" {
            let (mut restart, relay) = Relay::worker(config, "next");
            restart
                .spool
                .put(Kind::Window, &[r#"{"kind":"window"}"#.to_owned()], epoch_millis());
            restart.send(false);
            let (_, batch) = relay.receive();
            assert_eq!(batch.len(), 3);
            assert_eq!(batch.iter().filter(|log| **log == posted[0]).count(), 1);
            let window = batch.iter().find(|log| log["kind"] == "window").unwrap();
            assert!(window.get("dropped.spool").is_none());
        }
        return;
    }
    for mode in ["refused", "carry"] {
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "worker::conserve::held_session_ack_at_exit_is_uncertain",
                "--nocapture",
            ])
            .env(CHILD, mode)
            .output()
            .unwrap();
        let summary = String::from_utf8(child.stderr).unwrap();
        assert!(child.status.success(), "{summary}");
        assert!(!summary.lines().any(|s| s.starts_with("spool ")), "{summary}");
        assert_eq!(
            summary.lines().any(|s| s == "uncertain 1"),
            mode == "refused",
            "{summary}"
        );
    }
}

#[test]
fn timed_out_prefix_is_reoffered_and_only_unsent_logs_count_as_lost() {
    let dir = testkit::folder("unanswered-prefix");
    let config = Config::new(gui::field::App::new("field", "1"), &dir);
    let (mut worker, relay) = Relay::worker(config, "abc");
    for item in worker.spool.items() {
        worker.spool.remove(&item.name);
    }
    let spool = dir.join("spool");
    let saved = dir.join("saved");
    std::fs::rename(&spool, &saved).unwrap();
    std::fs::write(&spool, b"refuse group writes").unwrap();
    let lines: Vec<_> = (0..1001).map(|id| serde_json::json!({"id":id}).to_string()).collect();
    worker.spool.put(Kind::Other, &lines, 1);
    worker.spool.put(Kind::Other, &[r#"{"id":1001}"#.to_owned()], 2);
    worker.send(false);
    let (id, batch) = relay.receive();
    assert_eq!(batch.len(), 1000);
    relay.answer(id, super::Outcome::Unanswered);
    worker.apply_ready();
    // The retry was refused, but the first request could have been committed.
    worker.send(false);
    let (id, retry) = relay.receive();
    assert_eq!(retry, batch);
    relay.answer(id, super::Outcome::Retry);
    worker.apply_ready();
    std::fs::remove_file(&spool).unwrap();
    std::fs::rename(saved, &spool).unwrap();
    worker.finish_with(Worker::apply_ready);
    let mut restart = Spool::in_folder(&dir, "next".into());
    restart.put(Kind::Window, &[r#"{"kind":"window"}"#.to_owned()], 3);
    let items = restart.items();
    assert_eq!(items.len(), 2);
    assert_eq!(restart.claim(&items[0].name).unwrap().1, lines[..1000]);
    let window: Value = serde_json::from_str(&restart.claim(&items[1].name).unwrap().1[0]).unwrap();
    assert_eq!(window["dropped.spool"], 2);
}

#[test]
fn seed_17_timeout_precedes_relay_receipt() {
    generated_retry(17);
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
fn memory_only_window_is_counted_at_exit() {
    let (mut worker, stub) = offline_worker("memory-at-exit");
    let dir = worker.config.directory.join("spool");
    let saved = dir.with_extension("saved");
    let durable = r#"{"kind":"frames","frames":13}"#.to_owned();
    worker.spool.put(Kind::Other, std::slice::from_ref(&durable), 1);
    std::fs::rename(&dir, &saved).unwrap();
    std::fs::write(&dir, b"refuse group writes").unwrap();
    let delivered = r#"{"kind":"frames","frames":21}"#.to_owned();
    assert!(worker.put(Kind::Other, &[delivered], 1));
    drain(&mut worker);
    assert_eq!(stub.logs()[0]["frames"], 21);
    let lines = [
        r#"{"kind":"window","frames_unsent":3,"dropped.messages":4}"#.to_owned(),
        r#"{"kind":"frames","frames":5}"#.to_owned(),
    ];
    assert!(worker.put(Kind::Window, &lines, 2));
    let memory = worker.spool.items().pop().unwrap();
    assert!(worker.spool.claim(&memory.name).unwrap().0.is_none());
    std::fs::remove_file(&dir).unwrap();
    std::fs::rename(saved, &dir).unwrap();
    worker.finish();
    let mut restart = Spool::in_folder(&worker.config.directory, "next".into());
    restart.put(Kind::Window, &[r#"{"kind":"window"}"#.to_owned()], 3);
    let items = restart.items();
    assert_eq!(items.len(), 2);
    assert_eq!(restart.claim(&items[0].name).unwrap().1, [durable]);
    let next: Value = serde_json::from_str(&restart.claim(&items[1].name).unwrap().1[0]).unwrap();
    assert_eq!(next["dropped.spool"], 2);
    assert_eq!(next["dropped.lost_frames"], 8);
    assert_eq!(next["dropped.messages"], 4);
}

#[test]
fn memory_losses_are_reported_when_even_the_exit_carry_is_refused() {
    const CHILD: &str = "TELEMETRY_FIX_REFUSE_CARRY";
    if std::env::var_os(CHILD).is_some() {
        let (mut worker, _) = offline_worker("refuse-carry");
        let dir = worker.config.directory.join("spool");
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::write(dir, b"refuse group and carry writes").unwrap();
        worker.counters.add("messages", 4);
        assert!(worker.put(Kind::Other, &[r#"{"kind":"frames","frames":5}"#.to_owned()], 1));
        worker.finish();
        return;
    }
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "worker::conserve::memory_losses_are_reported_when_even_the_exit_carry_is_refused",
        ])
        .env(CHILD, "1")
        .output()
        .unwrap();
    let summary = String::from_utf8(child.stderr).unwrap();
    assert!(child.status.success(), "{summary}");
    for expected in ["messages 4", "spool 1", "lost_frames 5"] {
        assert_eq!(summary.lines().filter(|s| *s == expected).count(), 1, "{summary}");
    }
}

#[test]
fn field_send_c_generated_retries() {
    for seed in [1, 71] {
        generated_retry(seed);
    }
}

fn generated_retry(seed: u64) {
    use super::Outcome;
    let dir = testkit::folder(&format!("retry-{seed}"));
    let config = Config::new(gui::field::App::new("field", "1"), dir);
    let (mut worker, relay) = Relay::worker(config.clone(), "abc");
    for item in worker.spool.items() {
        worker.spool.remove(&item.name);
    }
    let mut rng = Rng(seed);
    let mut ids = Vec::new();
    for group in 0..8 {
        let mut lines = Vec::new();
        let extra = if group < 2 { 0 } else { rng.below(4) };
        for _ in 0..=extra {
            let id = u64::try_from(ids.len()).unwrap();
            let pad = "x".repeat(usize::try_from(700_000u64.saturating_add(rng.below(280_000))).unwrap());
            lines.push(serde_json::json!({"id":id,"pad":pad}).to_string());
            ids.push(id);
        }
        worker.spool.put(Kind::Other, &lines, group);
    }
    worker.send(false);
    if seed == 17 {
        // The relay holds the bytes for six seconds. Fire the five-second client timeout
        // before forwarding them to the receiver, whose transient refusal arrives too late.
        relay.answer(worker.flight[0].id.clone(), Outcome::Unanswered);
        worker.apply_ready();
        assert!(worker.flight.is_empty());
    }
    let (id, first) = relay.receive();
    assert!(first.len() >= 2);
    if seed == 1 {
        relay.answer(id, Outcome::Retry);
    }
    // Seed 71 has no client answer at the stop boundary. Only this case retains the flight.
    worker.finish_with(Worker::apply_ready);
    assert_eq!(!worker.flight.is_empty(), seed == 71);
    assert_eq!(worker.spool.items().len(), 8);
    drop(worker);

    let (mut worker, relay) = Relay::worker(config, "def");
    worker.send(false);
    let (id, suppressed) = relay.receive();
    let mut committed = vec![suppressed.clone()];
    relay.answer(id, Outcome::Unanswered);
    worker.apply_ready();
    worker.send(false);
    while !worker.flight.is_empty() {
        let (id, batch) = relay.receive();
        committed.push(batch);
        relay.answer(id, Outcome::Sent);
        worker.apply_ready();
    }
    assert!(worker.spool.items().is_empty());
    assert_eq!(replay_order(&committed, &suppressed), Ok(ids));
}

#[test]
fn field_send_c_rejected_group_isolated() {
    use super::Outcome;
    let config = Config::new(gui::field::App::new("field", "1"), testkit::folder("isolate"));
    let (mut worker, relay) = Relay::worker(config, "abc");
    for item in worker.spool.items() {
        worker.spool.remove(&item.name);
    }
    for i in 0..3 {
        worker
            .spool
            .put(Kind::Other, &[serde_json::json!({"id":i}).to_string()], i);
    }
    worker.send(false);
    let (id, batch) = relay.receive();
    assert_eq!(batch.len(), 3);
    relay.answer(id, Outcome::Rejected);
    worker.apply_ready();
    let (id, suppressed) = relay.receive();
    assert_eq!(suppressed, [serde_json::json!({"id":0})]);
    let mut committed = vec![suppressed.clone()];
    relay.answer(id, Outcome::Unanswered);
    worker.apply_ready();
    worker.send(false);
    while !worker.flight.is_empty() {
        let (id, batch) = relay.receive();
        assert_eq!(batch.len(), 1);
        if batch[0]["id"] == 1 {
            relay.answer(id, Outcome::Rejected);
        } else {
            committed.push(batch);
            relay.answer(id, Outcome::Sent);
        }
        worker.apply_ready();
    }
    assert!(worker.spool.items().is_empty());
    assert_eq!(replay_order(&committed, &suppressed), Ok(vec![0, 2]));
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
        let before = RECORDS_DAY_BYTES - room;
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
    let before = format!("{} {}\n", epoch_millis() / 86_400_000, RECORDS_DAY_BYTES - room);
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
        format!("{} {}\n", epoch_millis() / 86_400_000, RECORDS_DAY_BYTES - room),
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
    std::fs::write(
        &volume,
        format!("{} {RECORDS_DAY_BYTES}\n", epoch_millis() / 86_400_000),
    )
    .unwrap();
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

/// What reached the intake for one seed.
struct Arrived {
    seed: u64,
    steps: String,
    logs: Vec<Value>,
    rum: Vec<Value>,
    /// Whether every run had the whole day's cap: no RUM snapshot was then refused for volume.
    whole_day: bool,
}

/// One seed: the steps it took and what arrived, or the referee's verdict.
fn run(seed: u64, tag: &str) -> Result<Arrived, String> {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let stub = Stub::start();
    let dir = testkit::folder(&format!("{tag}-{seed}"));
    let spool_dir = dir.join("spool");
    std::fs::create_dir_all(&spool_dir).map_err(|e| e.to_string())?;
    let today = epoch_millis().checked_div(86_400_000).unwrap_or(0);
    // The records' part of the day's cap: untouched, or a few windows' worth left.
    let left = if rng.below(2) == 0 {
        RECORDS_DAY_BYTES
    } else {
        rng.below(300_000)
    };
    std::fs::write(
        spool_dir.join("volume"),
        format!("{today} {}\n", RECORDS_DAY_BYTES.saturating_sub(left)),
    )
    .map_err(|e| e.to_string())?;
    // Odd seeds also run RUM (review r1 N2): views and actions, refused, evicted and split like any group.
    let rum_on = seed.checked_rem(2) == Some(1);
    let mut steps = vec![format!("day-left {left}{}", if rum_on { ", rum" } else { "" })];
    let mut made = Made::default();
    let mut event = 0u64;
    let runs = rng.below(3).saturating_add(1);
    for r in 0..=runs {
        // The last run is the clean one: the day's cap reset, a roomy spool, every post taken.
        let clean = r == runs;
        if clean {
            std::fs::write(spool_dir.join("volume"), format!("{today} 0\n")).map_err(|e| e.to_string())?;
            stub.answer(&[]);
            stub.answer_rum(&[]);
        }
        let counters = Arc::new(Counters::default());
        let mut config = Config::new(gui::field::App::new("conserve", "1.0.0"), &dir);
        config.rum_application = rum_on.then(|| "conserve-rum".to_owned());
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
        // Pages are named as the session goes (issue 901): a window may name one more, and its frames refer to any
        // named so far, so a later window's frames refer to what an earlier, lost, window defined.
        let mut pages = 0u16;
        for w in 0..count {
            if pages == 0 || rng.below(2) == 0 {
                pages = pages.saturating_add(1);
                windows.name(gui::profile::NameDelta::Page {
                    id: pages,
                    name: gui::profile::PageLabel::Named(
                        PAGE_NAMES[usize::from(pages).checked_rem(PAGE_NAMES.len()).unwrap_or(0)],
                    ),
                });
            }
            let frames = if clean { 1 } else { rng.below(500) };
            for f in 0..frames {
                let t0 = w.saturating_mul(WINDOW_NS).saturating_add(f.saturating_mul(16_000_000));
                let missed = u16::from(rng.below(9) == 0);
                let entries = u16::try_from(rng.below(40)).unwrap_or(0);
                let page = u16::try_from(rng.below(u64::from(pages)))
                    .unwrap_or(0)
                    .saturating_add(1);
                windows.block(&testkit::block(t0, page, missed, entries, rng.next()), 0);
            }
            made.frames = made.frames.saturating_add(frames);
            if rum_on && let Some(rum) = &mut worker.rum {
                // The window's page is visited (a view when it changes), then up to three actions on it.
                let page = u16::try_from(rng.below(u64::from(pages)))
                    .unwrap_or(0)
                    .saturating_add(1);
                let t0 = w.saturating_mul(WINDOW_NS).saturating_add(1);
                if let Some(head) = crate::encode::Head::read(&testkit::block(t0, page, 0, 0, w)) {
                    rum.frame(head, || format!("page {page}"));
                }
                for _ in 0..rng.below(4) {
                    rum.fixture_action();
                }
            }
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
                worker.windows.push(closed);
            }
            // Admitted now, through the worker's own path (D326 tiers, the names ledger), without a POST.
            worker.send(true);
            if !clean && rng.below(2) == 0 {
                let answers = statuses(&mut rng, false);
                steps.push(format!("run {r} window {w} ({frames} frames): send {answers:?}"));
                stub.answer(&answers);
                if rum_on {
                    let answers = statuses(&mut rng, false);
                    steps.push(format!("rum {answers:?}"));
                    stub.answer_rum(&answers);
                }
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
        // As the collector hands them over when its feed ends: what is still unsent is counted at the stop.
        worker.closed_names = windows.take_names();
        worker.finish();
    }
    let logs = stub.logs();
    let verdict = referee(&logs, &made);
    drop(std::fs::remove_dir_all(&dir));
    let steps = steps.join("; ");
    verdict.map_err(|e| format!("{e}\n  steps: {steps}"))?;
    Ok(Arrived {
        seed,
        steps,
        logs,
        rum: stub.rum_events(),
        whole_day: left == RECORDS_DAY_BYTES,
    })
}

/// Every seed's arrived logs, held to the names referee together: one decoder process for all of them. Per seed,
/// from the arrived logs alone: a page an arrived frame refers to is defined by an arrived log of its session or
/// counted in `dropped.pending_names` (an upper bound); no definition arrives twice (review r1: a delivered one is
/// never offered again); and no arrived RUM action lacks its view (D327), save one whose every snapshot was lost
/// and counted in `dropped.rum` when the day's cap may have refused its new snapshot.
fn names_referee(seeds: &[Arrived]) -> Result<Vec<(u64, String)>, String> {
    let all: Vec<Value> = seeds.iter().flat_map(|arrived| arrived.logs.iter().cloned()).collect();
    let unresolved = unresolved_pages(&all)?;
    let mut failed = Vec::new();
    for arrived in seeds {
        let seed = arrived.seed;
        let prefix = format!("s{seed}-");
        let missing: Vec<_> = unresolved
            .iter()
            .filter(|(session, _)| session.starts_with(&prefix))
            .collect();
        let windows = || arrived.logs.iter().filter(|log| log["kind"] == "window");
        let counted: u64 = windows().filter_map(|log| log["dropped.pending_names"].as_u64()).sum();
        if missing.len() > usize::try_from(counted).unwrap_or(usize::MAX) {
            failed.push((
                seed,
                format!(
                    "names: {} pages referenced by arrived frames were never defined, {counted} counted: {missing:?}",
                    missing.len()
                ),
            ));
        }
        let twice = defined_twice(&arrived.logs);
        if !twice.is_empty() {
            failed.push((seed, format!("names: defined more than once: {twice:?}")));
        }
        let orphans = orphan_actions(&arrived.rum);
        let lost_rum: u64 = windows().filter_map(|log| log["dropped.rum"].as_u64()).sum();
        let allowed = if arrived.whole_day { 0 } else { lost_rum };
        if u64::try_from(orphans.len()).unwrap_or(u64::MAX) > allowed {
            failed.push((
                seed,
                format!("rum: actions arrived without their view, {lost_rum} rum lines counted lost: {orphans:?}"),
            ));
        }
    }
    Ok(failed)
}

/// The (session, table, id) definitions arrived logs carry more than once.
fn defined_twice(logs: &[Value]) -> Vec<(String, &'static str, u64)> {
    let mut seen = HashSet::new();
    let mut twice = Vec::new();
    for log in logs {
        let session = log["session_id"].as_str().unwrap_or_default();
        for table in ["pages", "sites", "names"] {
            let entries = log.pointer(&format!("/names/{table}")).and_then(Value::as_array);
            for id in entries.into_iter().flatten().filter_map(|entry| entry.get(0)?.as_u64()) {
                let key = (session.to_owned(), table, id);
                if !seen.insert(key.clone()) {
                    twice.push(key);
                }
            }
        }
    }
    twice
}

/// The (session, view) pairs an arrived RUM action refers to that no arrived view event carries (D327).
fn orphan_actions(events: &[Value]) -> Vec<(String, String)> {
    let key = |event: &Value| {
        Some((
            event.pointer("/session/id")?.as_str()?.to_owned(),
            event.pointer("/view/id")?.as_str()?.to_owned(),
        ))
    };
    let views: HashSet<_> = events
        .iter()
        .filter(|event| event["type"] == "view")
        .filter_map(key)
        .collect();
    let orphans: std::collections::BTreeSet<_> = events
        .iter()
        .filter(|event| event["type"] == "action")
        .filter_map(key)
        .filter(|pair| !views.contains(pair))
        .collect();
    orphans.into_iter().collect()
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

/// Issue 901: the (session, page) pairs an arrived frame refers to that no arrived log of its session defines. Read
/// by the independent v3 decoder from the arrived blobs alone; the referee holds them to the arrived
/// `dropped.pending_names`, an upper bound on what a reader cannot resolve.
fn unresolved_pages(logs: &[Value]) -> Result<Vec<(String, u64)>, String> {
    let session = |log: &Value| log["session_id"].as_str().unwrap_or_default().to_owned();
    let defined: HashSet<(String, u64)> = logs
        .iter()
        .flat_map(|log| {
            let pages = log
                .pointer("/names/pages")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            pages
                .into_iter()
                .filter_map(move |entry| Some((session(log), entry.get(0)?.as_u64()?)))
        })
        .collect();
    let frames: Vec<(&Value, &str)> = logs
        .iter()
        .filter(|log| log["kind"] == "frames" && log["frames"].as_u64() > Some(0))
        .filter_map(|log| Some((log, log["blob"].as_str()?)))
        .collect();
    if frames.is_empty() {
        return Ok(Vec::new());
    }
    let blobs: Vec<&str> = frames.iter().map(|(_, blob)| *blob).collect();
    let decoded = testkit::decode_blobs(&blobs)?;
    let mut unresolved = std::collections::BTreeSet::new();
    for ((log, _), blob) in frames.iter().zip(decoded.as_array().into_iter().flatten()) {
        for record in blob[0].as_array().into_iter().flatten() {
            let page = u64::from(u16::from_le_bytes(testkit::read_hex(
                record.as_str().unwrap_or_default(),
                4,
            )));
            if page != 0 && !defined.contains(&(session(log), page)) {
                unresolved.insert((session(log), page));
            }
        }
    }
    Ok(unresolved.into_iter().collect())
}

/// Every seed's drawn frames and made logs are accounted exactly once at the intake, and every page an arrived
/// frame refers to is defined by an arrived log of its session or counted in `dropped.pending_names` (issue 901).
#[test]
fn every_frame_and_drop_count_arrives_exactly_once() {
    let seeds: u64 = std::env::var("GUI_TELEMETRY_CONSERVE_SEEDS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(24);
    let mut failed = Vec::new();
    let mut arrived = Vec::new();
    for seed in 1..=seeds {
        match run(seed, "conserve") {
            Ok(seed_arrived) => {
                println!(
                    "CONSERVE seed {seed} ok: {} ({} rum events)",
                    seed_arrived.steps,
                    seed_arrived.rum.len()
                );
                arrived.push(seed_arrived);
            }
            Err(e) => {
                println!("CONSERVE seed {seed} RED: {e}");
                failed.push(seed);
            }
        }
    }
    for (seed, e) in names_referee(&arrived).unwrap() {
        println!("CONSERVE seed {seed} RED: {e}");
        failed.push(seed);
    }
    assert!(failed.is_empty(), "red seeds: {failed:?}");
}

/// Class 11: the referee catches a sender that forgets a definition lost with its group after admission, counting
/// nothing (issue 901 as it was): some seed's arrived frames then refer to a page no arrived log defines.
#[test]
fn the_referee_catches_a_sender_that_forgets_lost_definitions() {
    let _broken = crate::window::broken::forget_lost_definitions();
    let caught = caught_by_names_referee("conserve-broken");
    println!("CONSERVE broken: caught on seeds {caught:?}");
    assert!(!caught.is_empty(), "no seed caught a forgotten definition");
}

/// The seeds whose arrived logs the names referee holds red.
fn caught_by_names_referee(tag: &str) -> Vec<(u64, String)> {
    let arrived: Vec<_> = (1..=24u64).filter_map(|seed| run(seed, tag).ok()).collect();
    names_referee(&arrived).unwrap()
}

/// Class 11: the referee catches a sender that offers delivered definitions again: they arrive twice.
#[test]
fn the_referee_catches_a_sender_that_offers_a_delivered_definition_again() {
    let _broken = crate::window::broken::offer_admitted_definitions();
    let caught = caught_by_names_referee("conserve-twice");
    println!("CONSERVE broken twice: caught on seeds {caught:?}");
    assert!(
        caught.iter().any(|(_, e)| e.contains("defined more than once")),
        "no seed caught a definition sent twice: {caught:?}"
    );
}

/// Class 11: the referee catches a sender that admits actions without their views (D327 broken): actions arrive
/// without their view. (A view lost after admission and not snapshotted again heals in this generator at the view's
/// end, which snapshots it anyway; `worker::reoffer`'s split case catches that sender.)
#[test]
fn the_referee_catches_a_sender_that_leaves_an_action_without_its_view() {
    let _broken = crate::rum::broken::drop_views();
    let caught = caught_by_names_referee("conserve-orphan");
    println!("CONSERVE broken orphan: caught on seeds {caught:?}");
    assert!(
        caught.iter().any(|(_, e)| e.starts_with("rum:")),
        "no seed caught an orphan action: {caught:?}"
    );
}
