use gui::div;
use gui::field::{Replayed, replay};
use gui::field::{Stuck, Trial, Watch, replay_with_watch};
use gui::prelude::*;

const HEADER: &str = "gui-input-log 3\nplatform other\nwindow 100 100 1\nseed 0\nwall 1234\n";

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
    let text = format!("{text}0 obs frame 7 0000000000000042\n");
    assert!(matches!(replay(&text, || || div().into_element()),
        Replayed::Diverged { frame: 7, why, .. } if why.contains("env differs")));
}

fn timer_page(delay: u64) -> impl Fn() -> gui::Element + Clone {
    #[expect(clippy::panic, reason = "intentional timer fault in the replay fixture")]
    let _timer = gui::clock::after(std::time::Duration::from_millis(delay), || panic!("timer fixture"));
    || div().into_element()
}

#[test]
fn timed_incident_checks_the_clock_at_its_own_position() {
    let mut rng = gui::testing::Rng::new(24);
    for _ in 0..3 {
        let due = 40 + rng.below(20);
        let after_due = due + 1;
        let next = after_due + 1;
        let setup = move || timer_page(due);
        let prefix = format!("{HEADER}0 obs grant 0\n0 obs commit\n");
        let control = format!("{prefix}{after_due} move 10 10\n");
        let Replayed::Diverged { why, .. } = replay(&control, setup) else {
            panic!("the control must observe the timer panic");
        };
        let signature = why.strip_prefix("unexpected incident ").expect("timer signature");
        let at_end = format!("{prefix}{after_due} incident panic {signature} frame 1\nend clean\n");
        assert!(matches!(replay(&at_end, setup), Replayed::Reproduced { line: 8, .. }));
        let after = format!("{prefix}{after_due} incident panic {signature} frame 1\n{next} move 10 10\n");
        assert!(matches!(replay(&after, setup), Replayed::Reproduced { line: 8, .. }));
        let early = format!("{prefix}5 incident panic {signature} frame 1\n{after_due} move 10 10\n");
        let round_trip = gui::compositor::input_log::InputLog::parse(&early)
            .expect("timed log")
            .write();
        assert!(
            matches!(replay(&round_trip, setup), Replayed::Diverged { frame: 1, why, .. } if why.contains("recorded position"))
        );
        assert!(matches!(
            replay(&early, setup),
            Replayed::Diverged { frame: 1, line: 8, .. }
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
    let log = format!("{HEADER}0 obs grant 0\n0 obs frame 1 000000000000002a\n");
    assert!(matches!(
        replay(&log, || || div().into_element()),
        Replayed::Diverged { frame: 1, line: 7, .. }
    ));
}

#[test]
fn digest_without_a_grant_names_the_missing_frame() {
    let log = format!("{HEADER}0 obs frame 7 0000000000000042\n");
    assert!(matches!(
        replay(&log, || || div().into_element()),
        Replayed::Diverged {frame: 7, line: 6, why} if why.contains("no replay digest")
    ));
}

#[test]
fn absent_mail_names_the_address() {
    let log = format!("{HEADER}0 obs mail 42 3\n");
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
    use std::time::{Duration, Instant};
    let log = format!("{HEADER}0 move 10 10\n1 down\n2 up\n");
    let (entered, started) = std::sync::mpsc::sync_channel(1);
    let (result, _) = replay_with_watch(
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
    assert!(started.try_recv().expect("handler started").elapsed() < Duration::from_millis(600));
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
        .expect("recorded epoch");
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
            output.status.success() && observed.contains(&format!("job {live:016x} 0 {wall}")),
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
    assert!(log.lines().any(|line| line.starts_with("setup-ns ")), "{log}");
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
        "{HEADER}setup-ns 0\n0 resize 100 100 1\n10 obs grant 20\n11 obs commit\n12 obs drawn 1 20\n\
         25 obs seen 1\n25 move 50 50\n30 wheel pixels 0 -70 changed\n\
         990 obs drawn 2 1000\n995 obs grant 1005\n996 obs commit\n\
         1004 obs hover 2\n1010 obs grant 1020\n1011 obs commit\n\
         1050 obs grant 1060\n1051 obs commit\n"
    );
    assert_eq!(replay(&log, setup), Replayed::Clean, "{log}");
    assert_eq!(*samples.lock().expect("samples"), [1_034_000_000]);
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
    assert!(report.contains("reproduced 1ba4976151f161c2"), "{report}");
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
