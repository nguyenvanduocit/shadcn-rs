//! Speech to text on the device (ADR-0061): a [`Dictation`] listens to the
//! microphone and gives the words as they are heard. The audio never leaves
//! the device; where the device cannot recognize a language itself, the app
//! is told so ([`Unavailable::LanguageNotOnDevice`]).
//!
//! ```no_run
//! use gui::speech::{self, Ended, Language, Listen, Phase};
//! # fn insert(_: &str) {}
//! # fn component() {
//! let ended = gui::port(|e: Ended| insert(&e.text));
//! let voice = speech::dictation(ended);
//! // On a click of the microphone button:
//! let click = move || match voice.phase() {
//!     Phase::Idle => voice.start(Listen::new(Language::VI_VN)),
//!     _ => voice.stop(),
//! };
//! # }
//! ```
//!
//! An app needs `NSMicrophoneUsageDescription` and
//! `NSSpeechRecognitionUsageDescription` in its `Info.plist`, and on macOS
//! with the hardened runtime the entitlement
//! `com.apple.security.device.audio-input`.
//!
//! What is asked goes to the platform thread with the frame's other requests
//! ([`take_pending`]); each thing it says back is a `told` line of the input
//! log ([`told`]), so a replay hears it from the log and opens no
//! microphone. A redacted log has the length of the words and not the words.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;
use std::time::Duration;

pub use gui_display::speech::{Ask, Availability, EndReason, Heard, Language, Listen, Unavailable, UsageKey};

use crate::clock::TimerId;
use crate::port::Port;
use crate::reactive::{OwnerId, Signal, batch};

/// How long the last words may take after a [`Dictation::stop`].
const LAST_WORDS: Duration = Duration::from_secs(3);

/// Where a [`Dictation`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Phase {
    /// No session.
    #[default]
    Idle,
    /// The user is asked, or the microphone opens: nothing is heard yet.
    Asking,
    /// The microphone is open.
    Listening,
    /// The microphone is closed and the last words are on their way.
    Finishing,
}

/// How a session ended, given once for each that was not cancelled. Its
/// `Debug` gives only how long the words are.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Ended {
    /// Every word heard; empty when there was none.
    pub text: Rc<str>,
    /// Why it ended.
    pub why: EndReason,
}

impl fmt::Debug for Ended {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Ended({} characters, {:?})", self.text.chars().count(), self.why)
    }
}

/// A place to listen from, owned by the scope that made it
/// ([`dictation`]). `Copy`. One session runs in the app at a time.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Dictation {
    phase: Signal<Phase>,
    text: Signal<Rc<str>>,
    level: Signal<f32>,
    ended: Port<Ended>,
    owner: Option<OwnerId>,
}

/// A session that has not ended.
struct Session {
    id: u64,
    of: Dictation,
    phase: Phase,
    text: Rc<str>,
    /// Whether the platform was asked to listen: not while another did.
    asked: bool,
    /// Ends it if the platform does not.
    timer: Option<TimerId>,
}

/// What a check's caller is given.
type Answer = Box<dyn FnOnce(Availability)>;

crate::engine::parts_whole!(Ask, Session);

crate::engine::engine_local! {
    /// The number last given out. Counted for the UI thread alone, so a
    /// replay counts as the recording did.
    [Fresh] static LAST: Cell<u64> = const { Cell::new(0) };
    /// What the platform thread is to be handed, oldest first.
    [Fresh] static PENDING: RefCell<Vec<Ask>> = const { RefCell::new(Vec::new()) };
    /// The answer each check waits for, by number.
    [Fresh] static CHECKS: RefCell<BTreeMap<u64, Answer>> = const { RefCell::new(BTreeMap::new()) };
    /// The sessions that have not ended: the one that listens, and any
    /// started meanwhile until it is told that it cannot.
    [Fresh] static SESSIONS: RefCell<Vec<Session>> = const { RefCell::new(Vec::new()) };
}

/// Ask whether a session could listen for `language` now; `answer` gets it
/// with `context` in a later turn. The user is asked nothing and no
/// microphone opens. Inside a fork (a check) and under a closed window no
/// answer comes.
pub fn check<C: 'static>(language: Language, context: C, answer: Port<(Availability, C)>) {
    if refused() {
        return;
    }
    let id = next_id();
    let answer: Answer = Box::new(move |available| answer.post((available, context)));
    CHECKS.with(|c| c.borrow_mut().insert(id, answer));
    ask(Ask::Check(id, language));
}

/// A [`Dictation`] of the running scope: `ended` gets how each of its
/// sessions ended with the words heard, once, unless it was cancelled. As
/// the scope ends, a session that runs is cancelled.
pub fn dictation(ended: Port<Ended>) -> Dictation {
    let of = Dictation {
        phase: Signal::new(Phase::Idle),
        text: Signal::new(Rc::from("")),
        level: Signal::new(0.0),
        ended,
        owner: crate::reactive::owner(),
    };
    if of.owner.is_some() {
        crate::reactive::on_release(move || {
            if let Some(session) = take(|s| s.of == of) {
                drop_asked(&session);
            }
        });
    }
    of
}

impl Dictation {
    /// Listen. The first time, the system asks the user for speech
    /// recognition and for the microphone. Nothing happens while a session
    /// of this dictation runs; while one of another does, this one ends as
    /// [`Unavailable::Busy`].
    pub fn start(self, options: Listen) {
        if refused() || !self.phase.is_alive() || SESSIONS.with(|s| s.borrow().iter().any(|s| s.of == self)) {
            return;
        }
        let id = next_id();
        // One that waits to be told it is busy has no microphone.
        let busy = SESSIONS.with(|s| s.borrow().iter().any(|s| s.asked));
        SESSIONS.with(|s| {
            s.borrow_mut().push(Session {
                id,
                of: self,
                phase: Phase::Asking,
                text: Rc::from(""),
                asked: !busy,
                timer: None,
            });
        });
        // Before the signals: what reads them may cancel, which is to be
        // asked after this.
        if busy {
            self.end_after(id, Duration::ZERO, EndReason::Unavailable(Unavailable::Busy));
        } else {
            ask(Ask::Start(id, options));
        }
        self.show(Phase::Asking, true);
    }

    /// Close the microphone. The session ends once the last words are in, at
    /// most three seconds later; at once if it does not listen yet.
    pub fn stop(self) {
        // Its scope has ended, which cancels it: this is a cleanup of the
        // app's that runs before the one that does.
        if !self.phase.is_alive() {
            self.cancel();
            return;
        }
        let listening = with(|s| s.of == self, |s| (s.id, s.phase));
        match listening {
            Some((id, Phase::Asking)) => end(id, EndReason::Stopped, false),
            Some((id, Phase::Listening)) => {
                with(|s| s.id == id, |s| s.phase = Phase::Finishing);
                ask(Ask::Stop(id));
                self.end_after(id, LAST_WORDS, EndReason::Stopped);
                self.show(Phase::Finishing, false);
            }
            _ => {}
        }
    }

    /// Close the microphone and drop the words: nothing is told of the
    /// session's end.
    pub fn cancel(self) {
        let Some(session) = take(|s| s.of == self) else {
            return;
        };
        drop_asked(&session);
        self.show(Phase::Idle, true);
    }

    /// Where it is.
    #[must_use]
    pub fn phase(self) -> Phase {
        self.phase.get()
    }

    /// Every word heard so far, kept until the next start. A later read may
    /// have earlier words corrected.
    #[must_use]
    pub fn text(self) -> Rc<str> {
        self.text.get()
    }

    /// How loud it is now, 0 to 1: about ten times a second while it
    /// listens. Read it where it is painted.
    #[must_use]
    pub fn level(self) -> f32 {
        self.level.get()
    }

    /// Show `phase`, with no sound, and with no words if they are `cleared`.
    /// Nothing once its scope has ended (a cleanup of the app's may cancel
    /// it then).
    fn show(self, phase: Phase, cleared: bool) {
        if !self.phase.is_alive() {
            return;
        }
        batch(|| {
            if cleared {
                self.text.set(Rc::from(""));
            }
            self.level.set(0.0);
            self.phase.set(phase);
        });
    }

    /// End session `id` for `why` after `delay`, unless it ends before.
    /// The timer is this dictation's, whatever runs now.
    fn end_after(self, id: u64, delay: Duration, why: EndReason) {
        let timer = crate::reactive::run_owned(self.owner, || {
            crate::clock::after(delay, move || end(id, why.clone(), false))
        });
        with(|s| s.id == id, |s| s.timer = Some(timer));
    }
}

/// Whether nothing may be asked here: in a fork, or under a closed window.
fn refused() -> bool {
    crate::engine::forking() || matches!(crate::engine::admit(), crate::engine::Admission::Refuse)
}

fn next_id() -> u64 {
    LAST.with(|last| {
        let id = last.get().saturating_add(1);
        last.set(id);
        id
    })
}

/// Hand the platform thread `ask`; in a replay the log has what it said.
fn ask(ask: Ask) {
    if !crate::field::replay::active() {
        PENDING.with(|p| p.borrow_mut().push(ask));
    }
}

/// What `f` says of the session that is `wanted`.
fn with<R>(wanted: impl Fn(&Session) -> bool, f: impl FnOnce(&mut Session) -> R) -> Option<R> {
    SESSIONS.with(|s| s.borrow_mut().iter_mut().find(|s| wanted(s)).map(f))
}

/// The session that is `wanted`, which has ended now, whoever ends it.
fn take(wanted: impl Fn(&Session) -> bool) -> Option<Session> {
    let session = SESSIONS.with(|s| {
        let mut sessions = s.borrow_mut();
        let at = sessions.iter().position(wanted)?;
        Some(sessions.remove(at))
    })?;
    if let Some(timer) = session.timer {
        crate::clock::cancel(timer);
    }
    Some(session)
}

/// Have the platform drop a session it was asked for.
fn drop_asked(session: &Session) {
    if session.asked {
        ask(Ask::Cancel(session.id));
    }
}

/// End session `id` and give its words. One that ended before is passed
/// over: taking it out is what ends it, so it is told once.
fn end(id: u64, why: EndReason, by_platform: bool) {
    let Some(session) = take(|s| s.id == id) else {
        return;
    };
    if !by_platform {
        drop_asked(&session);
    }
    // The app stopped it, whatever came after.
    let why = if session.phase == Phase::Finishing {
        EndReason::Stopped
    } else {
        why
    };
    session.of.show(Phase::Idle, false);
    session.of.ended.post(Ended {
        text: session.text,
        why,
    });
}

/// What the platform thread is to be handed, oldest first.
pub(crate) fn take_pending() -> Vec<Ask> {
    PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()))
}

/// The platform, or a log, says this of number `id`. What it says of one
/// that has ended is passed over.
pub(crate) fn told(id: u64, heard: Heard) {
    match heard {
        Heard::Available(available) => {
            if let Some(answer) = CHECKS.with(|c| c.borrow_mut().remove(&id)) {
                answer(available);
            }
        }
        Heard::Listening => {
            let of = with(
                |s| s.id == id && s.phase == Phase::Asking,
                |s| {
                    s.phase = Phase::Listening;
                    s.of
                },
            );
            if let Some(of) = of {
                of.phase.set(Phase::Listening);
            }
        }
        Heard::Text(text) => {
            let text: Rc<str> = text.into();
            let of = with(
                |s| s.id == id,
                |s| {
                    s.text = Rc::clone(&text);
                    s.of
                },
            );
            if let Some(of) = of {
                of.text.set(text);
            }
        }
        Heard::Level(level) => {
            if let Some(of) = with(|s| s.id == id && s.phase == Phase::Listening, |s| s.of) {
                of.level
                    .set(if level.is_finite() { level.clamp(0.0, 1.0) } else { 0.0 });
            }
        }
        Heard::Ended(why) => end(id, why, true),
    }
}
