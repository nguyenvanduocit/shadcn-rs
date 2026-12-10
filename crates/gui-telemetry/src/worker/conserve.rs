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
            0,
        );
        worker.send(false);
        let start = posts.recv().unwrap();
        checkpoint("startup");
        let mut w = Windows::new(0, counters, 200);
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
            let window = posts.recv().unwrap();
            assert!(
                worker
                    .flight
                    .as_ref()
                    .unwrap()
                    .lines
                    .iter()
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
        let mut worker = Worker::new(config, transport, session, Arc::clone(&counters), Arc::default(), 0);
        made.logs = made.logs.saturating_add(1);
        if !clean && rng.below(3) == 0 {
            let cap = rng.below(200_000).saturating_add(20_000);
            worker.spool = Spool::new(spool_dir.clone(), format!("{r}"), cap);
            steps.push(format!("run {r}: spool cap {cap}"));
        }
        let decoration = crate::encode::json_len(&worker.decorate(Map::new()));
        let mut windows = Windows::new(0, Arc::clone(&counters), decoration);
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
        assert!(worker.flight.is_none(), "the scripted intake never answered");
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
