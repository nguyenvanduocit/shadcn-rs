//! Speech to text (ADR-0061) with no recognizer: the test says what the
//! system would, in any order, and nothing opens a microphone.
//!
//! The generator drives two dictations, each in a scope that comes and goes:
//! starts, stops, cancels, disposals, starts from inside an `Ended` handler,
//! and a platform that says anything of any number, ended or not, while time
//! passes. The referee keeps its own account of each session. What it judges:
//! `Ended` comes exactly once for a session that ends without a cancel or its
//! owner's disposal, never otherwise, with every word heard; neither it nor
//! `Idle` comes before the platform let the microphone go or had its time to;
//! and the platform is never asked to listen twice at once, nor left
//! listening.
//!
//! `SEED=<n> ITERATIONS=1` runs one seed alone.

#![expect(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::expect_used,
    reason = "a generator's indices are drawn below their lengths; a scenario that cannot run is a failed test"
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gui::app::Scenario;
use gui::component::show;
use gui::field::{Replayed, replay};
use gui::prelude::*;
use gui::speech::{self, Ask, Availability, Dictation, EndReason, Heard, Language, Listen, Phase, Unavailable};
use gui::testing::{Rng, run_seeded};
use gui::{Signal, div, text_bound};

const STEPS: usize = 40;
const LAST_WORDS: u64 = 3_000;
const LET_GO: u64 = 10_000;

type End = (usize, String, EndReason);

/// What a dictation's component shares with the test.
#[derive(Clone, Default)]
struct Place {
    voice: Rc<Cell<Option<Dictation>>>,
    /// How many more ends start a session again, from inside the handler.
    again: Rc<Cell<u8>>,
}

/// A session as the referee knows it.
struct Run {
    who: usize,
    /// Whether it began while another had the microphone: the platform is
    /// never asked for it, and it ends by itself.
    busy: bool,
    /// Its number, once the platform was asked.
    id: Option<u64>,
    phase: Phase,
    text: String,
    /// Why it ended, while it closes; `None` for a cancel.
    why: Option<EndReason>,
    /// When it goes on by itself, in the order it was set.
    due: Option<(u64, u64)>,
}

#[derive(Default)]
struct Referee {
    now: u64,
    set: u64,
    runs: Vec<Run>,
    again: [u8; 2],
    /// The words shown, kept after an end.
    shown: [String; 2],
    ends: Vec<End>,
    /// Sessions asked of the platform whose number is not known yet.
    asked: i32,
}

impl Referee {
    /// Where the newest of `who`'s sessions is in `runs`: the one it shows.
    fn newest(&self, who: usize) -> Option<usize> {
        self.runs.iter().rposition(|r| r.who == who)
    }

    fn phase(&self, who: usize) -> Phase {
        self.newest(who).map_or(Phase::Idle, |at| self.runs[at].phase)
    }

    fn start(&mut self, who: usize) {
        if !matches!(self.phase(who), Phase::Idle | Phase::Closing) {
            return;
        }
        // One that waits to be told it is busy has no microphone, and one
        // that closes is over.
        let busy = self.runs.iter().any(|r| !r.busy && r.phase != Phase::Closing);
        self.set += 1;
        self.shown[who].clear();
        self.runs.push(Run {
            who,
            busy,
            id: None,
            phase: Phase::Asking,
            text: String::new(),
            why: None,
            due: busy.then_some((self.now, self.set)),
        });
        self.asked += i32::from(!busy);
    }

    /// The session at `at` is over; one the platform has is let go first.
    fn over(&mut self, at: usize, why: Option<EndReason>) {
        self.set += 1;
        let run = &mut self.runs[at];
        run.why = match run.phase {
            Phase::Finishing => why.map(|_| EndReason::Stopped),
            _ => why,
        };
        run.phase = Phase::Closing;
        run.due = Some((self.now + LET_GO, self.set));
        if run.busy {
            self.gone(at);
        }
    }

    fn gone(&mut self, at: usize) {
        let run = self.runs.remove(at);
        let Some(why) = run.why else { return };
        self.ends.push((run.who, run.text, why));
        if self.again[run.who] > 0 {
            self.again[run.who] -= 1;
            self.start(run.who);
        }
    }

    fn stop(&mut self, who: usize) {
        let Some(at) = self.newest(who) else { return };
        match self.runs[at].phase {
            Phase::Asking => self.over(at, Some(EndReason::Stopped)),
            Phase::Listening => {
                self.set += 1;
                self.runs[at].phase = Phase::Finishing;
                self.runs[at].due = Some((self.now + LAST_WORDS, self.set));
            }
            _ => {}
        }
    }

    fn cancel(&mut self, who: usize) {
        let Some(at) = self.newest(who) else { return };
        self.shown[who].clear();
        if self.runs[at].phase == Phase::Closing {
            self.runs[at].why = None;
        } else {
            self.over(at, None);
        }
    }

    fn drop_run(&mut self, who: usize) {
        self.runs.retain(|r| r.who != who);
    }

    fn hears(&mut self, id: u64, heard: &Heard) {
        let Some(at) = self.runs.iter().position(|r| r.id == Some(id)) else {
            return;
        };
        let run = &mut self.runs[at];
        match (heard, run.phase) {
            (Heard::Closed, Phase::Closing) => self.gone(at),
            (_, Phase::Closing) => {}
            (Heard::Listening, Phase::Asking) => run.phase = Phase::Listening,
            (Heard::Text(text), _) => {
                run.text.clone_from(text);
                self.shown[run.who].clone_from(text);
            }
            (Heard::Ended(why), _) => self.over(at, Some(why.clone())),
            _ => {}
        }
    }

    fn wait(&mut self, ms: u64) {
        let until = self.now + ms;
        loop {
            let due = self
                .runs
                .iter()
                .enumerate()
                .filter_map(|(at, r)| r.due.map(|due| (due, at)))
                .filter(|((time, _), _)| *time <= until)
                .min();
            let Some(((time, _), at)) = due else {
                self.now = until;
                return;
            };
            // The time a handler that starts one again then has.
            self.now = time;
            match self.runs[at].phase {
                Phase::Asking => self.over(at, Some(EndReason::Unavailable(Unavailable::Busy))),
                Phase::Closing => self.gone(at),
                _ => self.over(at, Some(EndReason::Stopped)),
            }
        }
    }
}

/// What the platform was asked, in order: the sessions it knows, and the one
/// it was asked for last and has not ended, with whether it was told to stop.
#[derive(Default)]
struct Platform {
    known: Vec<u64>,
    open: Option<(u64, bool)>,
}

impl Platform {
    fn take(&mut self, asks: Vec<Ask>, referee: &mut Referee) {
        for ask in asks {
            match ask {
                Ask::Start(id, _) => {
                    assert_eq!(self.open, None, "asked to listen for {id} while another listens");
                    self.open = Some((id, false));
                    self.known.push(id);
                    referee.asked -= 1;
                    // Asked in the order they were started.
                    let run = referee.runs.iter_mut().find(|r| !r.busy && r.id.is_none());
                    run.expect("a session that was started").id = Some(id);
                }
                Ask::Stop(id) => {
                    assert_eq!(self.open, Some((id, false)), "a stop of one that does not listen");
                    self.open = Some((id, true));
                }
                Ask::Cancel(id) => {
                    assert_eq!(self.open.map(|o| o.0), Some(id), "a cancel of one that does not listen");
                    self.open = None;
                }
                Ask::Check(id, _) => assert_eq!(None, Some(id), "nothing was checked"),
            }
        }
        // After every step, before time can end a session: each that is not
        // busy was asked for, and told to stop exactly if it waits for its
        // last words.
        let asked = referee
            .runs
            .iter()
            .find(|r| !r.busy && r.phase != Phase::Closing)
            .map(|r| (r.id, r.phase == Phase::Finishing));
        assert_eq!(
            self.open.map(|(id, stopped)| (Some(id), stopped)),
            asked,
            "what the platform listens for"
        );
    }
}

fn said(rng: &mut Rng) -> Heard {
    match rng.below(10) {
        8 | 9 => Heard::Closed,
        0..=2 => Heard::Listening,
        3 | 4 => Heard::Text(format!("lời {}", rng.below(100))),
        5 => Heard::Level([0.5, 7.0, f32::NAN][rng.index(3)]),
        6 => Heard::Ended([EndReason::Limit, EndReason::Interrupted, EndReason::Background][rng.index(3)].clone()),
        _ => Heard::Ended(
            [
                EndReason::Stopped,
                EndReason::InputChanged,
                EndReason::Failed("e 1".to_owned()),
            ][rng.index(3)]
            .clone(),
        ),
    }
}

fn label(phase: Phase, text: &str) -> String {
    format!("{phase:?} {text}")
}

fn drive(seed: u64) {
    let mut rng = Rng::new(seed);
    let ends: Rc<RefCell<Vec<End>>> = Rc::default();
    let places = [Place::default(), Place::default()];
    let open = [Signal::new(true), Signal::new(true)];
    let (out, inside) = (Rc::clone(&ends), places.clone());
    let mut s = Scenario::measuring(
        move || {
            let part = |who: usize| {
                let (out, place) = (Rc::clone(&out), inside[who].clone());
                show(
                    move || open[who].get(),
                    move || {
                        let (out, mine) = (Rc::clone(&out), place.clone());
                        let voice = speech::dictation(gui::port(move |e: speech::Ended| {
                            out.borrow_mut().push((who, e.text.to_string(), e.why));
                            if let (Some(voice), 1..) = (mine.voice.get(), mine.again.get()) {
                                mine.again.set(mine.again.get() - 1);
                                voice.start(Listen::new(Language::EN_US));
                            }
                        }));
                        place.voice.set(Some(voice));
                        text_bound(move || label(voice.phase(), &voice.text()))
                    },
                )
            };
            div().child(part(0)).child(part(1)).into_element()
        },
        320,
        200,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.settle().expect("the first frame");

    let (mut referee, mut platform) = (Referee::default(), Platform::default());
    let mut log = Vec::new();
    for step in 0..=STEPS {
        let last = step == STEPS;
        for _ in 0..=rng.index(3) {
            let who = rng.index(2);
            let voice = places[who].voice.get().expect("a dictation");
            match if last { 9 } else { rng.below(10) } {
                0..=2 => {
                    log.push(format!("start {who}"));
                    s.act("start", || voice.start(Listen::new(Language::VI_VN)));
                    referee.start(who);
                }
                3 => {
                    log.push(format!("stop {who}"));
                    s.act("stop", || voice.stop());
                    referee.stop(who);
                }
                4 => {
                    log.push(format!("cancel {who}"));
                    s.act("cancel", || voice.cancel());
                    referee.cancel(who);
                }
                5 => {
                    log.push(format!("dispose {who}"));
                    s.act("dispose", || open[who].set(false));
                    s.settle().expect("the scope ends");
                    referee.drop_run(who);
                    referee.shown[who].clear();
                    s.act("mount", || open[who].set(true));
                    s.settle().expect("a new scope");
                }
                6 => {
                    log.push(format!("again {who}"));
                    places[who].again.set(1);
                    referee.again[who] = 1;
                }
                _ => {
                    let heard = said(&mut rng);
                    // Mostly the last asked, which may still run.
                    let recent = platform.known.last().copied();
                    let id = if rng.chance(0.2) && !platform.known.is_empty() {
                        Some(platform.known[rng.index(platform.known.len())])
                    } else {
                        recent
                    };
                    if let Some(id) = id.filter(|_| !last) {
                        log.push(format!("{id} says {heard:?}"));
                        if matches!(heard, Heard::Ended(_)) && platform.open.is_some_and(|o| o.0 == id) {
                            platform.open = None;
                        }
                        referee.hears(id, &heard);
                        s.speech(id, heard);
                    }
                }
            }
            let asks = s.speech_asks();
            platform.take(asks, &mut referee);
        }
        if last {
            for (who, place) in places.iter().enumerate() {
                place.again.set(0);
                referee.again[who] = 0;
                let voice = place.voice.get().expect("a dictation");
                s.act("stop", || voice.stop());
                referee.stop(who);
                let asks = s.speech_asks();
                platform.take(asks, &mut referee);
            }
        }
        let ms = match rng.below(10) {
            _ if last => LAST_WORDS + LET_GO + 1,
            0 => LET_GO + 1,
            1 | 2 => LAST_WORDS + 1,
            _ => 1,
        };
        s.wait(Duration::from_millis(ms));
        s.settle().expect("a frame");
        referee.wait(ms);
        let asks = s.speech_asks();
        platform.take(asks, &mut referee);

        assert_eq!(*ends.borrow(), referee.ends, "seed {seed}: the ends\n{log:#?}");
        assert_eq!(referee.asked, 0, "seed {seed}: a start was not handed on\n{log:#?}");
        for who in 0..2 {
            let want = label(referee.phase(who), &referee.shown[who]);
            assert!(s.locate(&want).is_ok(), "seed {seed}: {who} shows {want:?}\n{log:#?}");
        }
    }
    assert!(referee.runs.is_empty(), "seed {seed}: a session is left");
}

#[test]
fn a_session_that_is_not_cancelled_is_told_its_end_exactly_once() {
    // 49: a handler's start again in the wait that ends the other's session.
    run_seeded(8, &[49], drive);
}

/// The app's own code that panics as it sees a session over does not cost
/// the session its end.
#[test]
fn an_effect_that_panics_at_the_end_loses_no_words() {
    let ends: Rc<RefCell<Vec<(String, EndReason)>>> = Rc::default();
    let place = Place::default();
    let (out, inside) = (Rc::clone(&ends), place.clone());
    let mut s = Scenario::measuring(
        move || {
            let out = Rc::clone(&out);
            let voice = speech::dictation(gui::port(move |e: speech::Ended| {
                out.borrow_mut().push((e.text.to_string(), e.why));
            }));
            inside.voice.set(Some(voice));
            gui::Effect::new(move || {
                assert!(
                    voice.phase() != Phase::Idle || voice.text().is_empty(),
                    "an app's mistake"
                );
            });
            div().into_element()
        },
        100,
        100,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("a frame");
    let voice = place.voice.get().expect("a dictation");
    s.act("start", || voice.start(Listen::new(Language::VI_VN)));
    s.speech(1, Heard::Listening);
    s.speech(1, Heard::Text("xin chào".to_owned()));
    let told = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        s.speech(1, Heard::Ended(EndReason::Limit));
        s.speech(1, Heard::Closed);
    }));
    assert!(told.is_err(), "the app's panic goes on");
    assert_eq!(*ends.borrow(), [("xin chào".to_owned(), EndReason::Limit)]);
}

/// An app may take the audio as soon as it sees `Idle` or gets `Ended`, so
/// neither comes before the platform has let the microphone go.
#[test]
fn it_is_idle_and_ended_only_once_the_microphone_is_let_go() {
    let ends: Rc<RefCell<Vec<(String, EndReason)>>> = Rc::default();
    let place = Place::default();
    let (out, inside) = (Rc::clone(&ends), place.clone());
    let mut s = Scenario::measuring(
        move || {
            let out = Rc::clone(&out);
            let voice = speech::dictation(gui::port(move |e: speech::Ended| {
                out.borrow_mut().push((e.text.to_string(), e.why));
            }));
            inside.voice.set(Some(voice));
            div().into_element()
        },
        100,
        100,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("a frame");
    let voice = place.voice.get().expect("a dictation");
    s.act("start", || voice.start(Listen::new(Language::VI_VN)));
    s.speech(1, Heard::Listening);
    s.act("cancel", || voice.cancel());
    assert_eq!(voice.phase(), Phase::Closing, "the microphone is still open");
    s.speech(1, Heard::Closed);
    assert_eq!(voice.phase(), Phase::Idle);
    assert!(ends.borrow().is_empty(), "a cancelled one tells no end");

    s.act("start", || voice.start(Listen::new(Language::VI_VN)));
    s.speech(2, Heard::Listening);
    s.speech(2, Heard::Text("xin chào".to_owned()));
    s.speech(2, Heard::Ended(EndReason::Limit));
    assert_eq!((voice.phase(), ends.borrow().len()), (Phase::Closing, 0));
    // Started again before it is let go: the first one's end still comes,
    // and the second is what is shown.
    s.act("start", || voice.start(Listen::new(Language::VI_VN)));
    s.speech(2, Heard::Closed);
    assert_eq!(voice.phase(), Phase::Asking);
    assert_eq!(*ends.borrow(), [("xin chào".to_owned(), EndReason::Limit)]);

    // A platform that never answers is given up.
    s.act("cancel", || voice.cancel());
    s.wait(Duration::from_millis(LET_GO - 1));
    assert_eq!(voice.phase(), Phase::Closing);
    s.wait(Duration::from_millis(2));
    assert_eq!((voice.phase(), ends.borrow().len()), (Phase::Idle, 1));
}

/// A scope that ends cancels its session, though a cleanup of the app's
/// stops it first and the port outlives the scope.
#[test]
fn a_cleanup_that_stops_it_tells_no_end() {
    for listening in [false, true] {
        let ends = Rc::new(Cell::new(0));
        let place = Place::default();
        let open = Signal::new(true);
        let (out, inside) = (Rc::clone(&ends), place.clone());
        let mut s = Scenario::measuring(
            move || {
                let (out, inside) = (Rc::clone(&out), inside.clone());
                let ended = gui::port(move |_: speech::Ended| out.set(out.get() + 1));
                let part = show(
                    move || open.get(),
                    move || {
                        let mine = inside.clone();
                        gui::on_cleanup(move || {
                            if let Some(voice) = mine.voice.get() {
                                voice.stop();
                            }
                        });
                        inside.voice.set(Some(speech::dictation(ended)));
                        div()
                    },
                );
                div().child(part).into_element()
            },
            100,
            100,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("a frame");
        let voice = place.voice.get().expect("a dictation");
        s.act("start", || voice.start(Listen::new(Language::VI_VN)));
        let [Ask::Start(id, _)] = s.speech_asks()[..] else {
            unreachable!("one start");
        };
        if listening {
            s.speech(id, Heard::Listening);
        }
        s.act("dispose", || open.set(false));
        s.settle().expect("the scope ends");
        s.wait(Duration::from_millis(LAST_WORDS + 1));
        assert_eq!(s.speech_asks(), [Ask::Cancel(id)], "listening: {listening}");
        assert_eq!(ends.get(), 0, "listening: {listening}");
    }
}

/// A check is answered once, and in its scope alone.
#[test]
fn a_check_is_answered() {
    let answers: Rc<RefCell<Vec<(Availability, u8)>>> = Rc::default();
    let out = Rc::clone(&answers);
    let mut s = Scenario::measuring(
        move || {
            let out = Rc::clone(&out);
            let answer = gui::port(move |a| out.borrow_mut().push(a));
            speech::check(Language::VI_VN, 7_u8, answer);
            div().into_element()
        },
        100,
        100,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("a frame");
    let asks = s.speech_asks();
    let [Ask::Check(id, language)] = &asks[..] else {
        panic!("one check: {asks:?}");
    };
    assert_eq!(language.tag(), "vi-VN");
    s.speech(*id, Heard::Available(Availability::WillAsk));
    s.speech(*id, Heard::Available(Availability::Ready));
    assert_eq!(*answers.borrow(), [(Availability::WillAsk, 7)]);
}

/// A replay hears the session from the log: the app's own click starts it,
/// and the words and the end come from the lines.
#[test]
fn a_replay_hears_the_words_from_the_log() {
    let log = "gui-input-log 3\nplatform other\nwindow 100 100 1\nseed 0\nwall 1234\n\
               0 move 50 50\n10 down\n20 up\n30 speech 1 listening\n40 speech 1 level 0.5\n\
               50 speech 1 text \"xin chào\"\n60 speech 2 text \"của ai khác\"\n70 speech 1 ended limit\n\
               80 speech 1 ended stopped\n90 speech 1 closed\n";
    let heard = Arc::new(Mutex::new(Vec::new()));
    let out = Arc::clone(&heard);
    let outcome = replay(log, move || {
        move || {
            let ended = gui::port(move |e: speech::Ended| {
                out.lock().expect("no panic held it").push((e.text.to_string(), e.why));
            });
            let voice = speech::dictation(ended);
            div()
                .size(100.0)
                .on_click(move |_| voice.start(Listen::new(Language::VI_VN)))
                .into_element()
        }
    });
    assert_eq!(outcome, Replayed::Clean);
    assert_eq!(
        *heard.lock().expect("no panic held it"),
        [("xin chào".to_owned(), EndReason::Limit)]
    );
}
