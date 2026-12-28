//! TELEMETRY-DATA-LOSS (issues 901, 902): a definition or view whose carrier is lost after admission is offered
//! again; one that cannot be is counted; one delivered is never sent twice. Incidents take their D326 turn.

use std::sync::Arc;

use serde_json::{Value, json};

use super::conserve::{drain, offline_worker};
use super::{Kind, Worker};
use crate::epoch_millis;
use crate::spool::Spool;
use crate::testkit;
use crate::volume::{RECORDS_DAY_BYTES, WINDOW_NS};
use crate::window::Windows;
use gui::profile::{NameDelta, PageLabel};

fn windows_of(worker: &Worker) -> Windows {
    let decoration = crate::encode::json_len(&worker.decorate(serde_json::Map::new()));
    Windows::new(Arc::clone(&worker.counters), decoration)
}

/// Window `w` holds one frame on `page`, naming it first when `name` is given; it closes and waits in the worker.
fn close_window(worker: &mut Worker, windows: &mut Windows, w: u64, page: u16, name: Option<&'static str>) {
    if let Some(name) = name {
        windows.name(NameDelta::Page {
            id: page,
            name: PageLabel::Named(name),
        });
    }
    windows.block(
        &testkit::block(w.saturating_mul(WINDOW_NS).saturating_add(1), page, 0, 0, w),
        0,
    );
    windows.close(None, 0);
    worker.windows.extend(windows.take().0);
}

/// Every page id a names delta among `logs` defines, as often as it is defined.
fn pages_defined(logs: &[Value]) -> Vec<u64> {
    logs.iter()
        .filter_map(|log| log.pointer("/names/pages")?.as_array())
        .flatten()
        .filter_map(|entry| entry[0].as_u64())
        .collect()
}

/// Send until the spool is empty: a POST that fails in transport on a loaded machine (an answer worth a retry) is
/// tried again, as the worker's next wake would.
fn drain_all(worker: &mut Worker) {
    for _ in 0..5 {
        drain(worker);
        if worker.spool.items().is_empty() {
            return;
        }
    }
    panic!("the spool never emptied: {:?}", worker.spool.items());
}

fn spooled(worker: &Worker) -> Vec<Value> {
    worker
        .spool
        .items()
        .into_iter()
        .flat_map(|item| {
            worker
                .spool
                .claim(&item.name)
                .map(|(_, lines)| lines)
                .unwrap_or_default()
        })
        .map(|line| serde_json::from_str(&line).unwrap())
        .collect()
}

/// Class 42 (a retry that carries only part of a failed attempt's facts), class 37 (the admitted mark outlives the
/// group that justified it): page 8's only carrier is refused for good (400), so the next window defines it again;
/// page 7's carrier was delivered, so it is never defined twice.
#[test]
fn class42_a_definition_refused_with_its_group_is_offered_again_and_a_delivered_one_is_not() {
    let (mut worker, stub) = offline_worker("reoffer-refused");
    let mut windows = windows_of(&worker);
    close_window(&mut worker, &mut windows, 0, 7, Some("seven"));
    drain_all(&mut worker);
    close_window(&mut worker, &mut windows, 1, 8, Some("eight"));
    stub.answer(&[400]);
    drain_all(&mut worker);
    close_window(&mut worker, &mut windows, 2, 8, None);
    close_window(&mut worker, &mut windows, 3, 7, None);
    drain_all(&mut worker);
    let defined = pages_defined(&stub.logs());
    assert_eq!(defined.iter().filter(|&&p| p == 7).count(), 1, "{defined:?}");
    assert_eq!(defined.iter().filter(|&&p| p == 8).count(), 1, "{defined:?}");
    let referenced: Vec<_> = stub
        .logs()
        .iter()
        .filter(|l| l["kind"] == "frames" && l["frames"].as_u64() > Some(0))
        .map(|l| l["window_index"].as_u64().unwrap())
        .collect();
    assert_eq!(referenced, [0, 2, 3], "window 1 was refused");
    assert_eq!(worker.counters.take_count("pending_names"), 0);
}

/// Class 42 on the spool's path: a window group the spool evicts (retired with its counts) takes page 7's only
/// definition with it, and a later window defines it again.
#[test]
fn class42_a_definition_evicted_from_the_spool_is_offered_again() {
    assert_eq!(evicted_case("reoffer-evicted"), [7]);
}

/// Class 11: the same case catches the broken variant that forgets what an evicted group defined.
#[test]
fn class11_an_evicted_definition_forgotten_is_caught() {
    let _broken = crate::window::broken::forget_lost_definitions();
    assert!(evicted_case("reoffer-evicted-broken").is_empty());
}

/// Window 0 defines page 7 and is evicted by window 1's group; the pages window 2's spooled logs define.
fn evicted_case(name: &str) -> Vec<u64> {
    let (mut worker, _stub) = offline_worker(name);
    let mut windows = windows_of(&worker);
    close_window(&mut worker, &mut windows, 0, 7, Some("seven"));
    worker.send(true);
    let size: u64 = worker.spool.items().iter().map(|i| i.size).sum();
    assert!(size > 0);
    let dir = worker.config.directory.join("spool");
    worker.spool = Spool::new(dir, "small".to_owned(), size.saturating_mul(3) / 2);
    // Window 1's group evicts window 0's; window 2 is the next to carry names.
    close_window(&mut worker, &mut windows, 1, 7, None);
    worker.send(true);
    close_window(&mut worker, &mut windows, 2, 7, None);
    worker.send(true);
    let logs = spooled(&worker);
    assert!(logs.iter().all(|l| l["window_index"] == 2), "{logs:?}");
    pages_defined(&logs)
}

/// The count lines in the spool's carry file: what a restart finds.
fn carried(worker: &Worker) -> String {
    std::fs::read_to_string(worker.config.directory.join("spool/carry")).unwrap_or_default()
}

/// A definition lost with another run's group cannot be offered again by this one (its session is gone): it is
/// counted, so `dropped.pending_names` stays an upper bound on the ids a reader cannot resolve. The count is durable
/// with the eviction that lost it (Codex r1 finding 2): a crash right after it leaves it in the carry.
#[test]
fn a_lost_definition_of_another_session_is_counted() {
    let (mut worker, _stub) = offline_worker("reoffer-foreign");
    let line = json!({
        "kind": "window", "session_id": "an earlier run", "frames": 0,
        "names": {"pages": [[3, "x"], [4, "y"]], "sites": [[9, 0, "s", "0", "0", "a.rs:1:1"]], "names": []},
    })
    .to_string();
    let dir = worker.config.directory.join("spool");
    let cap = u64::try_from(line.len()).unwrap().saturating_add(50);
    worker.spool = Spool::new(dir, "foreign".to_owned(), cap);
    worker.spool.put(Kind::Window, std::slice::from_ref(&line), 1);
    let pad = json!({"kind": "event", "pad": "x".repeat(line.len())}).to_string();
    assert!(worker.put(Kind::Other, &[pad], 2));
    assert_eq!(worker.spool.items().len(), 1, "the earlier run's window was evicted");
    assert_eq!(
        worker.counters.take_count("pending_names"),
        0,
        "counted once, in the carry"
    );
    let carry = carried(&worker);
    assert!(carry.contains("pending_names 3\n"), "{carry:?}");
}

/// Codex r1 finding 2 on the refusal path: an earlier run's window defining page 7 is replayed and refused for good
/// (400); the worker exits at once (no `finish`). The carry a restart reads counts the definition with the refusal.
#[test]
fn class42_a_refused_definition_of_another_run_is_counted_before_a_crash() {
    let (mut worker, stub) = offline_worker("refused-foreign");
    let line = json!({
        "kind": "window", "session_id": "an earlier run", "frames": 0, "window_index": 0,
        "names": {"pages": [[7, "seven"]], "sites": [], "names": []},
    })
    .to_string();
    worker.spool.put(Kind::Window, std::slice::from_ref(&line), 1);
    stub.answer(&[400]);
    drain_all(&mut worker);
    assert!(worker.spool.items().is_empty());
    let carry = carried(&worker);
    assert!(carry.contains("rejected 1\n"), "{carry:?}");
    assert!(carry.contains("pending_names 1\n"), "{carry:?}");
}

/// Class 42 for RUM views (D327): an action and its view were admitted together and refused for good (400). The
/// next action needs its view again, so a fresh snapshot of it goes with it.
#[test]
fn class42_a_view_refused_with_its_group_is_snapshotted_again_for_the_next_action() {
    let (mut worker, stub) = offline_worker("reoffer-view");
    let head = crate::encode::Head::read(&testkit::block(1, 1, 0, 0, 1)).unwrap();
    let rum = worker.rum.as_mut().unwrap();
    rum.frame(head, || "page".into());
    rum.fixture_action();
    stub.answer_rum(&[400]);
    drain_all(&mut worker);
    assert!(stub.rum_events().is_empty());
    worker.rum.as_mut().unwrap().fixture_action();
    drain_all(&mut worker);
    let events = stub.rum_events();
    let action = events.iter().find(|e| e["type"] == "action").unwrap();
    let view = &action["view"]["id"];
    assert!(
        events.iter().any(|e| e["type"] == "view" && &e["view"]["id"] == view),
        "the action arrived without its view: {events:?}"
    );
}

/// An earlier run's window log over the hard stop whose largest field is a names table of 6,000 pages.
fn oversized_names_window() -> String {
    let pages: Vec<Value> = (0..6_000u64)
        .map(|id| json!([id, format!("page {id} {}", "n".repeat(160))]))
        .collect();
    let line = json!({
        "kind": "window", "session_id": "an earlier run", "frames": 0, "window_index": 0,
        "names": {"pages": pages, "sites": [], "names": []},
    })
    .to_string();
    assert!(line.len() > crate::volume::HARD_STOP);
    line
}

/// Codex r1 finding 3: an oversized window is repaired by cutting its names table off. The window goes on; the
/// 6,000 definitions the cut took are counted (another run's: no one can offer them again).
#[test]
fn class42_definitions_a_repair_cuts_off_a_line_are_counted() {
    let (mut worker, stub) = offline_worker("repair-names");
    worker.spool.put(Kind::Window, &[oversized_names_window()], 1);
    drain_all(&mut worker);
    let logs = stub.logs();
    assert_eq!(logs.len(), 1);
    assert!(logs[0].get("names").is_none(), "the cut took the names table");
    assert_eq!(worker.counters.take_count("cut"), 1);
    assert_eq!(worker.counters.take_count("pending_names"), 6_000);
}

/// Makes the spool folder refuse writes until dropped: a disk that refuses the rewrite of a group.
struct ReadOnly(std::path::PathBuf);

impl ReadOnly {
    fn new(dir: std::path::PathBuf) -> Self {
        let mut perms = std::fs::metadata(&dir).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&dir, perms).unwrap();
        Self(dir)
    }
}

impl Drop for ReadOnly {
    fn drop(&mut self) {
        let mut perms = std::fs::metadata(&self.0).unwrap().permissions();
        #[expect(
            clippy::permissions_set_readonly_false,
            reason = "a test gives back the folder it locked"
        )]
        perms.set_readonly(false);
        std::fs::set_permissions(&self.0, perms).unwrap();
    }
}

/// Claude r1 P2: a repair the disk refuses to write counts nothing and leaves the group whole; once the disk takes
/// it, the repair is counted once.
#[test]
fn a_repair_the_disk_refuses_counts_nothing_until_it_is_written() {
    let (mut worker, stub) = offline_worker("repair-refused");
    worker.spool.put(Kind::Window, &[oversized_names_window()], 1);
    {
        let _read_only = ReadOnly::new(worker.config.directory.join("spool"));
        worker.send(false);
        worker.finish_answers(std::time::Duration::from_secs(5));
        assert!(stub.logs().is_empty(), "nothing went");
        assert_eq!(worker.counters.take_count("cut"), 0);
        assert_eq!(worker.counters.take_count("pending_names"), 0);
    }
    drain_all(&mut worker);
    assert_eq!(stub.logs().len(), 1);
    assert_eq!(worker.counters.take_count("cut"), 1);
    assert_eq!(worker.counters.take_count("pending_names"), 6_000);
}

/// Codex r1 finding 4, Claude r1 P2: a group split at the batch whose head is refused for good (400) while the disk
/// refuses the rewrite of its rest is counted once: not at that answer, when the original stays whole, but when it
/// is tried again and its rest is written.
#[test]
fn a_refused_head_whose_rest_the_disk_refuses_is_counted_once() {
    let (mut worker, stub) = offline_worker("split-refused");
    let lines: Vec<String> = (0..1_001)
        .map(|i| json!({"kind": "event", "i": i}).to_string())
        .collect();
    worker.spool.put(Kind::Other, &lines, 1);
    stub.answer(&[400, 400, 202]);
    {
        let _read_only = ReadOnly::new(worker.config.directory.join("spool"));
        worker.send(false);
        worker.finish_answers(std::time::Duration::from_secs(5));
    }
    drain_all(&mut worker);
    assert_eq!(worker.counters.take_count("rejected"), 1_000, "the head, once");
    let delivered: Vec<_> = stub.logs().iter().map(|l| l["i"].clone()).collect();
    assert_eq!(delivered, [json!(1_000)]);
}

/// Codex r2 (item 4): a window group of 1,001 logs the disk will neither rewrite nor remove; the intake takes its
/// first 1,000 and refuses the one-frame rest for good. The refusal is not counted while the original still holds
/// the frame; after a restart, with the disk writable again, the original replays (its delivered head at least
/// once, D322) and the refusal is counted then: once in all.
#[test]
fn a_refused_rest_the_disk_cannot_remove_is_counted_once_across_a_restart() {
    let (mut worker, stub) = offline_worker("immutable-rest");
    let frames =
        |i: u64| json!({"kind": "frames", "session_id": "an earlier run", "window_index": 0, "frames": 1, "i": i});
    let lines: Vec<String> =
        std::iter::once(json!({"kind": "window", "session_id": "an earlier run", "window_index": 0}))
            .chain((0..1_000).map(frames))
            .map(|log| log.to_string())
            .collect();
    worker.spool.put(Kind::Window, &lines, 1);
    let group = worker.spool.items()[0].name.clone();
    stub.answer(&[202, 400]);
    {
        let _read_only = ReadOnly::new(worker.config.directory.join("spool"));
        worker.send(false);
        worker.finish_answers(std::time::Duration::from_secs(5));
        assert_eq!(worker.spool.items().len(), 1, "the original stays");
        assert_eq!(
            worker.counters.take_count("rejected"),
            0,
            "counted while the original holds it"
        );
        assert_eq!(worker.counters.take_count("lost_frames"), 0);
    }
    let config = worker.config.clone();
    drop(worker);
    let transport = super::Transport::new(&config).unwrap();
    let mut worker = Worker::new(
        config,
        transport,
        "restarted".into(),
        Arc::default(),
        Arc::default(),
        crate::wall::Wall::fixed(0),
    );
    // Only the replayed group is sent: the restart's own session log is not this case's.
    for item in worker.spool.items().into_iter().filter(|item| item.name != group) {
        worker.spool.remove(&item.name);
    }
    stub.answer(&[202, 400]);
    drain_all(&mut worker);
    assert_eq!(worker.counters.take_count("rejected"), 1);
    assert_eq!(worker.counters.take_count("lost_frames"), 1);
    let rest_arrived = stub.logs().iter().any(|l| l["i"] == 999);
    assert!(!rest_arrived, "the refused rest never arrives");
}

/// Every delivered action whose view the intake never got (D327): its view id.
fn orphan_actions(events: &[Value]) -> Vec<String> {
    let views: std::collections::BTreeSet<_> = events
        .iter()
        .filter(|e| e["type"] == "view")
        .filter_map(|e| e["view"]["id"].as_str())
        .collect();
    events
        .iter()
        .filter(|e| e["type"] == "action")
        .filter_map(|e| e["view"]["id"].as_str())
        .filter(|id| !views.contains(id))
        .map(str::to_owned)
        .collect()
}

/// Codex r1 finding 1 (D327, class 42): a RUM group of one view and 1,000 actions splits at the batch; the intake
/// refuses the first 1,000 lines for good (the view among them) and takes the rest. The action that goes on goes
/// with a fresh snapshot of its view.
#[test]
fn class42_a_split_rum_group_pairs_its_kept_actions_with_their_view() {
    let (worker, events) = split_rum_case("split-view");
    assert!(events.iter().any(|e| e["type"] == "action"), "the kept action went");
    assert_eq!(orphan_actions(&events), Vec::<String>::new(), "{events:?}");
    assert_eq!(
        worker.counters.take_count("rum"),
        1_000,
        "the refused lines only, nothing held back"
    );
}

/// One view and 1,000 actions on it, sent as one RUM group the batch splits; the first 1,000 lines refused for good.
fn split_rum_case(name: &str) -> (Worker, Vec<Value>) {
    let (mut worker, stub) = offline_worker(name);
    let head = crate::encode::Head::read(&testkit::block(1, 1, 0, 0, 1)).unwrap();
    let rum = worker.rum.as_mut().unwrap();
    rum.frame(head, || "page".into());
    for _ in 0..1_000 {
        rum.fixture_action();
    }
    stub.answer_rum(&[400, 202]);
    drain_all(&mut worker);
    (worker, stub.rum_events())
}

/// Class 11: the split case catches a sender that neither pairs the kept action nor snapshots the lost view again.
#[test]
fn class11_the_split_case_catches_a_sender_that_forgets_lost_views() {
    let _broken = crate::rum::broken::forget_lost_views();
    let (_, events) = split_rum_case("split-view-broken");
    assert!(!orphan_actions(&events).is_empty(), "{events:?}");
}

/// The same split of another run's group (its views are not this run's to snapshot): the kept action is held back
/// and counted in `dropped.rum`, never delivered without its view.
#[test]
fn class42_a_split_rum_group_of_another_run_holds_back_its_orphaned_actions() {
    let (mut worker, stub) = offline_worker("split-view-foreign");
    let application = worker.config.rum_application.clone().unwrap();
    let event = |kind: &str| {
        json!({
            "type": kind, "date": 2, "application": {"id": application},
            "session": {"id": "an earlier run", "type": "user"}, "view": {"id": "v0", "name": "page"},
        })
        .to_string()
    };
    let lines: Vec<String> = std::iter::once(event("view"))
        .chain((0..1_000).map(|_| event("action")))
        .collect();
    worker.spool.put(Kind::Rum, &lines, 1);
    stub.answer_rum(&[400, 202]);
    drain_all(&mut worker);
    let events = stub.rum_events();
    assert_eq!(orphan_actions(&events), Vec::<String>::new(), "{events:?}");
    assert_eq!(
        worker.counters.take_count("rum"),
        1_001,
        "1,000 refused and 1 held back"
    );
}

/// D574: once records have taken their part of the day, with room left for one profile, the profile goes and the frames
/// are counted; a recorder incident and the app's own log go from the reserve.
#[test]
fn incidents_and_app_logs_go_when_the_day_of_the_records_is_spent() {
    let (mut worker, _stub) = offline_worker("incident-order");
    let reports = worker.config.directory.join("reports");
    std::fs::create_dir_all(&reports).unwrap();
    std::fs::write(
        reports.join("gui-field-1.log"),
        "gui 0.1 -\n3.0 incident panic 00ab frame 3 site Click\n",
    )
    .unwrap();
    worker.incidents = Some(crate::incidents::Incidents::new(reports));
    let mut windows = windows_of(&worker);
    close_window(&mut worker, &mut windows, 0, 0, None);
    let profile = crate::encode::json_len(&worker.decorate(worker.windows[0].logs[0].clone()));
    let room = u64::try_from(profile).unwrap().saturating_add(100);
    let volume = worker.config.directory.join("spool/volume");
    std::fs::write(
        volume,
        format!("{} {}\n", epoch_millis() / 86_400_000, RECORDS_DAY_BYTES - room),
    )
    .unwrap();
    // One wake: windows closed, incidents looked for, then the send.
    worker.collect_incidents();
    worker.events.push(super::base("log", "app log"));
    worker.send(true);
    let logs = spooled(&worker);
    assert!(
        logs.iter().any(|l| l["kind"] == "window"),
        "the profile went first: {logs:?}"
    );
    assert!(logs.iter().any(|l| l["kind"] == "incident"), "{logs:?}");
    assert!(logs.iter().any(|l| l["kind"] == "log"), "{logs:?}");
    assert!(!logs.iter().any(|l| l["kind"] == "frames"), "{logs:?}");
    assert_eq!(worker.counters.take_count("volume"), 1, "the frames log");
}

/// Codex r1 finding 5 (issue 902): the reports folder attached twice before one send (two attaches queued while the
/// worker waited) stages its incident once, and the incident is spooled once.
#[test]
fn an_incident_attached_twice_in_one_wake_is_spooled_once() {
    let (mut worker, _stub) = offline_worker("incident-twice");
    let reports = worker.config.directory.join("reports");
    std::fs::create_dir_all(&reports).unwrap();
    std::fs::write(
        reports.join("gui-field-1.log"),
        "gui 0.1 -\n3.0 incident panic 00ab frame 3 site Click\n",
    )
    .unwrap();
    worker.take(super::Message::Directory(reports.clone()));
    worker.take(super::Message::Directory(reports));
    worker.send(true);
    let incidents = spooled(&worker).iter().filter(|l| l["kind"] == "incident").count();
    assert_eq!(incidents, 1);
}

/// Issue 1078 end to end (Codex r1's repro, class 25): a worker spooling logs while another thread of the app
/// spawns children drops none as volume far below the cap, and keeps every group on disk, none in memory.
#[test]
fn class25_a_worker_beside_a_spawning_thread_drops_no_log() {
    let (mut worker, _stub) = offline_worker("spawning-worker");
    testkit::while_spawning(|| {
        for i in 0..1_000u64 {
            let Value::Object(log) = json!({"kind": "event", "i": i}) else {
                unreachable!()
            };
            worker.spool_logs(Kind::Other, vec![log]);
        }
    });
    assert_eq!(worker.counters.take_count("volume"), 0, "logs dropped as volume");
    let on_disk = std::fs::read_dir(worker.config.directory.join("spool"))
        .unwrap()
        .filter(|entry| {
            entry
                .as_ref()
                .is_ok_and(|e| e.file_name().to_string_lossy().ends_with(".jsonl"))
        })
        .count();
    assert_eq!(on_disk, 1_000, "groups kept only in memory");
}
