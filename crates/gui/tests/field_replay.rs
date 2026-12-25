use gui::div;
use gui::field::{Replayed, replay};
use gui::field::{Stuck, Trial, Watch, replay_with_watch};
use gui::prelude::*;

const HEADER: &str = "gui-input-log 3\nplatform other\nwindow 100 100 1\nseed 0\nwall 1234\n";
const RECORDED_HEADER: &str = "gui-input-log 4\nplatform other\nwindow 100 100 1\nseed 0\nwall 1234\n";

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

#[test]
fn field_replay_frames_have_flat_live_heap() {
    use std::fmt::Write as _;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    if !in_isolated_process("field_replay_frames_have_flat_live_heap") {
        return;
    }
    for (hover, late) in [(false, false), (true, false), (false, true)] {
        let mut log = format!("{RECORDED_HEADER}0 obs turn\n0 resize 100 100 1\n0 obs grant 0\n0 obs commit\n");
        for draw in 1..=2048 {
            writeln!(log, "{draw} obs drawn {draw} {draw}").expect("draw");
            if hover {
                writeln!(log, "{draw} obs hover {draw}").expect("hover");
            }
            if draw == 1024 || draw == 2048 {
                writeln!(log, "{draw} obs turn").expect("sampling turn");
            }
        }
        if late {
            for draw in 1..=2048 {
                writeln!(log, "2049 obs seen {draw}\n{draw} move 50 50").expect("late input");
            }
        }
        let samples = Arc::new([AtomicU64::new(0), AtomicU64::new(0)]);
        let probe = samples.clone();
        let outcome = replay(&log, move || {
            for (i, delay) in [1024, 2048].into_iter().enumerate() {
                let probe = probe.clone();
                gui::clock::after(std::time::Duration::from_millis(delay), move || {
                    probe[i].store(gui::heap::now().expect("counting allocator").live, Ordering::Relaxed);
                });
            }
            || div().size(100.0).into_element()
        });
        assert_eq!(outcome, Replayed::Clean);
        let [half, end] = samples.each_ref().map(|n| n.load(Ordering::Relaxed));
        assert!(half > 0 && end > 0);
        println!("field replay live bytes at draws 1024 and 2048 (hover={hover}, late={late}): {half}, {end}");
        assert!(
            end.saturating_sub(half) <= 1024,
            "retained heap grew from {half} to {end}"
        );
    }
}

#[test]
fn field_replay_frames_route_late_input_and_hover_after_restart() {
    use std::fmt::Write as _;
    use std::sync::{Arc, Mutex};

    let play = |log: &str| {
        let clicks = Arc::new(Mutex::new(Vec::new()));
        let trace = Arc::clone(&clicks);
        let outcome = replay(log, move || {
            move || {
                let trace = Arc::clone(&trace);
                div()
                    .size(100.0)
                    .on_click(move |_| {
                        trace.lock().unwrap().push(gui::clock::current_nanos());
                    })
                    .into_element()
            }
        });
        assert_eq!(outcome, Replayed::Clean);
        clicks.lock().unwrap().clone()
    };
    gui::testing::run_seeded(4, &[], |seed| {
        let mut rng = gui::testing::Rng::new(seed);
        let mut log = format!(
            "{RECORDED_HEADER}0 obs turn\n0 obs uncommitted\n0 obs drawn 1 0\n0 resize 100 100 1\n\
         0 obs grant 0\n0 obs commit\n1 obs drawn 2 1\n1 obs seen 1\n"
        );
        let mut live = gui::compositor::Compositor::new(gui::text::Glyphs::for_os());
        let mut at = 0;
        for n in 1..=100 {
            if n == 2 {
                at = 1;
            }
            if n >= 3 {
                at += 1 + rng.below(9);
                writeln!(log, "{at} obs drawn {n} {at}").unwrap();
            }
            live.compose(at * 1_000_000);
            if (3..99).contains(&n) && rng.below(4) == 0 {
                writeln!(log, "{at} obs present-pending {n}").unwrap();
            } else {
                live.did_present();
            }
        }
        // Resize fallback blits the same presentation across later vblanks.
        // Even a failed blit must leave the earlier successful draw hittable.
        for later in at + 1..=at + 70 {
            writeln!(log, "{later} obs drawn 100 {later}\n{later} obs present-pending 100").unwrap();
            live.tick(later * 1_000_000);
        }
        // The sticky selection still names the empty window after the live
        // timeline has aged out the corresponding draw.
        log.push_str("1100 obs turn\n2 move 50 50\n2 down\n2 up\n1100 obs hover 99\n");
        assert!(play(&log).is_empty());
        // Resolve the same producer stamps on the live timeline. The idle hover
        // carries its own selection independently of the most recent input.
        let timeline = live.timeline();
        let mut expected = Vec::new();
        for i in 0..32u64 {
            let turn = 1101 + i;
            let stamp = match i % 3 {
                0 => 1,
                1 => at,
                _ => rng.below(at),
            };
            let seen = timeline.seen_at(stamp * 1_000_000);
            let gui::compositor::Seen::Frame(frame) = seen else {
                panic!("expected a numbered presentation");
            };
            writeln!(
                log,
                "{turn} obs turn\n{turn} obs seen {frame}\n{stamp} move 50 50\n{stamp} down\n{stamp} up\n{turn} obs hover 99"
            )
            .unwrap();
            if matches!(timeline.resolve(seen), gui::compositor::Shown::Frame(_)) {
                expected.push(turn * 1_000_000);
            }
        }
        assert_eq!(play(&log), expected);
        assert_eq!(play(&log), expected);
    });
}

fn short_watch() -> Watch {
    Watch {
        window: std::time::Duration::from_millis(300),
        backstop: std::time::Duration::from_secs(30),
    }
}

fn assert_short_stall(stall: std::time::Duration) {
    let window = short_watch().window;
    // A late wake can contribute at most two 100 ms ticks.
    let limit = window.saturating_add(std::time::Duration::from_millis(200));
    assert!(
        (window..=limit).contains(&stall),
        "expected {window:?}–{limit:?} of credited stall, got {stall:?}"
    );
}

struct Spinners {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    workers: Vec<std::thread::JoinHandle<()>>,
}

impl Spinners {
    fn start() -> Self {
        use std::sync::{Arc, atomic::Ordering};
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cpus = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
        let workers = (0..cpus.saturating_mul(2))
            .map(|_| {
                let stop = Arc::clone(&stop);
                std::thread::spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        std::hint::spin_loop();
                    }
                })
            })
            .collect();
        Self { stop, workers }
    }
}

impl Drop for Spinners {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        for worker in self.workers.drain(..) {
            worker.join().ok();
        }
    }
}

#[test]
fn correct_replays_under_cpu_contention_are_clean() {
    use std::time::Duration;
    if !in_isolated_process("correct_replays_under_cpu_contention_are_clean") {
        return;
    }
    let _spinners = Spinners::start();
    let threads: Vec<_> = (0..8)
        .map(|_| {
            std::thread::spawn(|| {
                let log = format!("{HEADER}0 move 10 10\n46 down\n47 up\n");
                replay_with_watch(
                    &log,
                    Watch {
                        window: Duration::from_secs(10),
                        backstop: Duration::from_secs(120),
                    },
                    || {},
                    || || div().into_element(),
                )
            })
        })
        .collect();
    let mut max = [Duration::ZERO; 4];
    for thread in threads {
        let (outcome, stalls) = thread.join().expect("replay thread");
        assert_eq!(outcome, Replayed::Clean);
        for (max, stall) in max.iter_mut().zip(stalls) {
            *max = (*max).max(stall);
        }
    }
    let (outcome, _) = replay_with_watch(
        HEADER,
        short_watch(),
        || std::thread::sleep(Duration::from_millis(800)),
        || || div().into_element(),
    );
    assert_eq!(outcome, Replayed::Clean);
    println!("maximum credited stalls [engine, setup, line, mail]: {max:?}");
}

#[test]
fn parked_setup_is_hung_in_setup() {
    use std::time::Duration;
    let watch = Watch {
        window: Duration::from_millis(300),
        backstop: Duration::from_secs(30),
    };
    let (outcome, _) = replay_with_watch(
        HEADER,
        watch,
        || {},
        || {
            std::thread::park();
            || div().into_element()
        },
    );
    assert!(matches!(
        outcome,
        Replayed::Hung {
            frame: 0,
            at: Stuck::Setup,
            ..
        }
    ));
}

#[test]
fn parked_first_render_is_hung_in_setup() {
    let (outcome, _) = replay_with_watch(
        HEADER,
        short_watch(),
        || {},
        || {
            || loop {
                std::thread::park();
            }
        },
    );
    assert!(matches!(
        outcome,
        Replayed::Hung {
            frame: 0,
            at: Stuck::Setup,
            ..
        }
    ));
}

#[test]
fn spinning_handler_is_hung_in_turn() {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    let stop = Arc::new(AtomicBool::new(false));
    let worker = Arc::clone(&stop);
    let log = format!("{HEADER}0 move 10 10\n1 down\n2 up\n");
    let (outcome, [_, _, turn, _]) = replay_with_watch(
        &log,
        short_watch(),
        || {},
        move || {
            move || {
                let stop = Arc::clone(&worker);
                div()
                    .size(100.0)
                    .on_click(move |_| {
                        while !stop.load(Ordering::Relaxed) {
                            std::hint::spin_loop();
                        }
                    })
                    .into_element()
            }
        },
    );
    stop.store(true, Ordering::Relaxed);
    assert_eq!(
        outcome,
        Replayed::Hung {
            frame: 2,
            line: 8,
            at: Stuck::Turn
        }
    );
    assert_short_stall(turn);
}

#[test]
fn self_rescheduling_timer_is_hung() {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    fn arm(stop: Arc<AtomicBool>) {
        gui::clock::after(std::time::Duration::ZERO, move || {
            if !stop.load(Ordering::Relaxed) {
                arm(Arc::clone(&stop));
            }
        });
    }
    let stop = Arc::new(AtomicBool::new(false));
    let running = Arc::clone(&stop);
    let log = format!("{HEADER}1 move 10 10\n");
    let (outcome, _) = replay_with_watch(
        &log,
        short_watch(),
        || {},
        move || {
            arm(running);
            || div().into_element()
        },
    );
    stop.store(true, Ordering::Relaxed);
    assert!(
        matches!(
            outcome,
            Replayed::Hung {
                line: 6,
                at: Stuck::Turn,
                ..
            }
        ),
        "{outcome:?}"
    );
}

#[test]
fn engine_stall_past_backstop_is_starved() {
    use std::time::Duration;
    let watch = Watch {
        window: Duration::from_millis(300),
        backstop: Duration::from_millis(500),
    };
    let (outcome, _) = replay_with_watch(
        HEADER,
        watch,
        || std::thread::sleep(Duration::from_secs(1)),
        || || div().into_element(),
    );
    assert!(matches!(outcome, Replayed::Starved { frame: 0, line: 0, .. }));
}

#[test]
fn persistently_unresolved_minimization_fails() {
    let result = gui::field::minimize(HEADER, |_| Trial::Unresolved("fixture".into()));
    assert_eq!(result.expect_err("unresolved").trial, 1);
}

#[test]
fn slow_trial_is_unresolved_not_absent() {
    let log = format!("{HEADER}0 move 10 10\n0 obs grant\n1 down\n");
    let resolved = |candidate: &str| {
        if candidate.contains(" down") {
            Trial::Reproduced
        } else {
            Trial::Other
        }
    };
    let expected = gui::field::minimize(&log, resolved).expect("resolved minimum");
    let mut count = 0;
    let actual = gui::field::minimize(&log, |candidate| {
        count += 1;
        if count == 1 {
            Trial::Unresolved("slow probe".into())
        } else {
            resolved(candidate)
        }
    })
    .expect("retry resolved");
    assert_eq!(actual, expected);
    assert!(count > 1);
}

// A separate process gives live captures their own origin and keeps the
// contention fixture's spinners out of the harness process.
#[expect(clippy::expect_used, reason = "an isolated fixture must run its test process")]
fn in_isolated_process(name: &str) -> bool {
    const FIXTURE: &str = "GUI_FIELD_ISOLATED_TEST";
    if std::env::var(FIXTURE).as_deref() == Ok(name) {
        return true;
    }
    let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args(["--exact", name, "--show-output"])
        .env(FIXTURE, name)
        .output()
        .expect("run isolated fixture");
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    print!("{}", String::from_utf8_lossy(&output.stdout));
    false
}

#[test]
fn damaged_incident_reports_its_line() {
    let text = format!("{HEADER}5 incident panic deadbeef\n");
    assert!(
        gui::compositor::input_log::InputLog::parse(&text)
            .unwrap_err()
            .contains("line 6")
    );
}

#[test]
fn foreign_environment_is_context_for_divergence() {
    let text = format!("{HEADER}env 0000000000000000\n");
    assert_eq!(replay(&text, || || div().into_element()), Replayed::Clean);
    let text = format!("{RECORDED_HEADER}env 0000000000000000\n0 obs turn\n0 obs frame 7 0000000000000042\n");
    assert!(matches!(replay(&text, || || div().into_element()),
        Replayed::Diverged { frame: 7, why, .. } if why.contains("env differs")));
}

fn timer_page(delay: u64) -> impl Fn() -> gui::Element + Clone {
    #[expect(clippy::panic, reason = "intentional timer fault in the replay fixture")]
    let _timer = gui::clock::after(std::time::Duration::from_millis(delay), || panic!("timer fixture"));
    || div().into_element()
}

#[test]
fn timed_incident_uses_the_last_turn_before_its_position() {
    let mut rng = gui::testing::Rng::new(24);
    for _ in 0..3 {
        let due = 40 + rng.below(20);
        let after_due = due + 1;
        let next = after_due + 1;
        let setup = move || timer_page(due);
        let prefix = format!("{RECORDED_HEADER}0 obs turn\n0 obs turn\n0 obs grant 0\n0 obs commit\n");
        let control = format!("{prefix}{after_due} obs turn\n");
        let Replayed::Diverged { why, .. } = replay(&control, setup) else {
            panic!("the control must observe the timer panic");
        };
        let signature = why.strip_prefix("unexpected incident ").expect("timer signature");
        let at_end = format!("{control}{next} incident panic {signature} frame 1\nend clean\n");
        assert!(matches!(replay(&at_end, setup), Replayed::Reproduced { line: 11, .. }));
        let after = format!("{control}{next} incident panic {signature} frame 1\n{next} move 10 10\n");
        assert!(matches!(replay(&after, setup), Replayed::Reproduced { line: 11, .. }));
        let early = format!("{prefix}5 incident panic {signature} frame 1\n{after_due} move 10 10\n");
        let round_trip = gui::compositor::input_log::InputLog::parse(&early)
            .expect("timed log")
            .write();
        assert!(
            matches!(replay(&round_trip, setup), Replayed::Diverged { frame: 1, why, .. } if why.contains("recorded position"))
        );
        assert!(matches!(
            replay(&early, setup),
            Replayed::Diverged { frame: 1, line: 10, .. }
        ));
    }
}

#[test]
fn header_is_installed_before_setup() {
    assert_eq!(
        replay(HEADER, || {
            assert_eq!(gui::random::next_u64(), 0xe220_a839_7b1d_cdaf);
            assert_eq!(
                gui::clock::wall_time(),
                std::time::UNIX_EPOCH + std::time::Duration::from_nanos(1234)
            );
            || div().into_element()
        }),
        Replayed::Clean
    );
}

#[test]
fn digest_mismatch_names_the_frame_and_line() {
    let log = format!("{RECORDED_HEADER}0 obs turn\n0 obs turn\n0 obs grant 0\n0 obs frame 1 000000000000002a\n");
    assert!(matches!(
        replay(&log, || || div().into_element()),
        Replayed::Diverged { frame: 1, line: 9, .. }
    ));
}

#[test]
fn digest_without_a_grant_names_the_missing_frame() {
    let log = format!("{RECORDED_HEADER}0 obs turn\n0 obs frame 7 0000000000000042\n");
    assert!(matches!(
        replay(&log, || || div().into_element()),
        Replayed::Diverged {frame: 7, line: 7, why} if why.contains("no replay digest")
    ));
}

#[test]
fn absent_mail_names_the_address() {
    let log = format!("{RECORDED_HEADER}0 obs turn\n0 obs turn\n0 obs mail 42 3\n");
    let result = replay(&log, || || div().into_element());
    assert!(matches!(result, Replayed::Diverged { why, .. } if why.contains("mail 42 3")));
}

fn silent_page(send: bool) -> impl Fn() -> gui::Element + Clone {
    let more = gui::Signal::new(false);
    let mailbox = gui::mailbox::mailbox(move |()| more.set(true));
    let first = std::cell::Cell::new(send);
    move || {
        if first.replace(false) {
            mailbox.send(()).ok();
        }
        div()
            .size(100.0)
            .child(div().size(10.0))
            .child(gui::component::show(move || more.get(), || div().size(20.0)))
            .into_element()
    }
}

#[test]
fn silent_job_is_hung_in_mail() {
    use gui::compositor::input_log::{InputLog, Observation};
    if !in_isolated_process("silent_job_is_hung_in_mail") {
        return;
    }
    let log = record_digests("silent", || silent_page(true), 2);
    assert!(log.contains(" obs mail "), "{log}");
    let expected = InputLog::parse(&log)
        .expect("record")
        .observed
        .into_iter()
        .find_map(|line| {
            if let Observation::Mail(site, nth) = line.what {
                Some(Stuck::Mail { site, nth })
            } else {
                None
            }
        })
        .expect("mail address");
    let (result, [_, _, _, mail]) = replay_with_watch(&log, short_watch(), || {}, || silent_page(false));
    assert!(
        matches!(result, Replayed::Hung { at, .. } if at == expected),
        "{result:?}"
    );
    assert_short_stall(mail);
}

#[test]
fn parked_handler_is_hung_in_turn() {
    use std::time::Instant;
    let log = format!("{HEADER}0 move 10 10\n1 down\n2 up\n");
    let (entered, started) = std::sync::mpsc::sync_channel(1);
    let (result, [_, _, turn, _]) = replay_with_watch(
        &log,
        short_watch(),
        || {},
        move || {
            move || {
                div()
                    .size(100.0)
                    .on_click(move |_| {
                        entered.send(Instant::now()).ok();
                        loop {
                            std::thread::park();
                        }
                    })
                    .into_element()
            }
        },
    );
    assert_eq!(
        result,
        Replayed::Hung {
            frame: 2,
            line: 8,
            at: Stuck::Turn
        }
    );
    // The verdict came from the 300 ms window, not the backstop: the
    // watchdog's credited stall says so whatever the load (D380). The wall
    // time from the handler's start is recorded, not asserted (D114).
    assert_short_stall(turn);
    let elapsed = started.try_recv().expect("handler started").elapsed();
    eprintln!("parked handler: {elapsed:?} from its start to the verdict");
}

#[test]
fn a_replay_queued_behind_a_hung_handler_gets_its_own_budget() {
    use std::time::Duration;
    let (entered, started) = std::sync::mpsc::sync_channel(1);
    let stalled = std::thread::spawn(move || {
        let log = format!("{HEADER}0 move 10 10\n1 down\n2 up\n");
        let completed = entered.clone();
        let (result, _) = replay_with_watch(
            &log,
            Watch {
                window: Duration::from_millis(650),
                backstop: Duration::from_secs(30),
            },
            || {},
            move || {
                move || {
                    div()
                        .size(100.0)
                        .on_click(move |_| {
                            entered.try_send(true).ok();
                            loop {
                                std::thread::park();
                            }
                        })
                        .into_element()
                }
            },
        );
        completed.try_send(false).ok();
        result
    });
    assert!(
        started.recv().expect("handler notification"),
        "watchdog returned before the handler started: {:?}",
        stalled.join()
    );
    std::thread::sleep(Duration::from_millis(200));
    let fixed = replay(HEADER, || {
        // Longer than the budget that would remain if queueing counted.
        std::thread::sleep(Duration::from_millis(500));
        || div().into_element()
    });
    assert_eq!(
        stalled.join().expect("watchdog"),
        Replayed::Hung {
            frame: 2,
            line: 8,
            at: Stuck::Turn
        }
    );
    assert_eq!(fixed, Replayed::Clean);
}

/// Issue 144's case, written by the log's own writer in the format it
/// writes now: a recording cut right after frame 2's digest, whose grant
/// (10 ms) comes before frame 1's present (20 ms). A turn sample precedes
/// the setup and each UI step, as a recording has them (ADR-0050).
#[expect(clippy::expect_used, reason = "the recorded header is a constant")]
fn cut_after_digest() -> gui::compositor::input_log::InputLog {
    use gui::compositor::input_log::{Event, InputLog, Observation, Observed, Stamped, Told};
    let ms = |t: u32| f64::from(t) / 1000.0;
    let resize = |t, size| Stamped {
        at: ms(t),
        event: Event::Told(Told::Resized { size, scale: 1.0 }),
    };
    let seen = |after, t, what| Observed { after, at: ms(t), what };
    let mut log = InputLog::parse(RECORDED_HEADER).expect("the recorded header");
    log.events = vec![resize(0, (100, 100)), resize(6, (160, 110))];
    log.observed = vec![
        seen(0, 0, Observation::Turn),
        seen(0, 0, Observation::Turn),
        seen(1, 1, Observation::Turn),
        seen(1, 1, Observation::Grant(Some(ms(20)))),
        seen(1, 2, Observation::Committed),
        seen(1, 5, Observation::Drawn(1, Some(ms(20)))),
        seen(1, 6, Observation::Turn),
        seen(2, 10, Observation::Turn),
        seen(2, 10, Observation::Grant(Some(ms(30)))),
        seen(2, 11, Observation::Frame(2, 0xd51c_70d1_4cec_1046)),
    ];
    log
}

fn cut_after_digest_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/field_generated/cut-after-digest.log")
}

#[test]
fn the_cut_after_digest_log_is_as_generated() {
    let generated = cut_after_digest().write();
    assert!(
        include_str!("field_generated/cut-after-digest.log") == generated,
        "cut-after-digest.log differs from what its writer writes now: run \
         `cargo test -p gui --test field_replay write_cut_after_digest_log -- --ignored`\n{generated}"
    );
}

#[test]
#[ignore = "writes tests/field_generated/cut-after-digest.log"]
fn write_cut_after_digest_log() {
    std::fs::write(cut_after_digest_path(), cut_after_digest().write()).expect("written");
}

#[test]
fn a_log_cut_after_the_digest_keeps_the_last_present_time() {
    let log = include_str!("field_generated/cut-after-digest.log");
    let outcome = replay(log, || {
        || {
            div()
                .size(gui::pct(100.0))
                .child(div().width(gui::pct(75.0)).height(30.0))
                .into_element()
        }
    });
    assert_eq!(outcome, Replayed::Clean);
}

type JobSample = (u64, std::time::Duration, std::time::SystemTime);

#[expect(
    clippy::expect_used,
    reason = "the fixture must observe the worker draw before the first frame"
)]
fn origin_job(report: impl FnOnce(JobSample)) -> impl Fn() -> gui::Element + Clone {
    let (send, recv) = std::sync::mpsc::sync_channel(1);
    let task = gui::spawn(
        move |_| {
            send.send((
                gui::random::next_u64(),
                gui::clock::current_time(),
                gui::clock::wall_time(),
            ))
            .ok();
        },
        |()| {},
    );
    report(
        recv.recv_timeout(std::time::Duration::from_secs(3))
            .expect("worker sample"),
    );
    move || {
        let _kept = &task;
        div().into_element()
    }
}

#[test]
fn worker_origin_matches_live_across_replay_processes() {
    if std::env::var_os("GUI_FIELD_ORIGIN_CHILD").is_some() {
        gui::run(
            "origin",
            || {
                origin_job(|(draw, time, wall)| {
                    let wall = wall.duration_since(std::time::UNIX_EPOCH).expect("wall").as_nanos();
                    println!("job {draw:016x} {} {wall}", time.as_nanos());
                })
            },
            gui::RunOptions::default(),
        );
    }
    if !in_isolated_process("worker_origin_matches_live_across_replay_processes") {
        return;
    }
    let (send, recv) = std::sync::mpsc::sync_channel(1);
    let log = record_digests(
        "origin",
        move || origin_job(move |sample| send.send(sample).expect("sample")),
        1,
    );
    let (live, ..) = recv.try_recv().expect("live sample");
    let wall = log
        .lines()
        .find_map(|line| line.strip_prefix("wall "))
        .expect("recorded epoch")
        .parse::<u128>()
        .expect("epoch in nanoseconds");
    let start = log.lines().find_map(logged_turn_time).expect("setup turn");
    let expected_wall = wall + u128::from(start);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-origin-{}.log", std::process::id()));
    std::fs::write(&path, &log).expect("recorded fixture");
    for _ in 0..2 {
        let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
            .args([
                "--exact",
                "worker_origin_matches_live_across_replay_processes",
                "--nocapture",
            ])
            .env("GUI_REPLAY", &path)
            .env("GUI_FIELD_ORIGIN_CHILD", "1")
            .output()
            .expect("replay child");
        let observed = String::from_utf8(output.stdout).expect("worker output");
        assert!(
            output.status.success() && observed.contains(&format!("job {live:016x} {start} {expected_wall}")),
            "{observed}\n{log}"
        );
    }
    std::fs::remove_file(path).expect("fixture");
}

#[expect(clippy::expect_used, reason = "recording a test fixture must succeed")]
fn record_digests<C: Fn() -> gui::Element + Clone + 'static>(
    tag: &str,
    setup: impl FnOnce() -> C + Send + 'static,
    frame: u64,
) -> String {
    use std::time::{Duration, Instant};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-replay-{tag}-{}", std::process::id()));
    let app = gui::offscreen(
        setup,
        gui::RunOptions::default().field(Some(gui::field::FieldConfig::new(&dir, gui::field::app!()))),
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .expect("window");
    let observation = format!(" obs frame {frame} ");
    let start = Instant::now();
    let text = loop {
        let log = std::fs::read_dir(&dir)
            .expect("session directory")
            .flatten()
            .filter_map(|entry| std::fs::read_to_string(entry.path()).ok())
            .find(|text| text.contains(&observation));
        if let Some(text) = log {
            let at = text.find(&observation).expect("digest");
            if let Some(end) = text[at..].find('\n') {
                break text[..at.saturating_add(end).saturating_add(1)].to_owned();
            }
        }
        assert!(start.elapsed() < Duration::from_secs(5), "frame {frame} did not record");
        std::thread::sleep(Duration::from_millis(5));
    };
    drop(app);
    std::fs::remove_dir_all(dir).expect("fixture");
    text
}

fn rows(more: bool) -> gui::Element {
    let root = div().size(100.0).child(div().size(10.0));
    if more {
        root.child(div().size(20.0)).into_element()
    } else {
        root.into_element()
    }
}

type TurnTrace = std::sync::Arc<std::sync::Mutex<Vec<(&'static str, u64)>>>;

#[expect(clippy::expect_used, reason = "the test records callback times")]
fn turn_stamp(trace: &TurnTrace, name: &'static str) {
    trace
        .lock()
        .expect("callback trace")
        .push((name, gui::clock::current_nanos()));
}

fn delayed_click_page(trace: TurnTrace) -> impl Fn() -> gui::Element + Clone {
    use std::time::Duration;

    turn_stamp(&trace, "setup");
    let first = std::rc::Rc::new(std::cell::Cell::new(true));
    let transition = gui::Signal::new(false);
    let expanded = gui::Signal::new(false);
    move || {
        let trace = trace.clone();
        let first = first.clone();
        div()
            .size(100.0)
            .border(1.0)
            .border_color(gui::Color::WHITE)
            .duration_ms(400.0)
            .transition(Properties::BORDER_COLOR)
            .on_click(move |_| {
                if first.replace(false) {
                    turn_stamp(&trace, "first click");
                    std::thread::sleep(Duration::from_millis(40));
                } else {
                    turn_stamp(&trace, "second click");
                    transition.set(true);
                    let trace = trace.clone();
                    gui::clock::after(Duration::from_millis(40), move || {
                        turn_stamp(&trace, "timer");
                        expanded.set(true);
                    });
                }
            })
            .child(gui::component::show(move || expanded.get(), || div().size(20.0)))
            .into_element()
            .restyle(move |style| style.when(transition.get(), |style| style.border_color(gui::Color::BLACK)))
    }
}

fn await_turn_fixture(ready: impl Fn() -> bool) {
    use std::time::{Duration, Instant};
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(10), "UI turn fixture timed out");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn delayed_click_replays_exact_callback_times() {
    use gui::compositor::input_log::Event;
    use std::sync::{Arc, mpsc};
    use std::time::Duration;

    if !in_isolated_process("delayed_click_replays_exact_callback_times") {
        return;
    }
    let live = TurnTrace::default();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-replay-turn-{}", std::process::id()));
    let _cleanup = CaptureDir(&dir);
    let (send, recv) = mpsc::sync_channel(1);
    let options = gui::RunOptions::default()
        .field(Some(gui::field::FieldConfig::new(&dir, gui::field::app!())))
        .on_frame(Some(gui::app::FrameObserver::new({
            let live = live.clone();
            move |report| {
                if live.lock().expect("live trace").len() == 4 {
                    send.try_send(report.number).ok();
                }
            }
        })));
    let mut app = gui::offscreen(
        {
            let live = live.clone();
            move || delayed_click_page(live)
        },
        options,
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .expect("offscreen window");
    await_turn_fixture(|| app.presented().commit > 0);
    app.send(Event::Moved(30.0, 30.0));
    for _ in 0..2 {
        app.send(Event::Primary(true));
        app.send(Event::Primary(false));
    }
    let frame = recv.recv_timeout(Duration::from_secs(5)).expect("frame after timer");
    let observation = format!(" obs frame {frame} ");
    let cutoff = || {
        std::fs::read_dir(&dir).ok()?.flatten().find_map(|file| {
            let log = std::fs::read_to_string(file.path()).ok()?;
            let at = log.find(&observation)?;
            let end = log[at..].find('\n')?;
            Some(log[..at + end + 1].to_owned())
        })
    };
    await_turn_fixture(|| cutoff().is_some());
    let log = cutoff().expect("log through the frame after the timer");
    drop(app);
    let replayed = TurnTrace::default();
    let result = replay(&log, {
        let replayed = Arc::clone(&replayed);
        move || delayed_click_page(replayed)
    });
    let live = live.lock().expect("live trace");
    let replayed = replayed.lock().expect("replay trace");
    assert_eq!(
        (result, replayed.as_slice()),
        (Replayed::Clean, live.as_slice()),
        "{log}"
    );
}

#[test]
fn input_turn_reads_one_time_with_telemetry_off() {
    use gui::compositor::input_log::Event;
    use std::sync::mpsc;
    use std::time::Duration;

    if !in_isolated_process("input_turn_reads_one_time_with_telemetry_off") {
        return;
    }
    let (send, recv) = mpsc::channel();
    let mut app = gui::offscreen(
        move || {
            let before = gui::clock::current_nanos();
            std::thread::sleep(Duration::from_millis(5));
            send.send((before, gui::clock::current_nanos())).ok();
            move || {
                div()
                    .size(100.0)
                    .on_click(move |_| {
                        let before = gui::clock::current_nanos();
                        std::thread::sleep(Duration::from_millis(5));
                        send.send((before, gui::clock::current_nanos())).ok();
                    })
                    .into_element()
            }
        },
        gui::RunOptions::default(),
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .expect("offscreen window");
    assert!(app.field_writer_name().is_none());
    let (before, after) = recv.recv_timeout(Duration::from_secs(5)).expect("setup callback");
    assert_eq!(before, after, "elapsed time advanced inside setup");
    await_turn_fixture(|| app.presented().commit > 0);
    app.send(Event::Moved(30.0, 30.0));
    app.send(Event::Primary(true));
    app.send(Event::Primary(false));
    let (before, after) = recv.recv_timeout(Duration::from_secs(5)).expect("input callback");
    assert_eq!(before, after, "elapsed time advanced inside the input turn");
}

fn cleanup_sample(send: &std::sync::mpsc::Sender<(u64, u64)>) {
    let before = gui::clock::current_nanos();
    std::thread::sleep(std::time::Duration::from_millis(5));
    send.send((before, gui::clock::current_nanos())).ok();
}

#[test]
fn mailbox_sender_drop_reads_one_turn_time() {
    use std::sync::mpsc;
    use std::time::Duration;

    struct Capture(mpsc::Sender<(u64, u64)>);
    impl Drop for Capture {
        fn drop(&mut self) {
            cleanup_sample(&self.0);
        }
    }

    if !in_isolated_process("mailbox_sender_drop_reads_one_turn_time") {
        return;
    }
    let (sample_tx, sample_rx) = mpsc::channel();
    let (mail_tx, mail_rx) = mpsc::channel();
    let app = gui::offscreen(
        move || {
            let capture = Capture(sample_tx);
            let mailbox = gui::mailbox::mailbox(move |(): ()| {
                std::hint::black_box(&capture);
            });
            mail_tx.send(mailbox).ok();
            || div().size(100.0).into_element()
        },
        gui::RunOptions::default(),
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .expect("window");
    assert!(app.field_writer_name().is_none());
    drop(mail_rx.recv_timeout(Duration::from_secs(5)).expect("mailbox"));
    let (before, after) = sample_rx.recv_timeout(Duration::from_secs(5)).expect("mailbox cleanup");
    assert_eq!(before, after, "mailbox cleanup ran outside the pinned turn");
}

#[test]
fn shutdown_unmount_reads_one_turn_time() {
    use std::sync::mpsc;
    use std::time::Duration;

    if !in_isolated_process("shutdown_unmount_reads_one_turn_time") {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-close-turn-{}", std::process::id()));
    let _cleanup = CaptureDir(&dir);
    for recording in [false, true] {
        let (send, recv) = mpsc::channel();
        let config = recording.then(|| gui::field::FieldConfig::new(&dir, gui::field::app!()));
        let app = gui::offscreen(
            move || {
                move || {
                    gui::component::on_unmounted(move || cleanup_sample(&send));
                    div().size(100.0).into_element()
                }
            },
            gui::RunOptions::default().field(config),
            (100, 100),
            1.0,
            Duration::from_millis(16),
        )
        .expect("window");
        await_turn_fixture(|| app.presented().commit > 0);
        drop(app);
        let (before, after) = recv.recv_timeout(Duration::from_secs(5)).expect("unmount callback");
        assert_eq!(
            before, after,
            "unmount ran outside the pinned turn, recording={recording}"
        );
    }
}

fn mailbox_cleanup_page(
    trace: TurnTrace,
    export: Option<std::sync::mpsc::Sender<gui::mailbox::Sender<()>>>,
) -> impl FnOnce() -> gui::Element + Clone {
    struct Capture(TurnTrace);
    impl Drop for Capture {
        fn drop(&mut self) {
            turn_stamp(&self.0, "mailbox cleanup");
        }
    }
    let capture = Capture(trace);
    let mailbox = gui::mailbox::mailbox(move |(): ()| {
        std::hint::black_box(&capture);
    });
    if let Some(export) = export {
        export.send(mailbox).ok();
    }
    || div().size(100.0).into_element()
}

#[test]
fn replay_releases_mailbox_at_the_observed_end() {
    use std::sync::mpsc;
    use std::time::Duration;

    if !in_isolated_process("replay_releases_mailbox_at_the_observed_end") {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-mail-end-{}", std::process::id()));
    let _cleanup = CaptureDir(&dir);
    let (send, recv) = mpsc::channel();
    let live = TurnTrace::default();
    let app = gui::offscreen(
        {
            let live = live.clone();
            move || mailbox_cleanup_page(live, Some(send))
        },
        gui::RunOptions::default().field(Some(gui::field::FieldConfig::new(&dir, gui::field::app!()))),
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .expect("window");
    let sender = recv.recv_timeout(Duration::from_secs(5)).expect("exported mailbox");
    await_turn_fixture(|| app.presented().commit > 0);
    drop(sender);
    let capture = || {
        std::fs::read_dir(&dir).ok()?.flatten().find_map(|file| {
            let log = std::fs::read_to_string(file.path()).ok()?;
            let i = log.find(" obs mail-ended ")?;
            let end = i.checked_add(log.get(i..)?.find('\n')?)?;
            Some(log.get(..=end)?.to_owned())
        })
    };
    await_turn_fixture(|| capture().is_some() && !live.lock().expect("live trace").is_empty());
    let capture = capture().expect("recorded sender end");
    drop(app);
    let replayed = TurnTrace::default();
    let outcome = replay(&capture, {
        let replayed = replayed.clone();
        // In replay the last sender is gone already during setup.
        move || mailbox_cleanup_page(replayed, None)
    });
    assert_eq!(outcome, Replayed::Clean, "{capture}");
    let live = live.lock().expect("live trace");
    assert_eq!(live.len(), 1);
    assert_eq!(*replayed.lock().expect("replay trace"), *live, "{capture}");
    assert!(
        capture
            .lines()
            .rev()
            .find_map(logged_turn_time)
            .is_some_and(|t| t == live[0].1)
    );
}

fn logged_turn_time(line: &str) -> Option<u64> {
    let (millis, nanos) = line.strip_suffix(" obs turn")?.split_once('.')?;
    let millis = millis.parse::<u64>().ok()?;
    let nanos = nanos.parse::<u64>().ok()?;
    millis.checked_mul(1_000_000)?.checked_add(nanos)
}

#[test]
fn recovery_drag_callbacks_read_logged_turns() {
    use gui::compositor::input_log::Event;
    use std::collections::BTreeSet;
    use std::time::Duration;

    if !in_isolated_process("recovery_drag_callbacks_read_logged_turns") {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-recovery-turn-{}", std::process::id()));
    let _cleanup = CaptureDir(&dir);
    for attempt in 0..16 {
        let path = dir.join(attempt.to_string());
        let live = TurnTrace::default();
        let options = gui::RunOptions::default().field(Some(gui::field::FieldConfig::new(&path, gui::field::app!())));
        let mut app = gui::offscreen(
            {
                let live = live.clone();
                move || {
                    let shown = gui::Signal::new(false);
                    move || {
                        div()
                            .size(100.0)
                            .on_drag(move |_| {
                                turn_stamp(&live, "drag");
                                shown.set(!shown.get_untracked());
                            })
                            .child(gui::component::show(move || shown.get(), || div().size(12.0)))
                            .into_element()
                    }
                }
            },
            options,
            (100, 100),
            1.0,
            Duration::from_millis(16),
        )
        .expect("window");
        await_turn_fixture(|| app.presented().commit > 0);
        app.send(Event::Moved(20.0, 20.0));
        app.send(Event::Primary(true));
        for i in 0..240_u16 {
            if i == 60 {
                app.panic_render();
            }
            app.send(Event::Moved(20.0 + f32::from(i % 59), 30.0));
            std::thread::sleep(Duration::from_micros(150));
        }
        app.send(Event::Primary(false));
        let cut = || {
            std::fs::read_dir(&path).ok()?.flatten().find_map(|file| {
                let log = std::fs::read_to_string(file.path()).ok()?;
                let restored = log.find(" obs restored\n")?;
                let frame = log[restored..].rfind(" obs frame ")?.checked_add(restored)?;
                let end = log[frame..].find('\n')?.checked_add(frame)?;
                let log = log.get(..end)?;
                let frame_stamp = log.lines().last()?.split_once(' ')?.0;
                let last = logged_turn_time(&format!("{frame_stamp} obs turn"))?;
                Some((last, log.to_owned()))
            })
        };
        await_turn_fixture(|| cut().is_some());
        let (last, log) = cut().expect("frame after recovery");
        let turns: BTreeSet<_> = log.lines().filter_map(logged_turn_time).collect();
        let live = live.lock().expect("callback trace").clone();
        let covered: Vec<_> = live.iter().filter(|(_, at)| *at <= last).collect();
        assert!(!covered.is_empty(), "the drag ran in attempt {attempt}");
        for (name, at) in covered {
            assert!(
                turns.contains(at),
                "attempt {attempt}: live {name} read {at} ns outside a logged turn (preceding turn: {:?})",
                turns.range(..=*at).next_back()
            );
        }
    }
}

#[test]
fn setup_timer_keeps_its_delay_after_a_late_window_start() {
    use std::time::Duration;

    if !in_isolated_process("setup_timer_keeps_its_delay_after_a_late_window_start") {
        return;
    }
    let setup = || {
        let expanded = gui::Signal::new(false);
        gui::clock::after(Duration::from_millis(700), move || expanded.set(true));
        move || rows(expanded.get())
    };
    let _origin = gui::clock::current_time();
    std::thread::sleep(Duration::from_millis(950));
    let log = record_digests("late-setup", setup, 1);
    assert_eq!(replay(&log, setup), Replayed::Clean, "{log}");
    assert!(
        log.lines()
            .find_map(|line| line.split_once(" obs "))
            .is_some_and(|(_, body)| body == "turn"),
        "{log}"
    );
}

#[test]
fn presentation_hover_starts_its_timer_at_the_ui_turn() {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    if !in_isolated_process("presentation_hover_starts_its_timer_at_the_ui_turn") {
        return;
    }
    let samples = Arc::new(Mutex::new(Vec::new()));
    let setup = {
        let samples = Arc::clone(&samples);
        move || {
            move || {
                let samples = Arc::clone(&samples);
                div()
                    .size(100.0)
                    .overflow_y(Overflow::Scroll)
                    .child(div().height(80.0))
                    .child(div().height(100.0).on_hover(move |over| {
                        if over {
                            let samples = Arc::clone(&samples);
                            gui::clock::after(Duration::from_millis(30), move || {
                                samples.lock().expect("samples").push(gui::clock::current_nanos());
                            });
                        }
                    }))
                    .into_element()
            }
        }
    };
    let log = format!(
        "{RECORDED_HEADER}0 obs turn\n0 obs turn\n0 resize 100 100 1\n10 obs turn\n10 obs grant 20\n11 obs commit\n12 obs drawn 1 20\n\
         25 obs turn\n25 obs seen 1\n25 move 50 50\n30 wheel pixels 0 -70 changed\n\
         990 obs drawn 2 1000\n995 obs turn\n995 obs grant 1005\n996 obs commit\n\
         1004 obs turn\n1000 obs hover 2\n1010 obs turn\n1010 obs grant 1020\n1011 obs commit\n\
         1050 obs turn\n1050 obs grant 1060\n1051 obs commit\n"
    );
    assert_eq!(replay(&log, setup), Replayed::Clean, "{log}");
    assert_eq!(*samples.lock().expect("samples"), [1_050_000_000]);
}

#[test]
fn recorded_format_three_requires_a_new_recording() {
    let log = format!("{HEADER}950 obs grant 970\n");
    assert!(matches!(replay(&log, || || div().into_element()),
        Replayed::Diverged { why, .. } if why == "log format 3 predates UI turn samples; record it again"));
}

#[test]
fn steady_idle_second_writes_no_field_lines() {
    use std::time::Duration;

    if !in_isolated_process("steady_idle_second_writes_no_field_lines") {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-replay-idle-{}", std::process::id()));
    let _cleanup = CaptureDir(&dir);
    let options = gui::RunOptions::default().field(Some(gui::field::FieldConfig::new(&dir, gui::field::app!())));
    let app = gui::offscreen(
        || || div().size(100.0).into_element(),
        options,
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .expect("window");
    await_turn_fixture(|| app.presented().commit > 0);
    let drawn = format!(" obs drawn {} ", app.presented().frame);
    let capture = || {
        std::fs::read_dir(&dir).ok()?.flatten().find_map(|file| {
            let contents = std::fs::read_to_string(file.path()).ok()?;
            contents.contains(&drawn).then_some(contents)
        })
    };
    await_turn_fixture(|| capture().is_some());
    // Give the idle loop a chance to consume the presentation wake.
    std::thread::sleep(Duration::from_millis(50));
    let before = capture().expect("idle capture");
    std::thread::sleep(Duration::from_secs(1));
    let after = capture().expect("idle capture after one second");
    assert_eq!(before, after);
}

#[test]
fn replacing_the_header_seed_changes_a_recorded_digest() {
    if !in_isolated_process("replacing_the_header_seed_changes_a_recorded_digest") {
        return;
    }
    let setup = || {
        let more = gui::random::next_u64() & 1 != 0;
        move || rows(more)
    };
    let log = record_digests("seed", setup, 1);
    assert_eq!(replay(&log, setup), Replayed::Clean, "{log}");
    let seed = log.lines().find(|line| line.starts_with("seed ")).expect("seed");
    let actual: u64 = seed.trim_start_matches("seed ").parse().expect("seed number");
    gui::random::seed(actual);
    let replacement = if gui::random::next_u64() & 1 == 0 {
        "seed 0"
    } else {
        "seed 2"
    };
    let mutated = log.replacen(seed, replacement, 1);
    let outcome = replay(&mutated, setup);
    assert!(
        matches!(outcome, Replayed::Diverged { frame: 1, .. }),
        "{outcome:?}\n{mutated}"
    );
}

fn clock_job(sample: std::sync::Arc<std::sync::OnceLock<std::time::Instant>>) -> impl Fn() -> gui::Element + Clone {
    let more = gui::Signal::new(false);
    let first = std::cell::Cell::new(true);
    let task = std::cell::RefCell::new(None);
    move || {
        if first.replace(false) {
            let sample = std::sync::Arc::clone(&sample);
            *task.borrow_mut() = Some(gui::spawn(
                move |_| {
                    let now = std::time::Instant::now();
                    now == *sample.get_or_init(|| now)
                },
                move |answer| {
                    more.set(answer);
                },
            ));
        }
        div()
            .size(100.0)
            .child(div().size(10.0))
            .child(gui::component::show(move || more.get(), || div().size(20.0)))
            .into_element()
    }
}

#[test]
fn a_job_reading_the_real_clock_names_the_diverging_frame() {
    use std::{
        sync::{Arc, OnceLock},
        time::Instant,
    };
    if !in_isolated_process("a_job_reading_the_real_clock_names_the_diverging_frame") {
        return;
    }
    let sample = Arc::new(OnceLock::new());
    let setup = {
        let sample = Arc::clone(&sample);
        move || clock_job(sample)
    };
    let log = record_digests("clock", setup.clone(), 2);
    assert!(log.contains(" obs mail "), "{log}");
    let live = *sample.get().expect("recorded worker clock");
    while Instant::now() <= live {
        std::thread::yield_now();
    }
    let outcome = replay(&log, setup);
    assert!(
        matches!(outcome, Replayed::Diverged { frame: 2, .. }),
        "{outcome:?}\n{log}"
    );
}

#[expect(clippy::panic, reason = "intentional fault in the replay fixture")]
fn panic_page() -> impl Fn() -> gui::Element + Clone {
    || div().size(100.0).on_click(|_| panic!("replay fixture")).into_element()
}

fn setup() -> impl Fn() -> gui::Element + Clone {
    let fails = std::env::var_os("GUI_FIELD_FIXTURE_BUG").is_some();
    let broken = panic_page();
    move || {
        if fails {
            broken()
        } else {
            div().size(100.0).into_element()
        }
    }
}

#[path = "field_generated/click.rs"]
mod generated;

#[test]
fn replay_cli_exports_a_test_and_reads_a_bench() {
    use std::process::Command;
    if std::env::var_os("GUI_FIELD_CLI_CHILD").is_some() {
        if std::env::var_os("GUI_FIELD_UNRESOLVED_TRIAL").is_some()
            && std::env::var_os("GUI_REPLAY").as_deref() == Some(std::ffi::OsStr::new("-"))
        {
            std::io::read_to_string(std::io::stdin()).expect("candidate");
            println!("starved at frame 0 (line 0) after 120s");
            std::process::exit(2);
        }
        gui::run("field replay fixture", setup, gui::RunOptions::default());
    }
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixture = include_str!("field_generated/click.log");
    let dir = base
        .join("../../target")
        .join(format!("field-cli-{}", std::process::id()));
    let _cleanup = CaptureDir(&dir);
    std::fs::create_dir_all(&dir).expect("output directory");
    let input = dir.join("foreign.log");
    let fixture = fixture.replacen("wall 1234\n", "wall 1234\nenv 0000000000000000\n", 1);
    std::fs::write(&input, fixture).expect("foreign report");
    let run = |source: &std::path::Path, spec: Option<String>, bench: bool, broken: bool| {
        let mut cmd = Command::new(std::env::current_exe().expect("test executable"));
        cmd.args(["--exact", "replay_cli_exports_a_test_and_reads_a_bench", "--nocapture"])
            .env("GUI_FIELD_CLI_CHILD", "1")
            .env("GUI_REPLAY", source);
        if let Some(spec) = spec {
            cmd.env("GUI_REPLAY_TO", spec);
        }
        if bench {
            cmd.env("GUI_REPLAY_BENCH", "1");
        }
        if broken {
            cmd.env("GUI_FIELD_FIXTURE_BUG", "1");
        }
        let out = cmd.output().expect("replay CLI");
        let stdout = String::from_utf8(out.stdout).expect("stdout");
        assert!(
            out.status.success(),
            "{stdout}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        stdout
    };
    let test = dir.join("click.rs");
    let report = run(&input, Some(format!("test:{}", test.display())), false, true);
    assert!(report.contains("reproduced 623ee0420a719e93"), "{report}");
    assert_eq!(
        std::fs::read_to_string(&test).expect("generated test"),
        include_str!("field_generated/click.rs")
    );
    let output = run(&test.with_extension("log"), None, false, false);
    assert!(output.lines().any(|line| line == "clean"), "{output}");
    let bench = dir.join("bench.log");
    run(&input, Some(format!("bench:{}", bench.display())), false, false);
    let report = run(&bench, None, true, false);
    assert!(report.contains("main-frame p95"), "{report}");
    let empty = dir.join("unresolved");
    std::fs::create_dir(&empty).expect("export directory");
    let unresolved = Command::new(std::env::current_exe().expect("test executable"))
        .args(["--exact", "replay_cli_exports_a_test_and_reads_a_bench", "--nocapture"])
        .env("GUI_FIELD_CLI_CHILD", "1")
        .env("GUI_FIELD_FIXTURE_BUG", "1")
        .env("GUI_FIELD_UNRESOLVED_TRIAL", "1")
        .env("GUI_REPLAY", &input)
        .env("GUI_REPLAY_TO", format!("test:{}", empty.join("click.rs").display()))
        .output()
        .expect("unresolved export");
    assert_eq!(unresolved.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&unresolved.stderr).contains("minimization unresolved at trial 1: starved"));
    assert!(std::fs::read_dir(empty).expect("export files").next().is_none());
}

#[test]
#[ignore = "run explicitly to compare quiet and loaded export bytes"]
fn exports_are_byte_identical_under_load() {
    use std::fmt::Write as _;
    use std::process::Command;
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-export-load-{}", std::process::id()));
    let _cleanup = CaptureDir(&base);
    std::fs::create_dir_all(&base).expect("export directory");
    let input = base.join("noise.log");
    let mut fixture = String::new();
    for line in include_str!("field_generated/click.log").lines() {
        if let Some((at, _)) = line
            .split_once(' ')
            .filter(|(_, body)| matches!(*body, "move 10 10" | "down" | "up"))
        {
            for _ in 0..500 {
                writeln!(fixture, "{at} mods none").expect("noise");
            }
        }
        writeln!(fixture, "{line}").expect("fixture");
    }
    for _ in 0..500 {
        fixture.push_str("13 mods none\n");
    }
    std::fs::write(&input, fixture).expect("recorded trigger");
    let export = |tag: &str| {
        let path = base.join(tag);
        std::fs::create_dir(&path).expect("export directory");
        let test = path.join("click.rs");
        let result = Command::new(std::env::current_exe().expect("test executable"))
            .args(["--exact", "replay_cli_exports_a_test_and_reads_a_bench", "--nocapture"])
            .env("GUI_FIELD_CLI_CHILD", "1")
            .env("GUI_FIELD_FIXTURE_BUG", "1")
            .env("GUI_REPLAY", &input)
            .env("GUI_REPLAY_TO", format!("test:{}", test.display()))
            .output()
            .expect("export process");
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        (
            std::fs::read(&test).expect("Rust test"),
            std::fs::read(test.with_extension("log")).expect("minimized input"),
        )
    };
    let quiet = export("quiet");
    let _spinners = Spinners::start();
    let loaded = export("loaded");
    assert_eq!(quiet, loaded);
    println!(
        "identical Rust ({} bytes) and log ({} bytes)",
        loaded.0.len(),
        loaded.1.len()
    );
}

#[test]
fn a_recorded_click_reproduces_ten_times() {
    use gui::compositor::input_log::Event;
    use std::time::{Duration, Instant};
    if !in_isolated_process("a_recorded_click_reproduces_ten_times") {
        return;
    }

    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-replay-{}", std::process::id()));
    let _cleanup = CaptureDir(&dir);
    let mut app = gui::offscreen(
        || {
            let first = std::cell::Cell::new(true);
            let page = panic_page();
            move || {
                if first.replace(false) {
                    std::thread::sleep(Duration::from_millis(65));
                }
                page()
            }
        },
        gui::RunOptions::default().field(Some(gui::field::FieldConfig::new(&dir, gui::field::app!()))),
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .expect("window");
    let start = Instant::now();
    while app.presented().commit == 0 {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(5));
    }
    app.send(Event::Moved(10.0, 10.0));
    app.send(Event::Primary(true));
    app.send(Event::Primary(false));
    let started = Instant::now();
    while !std::fs::read_dir(&dir)
        .expect("reports")
        .flatten()
        .any(|entry| std::fs::read_to_string(entry.path()).is_ok_and(|text| text.contains(" incident panic ")))
    {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the live UI did not write its panic"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(app);
    let started = Instant::now();
    let report = loop {
        let report = std::fs::read_dir(&dir)
            .expect("reports")
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|ext| ext == "log"))
            .find_map(|e| {
                let text = std::fs::read_to_string(e.path()).ok()?;
                text.contains(" incident panic ").then_some(text)
            });
        if let Some(report) = report {
            break report;
        }
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "recorded panic was not published"
        );
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(report.contains(" incident hang "), "{report}");
    let (line, signature) = report
        .lines()
        .enumerate()
        .find_map(|(i, line)| {
            let (_, after) = line.split_once(" incident panic ")?;
            let signature = u64::from_str_radix(after.split_whitespace().next()?, 16).ok()?;
            Some((i + 1, signature))
        })
        .expect("signature");
    for _ in 0..10 {
        assert_eq!(
            replay(&report, panic_page),
            Replayed::Reproduced { signature, line },
            "{report}"
        );
    }
    use std::fmt::Write as _;
    let mut padded = String::new();
    for line in report.lines() {
        let trigger = line
            .split_once(' ')
            .filter(|(_, body)| matches!(*body, "move 10 10" | "down" | "up"));
        if let Some((at, _)) = trigger {
            for _ in 0..500 {
                writeln!(padded, "{at} mods none").expect("noise line");
            }
        }
        if line == "end clean" {
            for _ in 0..500 {
                padded.push_str("12000 mods none\n");
            }
        }
        writeln!(padded, "{line}").expect("log line");
    }
    assert_eq!(
        padded.matches(" mods none").count(),
        report.matches(" mods none").count() + 2000
    );
    let reproduces = |log: &str| {
        matches!(
            replay(log, panic_page),
            Replayed::Reproduced { signature: actual, .. } if actual == signature
        )
    };
    let minimized = gui::field::minimize(&padded, |log| {
        if reproduces(log) {
            Trial::Reproduced
        } else {
            Trial::Other
        }
    })
    .expect("resolved minimum");
    let parsed = gui::compositor::input_log::InputLog::parse(&minimized).expect("minimized report");
    assert!(parsed.observed.is_empty(), "{minimized}");
    assert!(parsed.events.len() <= 10, "{minimized}");
    assert!(reproduces(&minimized));
}

#[expect(clippy::panic, reason = "the submit probe supplies the incident for field replay")]
fn form_page() -> impl Fn() -> gui::Element + Clone {
    let field = gui::TextField::new("");
    let interaction = gui::Interaction::new();
    move || {
        div()
            .width(200.0)
            .display(gui::Display::Flex)
            .flex_direction(gui::FlexDirection::Column)
            .child(
                gui::text_input(&field)
                    .named("name")
                    .placeholder("Your name")
                    .height(40.0)
                    .interaction(interaction)
                    .border(1.0)
                    .border_color(gui::Color::WHITE)
                    .duration_ms(150.0)
                    .transition(Properties::BORDER_COLOR)
                    .into_element()
                    .restyle(move |style| {
                        style.when(interaction.focus_visible(), |style| {
                            style.border_color(gui::Color::BLACK)
                        })
                    }),
            )
            .child(div().height(40.0).on_click(move |_| {
                if field.text() == "Ada" {
                    panic!("field replay submit probe");
                }
            }))
            .into_element()
    }
}

#[test]
fn form_replay_waits_for_presented_focus_and_text() {
    use std::time::Duration;

    if !in_isolated_process("form_replay_waits_for_presented_focus_and_text") {
        return;
    }
    gui::testing::run_seeded(4, &[], |seed| {
        let mut rng = gui::testing::Rng::new(seed);
        record_and_replay_form(
            Duration::from_millis(85 + rng.below(20)),
            Duration::from_millis(12 + rng.below(9)),
        );
    });
}

#[expect(clippy::expect_used, reason = "recording the live fixture must succeed")]
fn record_and_replay_form(focus_delay: std::time::Duration, interval: std::time::Duration) {
    use gui::compositor::{ShownText, input_log::Event};
    use std::time::{Duration, Instant};

    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-replay-form-{}", std::process::id()));
    let _cleanup = CaptureDir(&dir);
    let config = gui::field::FieldConfig::new(&dir, gui::field::app!()).with_full_content();
    let mut app = gui::offscreen(
        form_page,
        gui::RunOptions::default().field(Some(config)),
        (200, 100),
        1.0,
        interval,
    )
    .expect("window");
    let wait = |ready: &mut dyn FnMut() -> bool| {
        let start = Instant::now();
        while !ready() {
            assert!(start.elapsed() < Duration::from_secs(10), "field recording timed out");
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    let click = |app: &mut gui::window::Offscreen, y| {
        app.send(Event::Moved(10.0, y));
        app.send(Event::Primary(true));
        app.send(Event::Primary(false));
    };
    let shows = |app: &gui::window::Offscreen, focused: bool, value: &str| {
        app.presented().texts.iter().any(|(_, text)| {
            matches!(text.as_ref(), ShownText::Field { focused: is_focused, content, .. }
                if *is_focused == focused && content.as_ref() == value)
        })
    };
    wait(&mut || shows(&app, false, ""));
    std::thread::sleep(focus_delay);
    click(&mut app, 20.0);
    wait(&mut || shows(&app, true, ""));
    std::thread::sleep(Duration::from_millis(150));
    app.send(Event::Commit("Ada".to_owned()));
    wait(&mut || shows(&app, true, "Ada"));
    click(&mut app, 60.0);
    let report = || {
        std::fs::read_dir(&dir).ok()?.flatten().find_map(|entry| {
            let text = std::fs::read_to_string(entry.path()).ok()?;
            text.contains(" incident panic ").then_some(text)
        })
    };
    wait(&mut || report().is_some());
    drop(app);
    wait(&mut || report().is_some_and(|text| text.ends_with("end clean\n")));
    let report = report().expect("sealed report");
    assert!(report.contains(" obs hover "), "{report}");
    let result = replay(&report, form_page);
    assert!(matches!(result, Replayed::Reproduced { .. }), "{result:?}\n{report}");
}

struct CaptureDir<'a>(&'a std::path::Path);

impl Drop for CaptureDir<'_> {
    fn drop(&mut self) {
        std::fs::remove_dir_all(self.0).ok();
    }
}

#[test]
fn a_failed_capture_removes_its_directory() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("field-capture-cleanup-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("fixture directory");
    let failure = std::panic::catch_unwind(|| {
        let _cleanup = CaptureDir(&dir);
        panic!("fixture failure");
    });
    assert!(failure.is_err());
    assert!(!dir.exists());
}
