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
//! An app that uses the audio itself, as for a call, first ends the
//! dictation and waits for [`Phase::Idle`] or its [`Ended`]: from then on
//! gui leaves the microphone and, on iOS, the app's audio session alone,
//! until the next start. The one exception is a system call that hangs. A
//! microphone that does not open in 20 seconds, or is not let go in 10, is
//! given up, and is closed only when that call returns, if it does.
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
/// How long the microphone may take to be let go before the session is given
/// up: a headset that opens slowly is closed only once it is open.
const LET_GO: Duration = Duration::from_secs(10);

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
    /// It is over, or was cancelled, and no more words come; the microphone
    /// and the audio session are being let go. [`Phase::Idle`] follows, in
    /// ten seconds at most. A [`Dictation::start`] is taken here too, and
    /// listens once they are.
    Closing,
}

/// How a session ended, given once for each that was not cancelled, when the
/// microphone and the audio session are let go. Its `Debug` gives only how
/// long the words are.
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

/// A session whose microphone is not let go yet.
struct Session {
    id: u64,
    of: Dictation,
    phase: Phase,
    text: Rc<str>,
    /// Whether the platform was asked to listen: not while another did.
    asked: bool,
    /// Why it ended, to be told once it is closed; `None` until it ends, and
    /// for one that was cancelled.
    why: Option<EndReason>,
    /// Takes it on if the platform does not ([`overdue`]).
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
    /// The sessions there are, oldest first: the one that listens, any
    /// started meanwhile until it is told that it cannot, and those that
    /// close. A dictation's last is the one it shows; any before it close.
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
/// the scope ends, a session that runs is cancelled, and nothing tells when
/// its microphone is let go: an app that needs to know keeps the scope until
/// the phase is [`Phase::Idle`].
pub fn dictation(ended: Port<Ended>) -> Dictation {
    let of = Dictation {
        phase: Signal::new(Phase::Idle),
        text: Signal::new(Rc::from("")),
        level: Signal::new(0.0),
        ended,
        owner: crate::reactive::owner(),
    };
    if of.owner.is_some() {
        crate::reactive::on_release(move || of.forget());
    }
    of
}

impl Dictation {
    /// Listen. The first time, the system asks the user for speech
    /// recognition and for the microphone. Nothing happens while a session
    /// of this dictation runs; while one of another does, this one ends as
    /// [`Unavailable::Busy`]. One that is [`Phase::Closing`] runs no more:
    /// this one listens once that one's microphone is closed.
    pub fn start(self, options: Listen) {
        let runs = |s: &Session| s.of == self && s.phase != Phase::Closing;
        if refused() || !self.phase.is_alive() || SESSIONS.with(|s| s.borrow().iter().any(runs)) {
            return;
        }
        let id = next_id();
        // One that waits to be told it is busy has no microphone.
        let busy = SESSIONS.with(|s| s.borrow().iter().any(|s| s.asked && s.phase != Phase::Closing));
        SESSIONS.with(|s| {
            s.borrow_mut().push(Session {
                id,
                of: self,
                phase: Phase::Asking,
                text: Rc::from(""),
                asked: !busy,
                why: None,
                timer: None,
            });
        });
        // Before the signals: what reads them may cancel, which is to be
        // asked after this.
        if busy {
            self.wait(id, Duration::ZERO);
        } else {
            ask(Ask::Start(id, options));
        }
        self.show(Phase::Asking, true);
    }

    /// Close the microphone. The session is over once the last words are in,
    /// at most three seconds later, and at once if it does not listen yet;
    /// [`Ended`] comes as soon as the microphone is let go.
    pub fn stop(self) {
        // Its scope has ended, which cancels it: this is a cleanup of the
        // app's that runs before the one that does.
        if !self.phase.is_alive() {
            self.forget();
            return;
        }
        match self.last(|s| (s.id, s.phase)) {
            Some((id, Phase::Asking)) => close(id, Some(EndReason::Stopped)),
            Some((id, Phase::Listening)) => {
                with(id, |s| s.phase = Phase::Finishing);
                ask(Ask::Stop(id));
                self.wait(id, LAST_WORDS);
                self.show(Phase::Finishing, false);
            }
            _ => {}
        }
    }

    /// Close the microphone and drop the words: no [`Ended`] comes. The
    /// phase is [`Phase::Closing`] until the microphone is let go, then
    /// [`Phase::Idle`].
    pub fn cancel(self) {
        if !self.phase.is_alive() {
            self.forget();
            return;
        }
        let Some((id, phase)) = self.last(|s| (s.id, s.phase)) else {
            return;
        };
        // Together: what reads the text finds the session closing already.
        batch(|| {
            if phase == Phase::Closing {
                with(id, |s| s.why = None);
            } else {
                close(id, None);
            }
            self.text.set(Rc::from(""));
        });
    }

    /// What `f` says of the session this shows, if there is one.
    fn last<R>(self, f: impl FnOnce(&mut Session) -> R) -> Option<R> {
        SESSIONS.with(|s| s.borrow_mut().iter_mut().rev().find(|s| s.of == self).map(f))
    }

    /// Cancel what runs, with nothing told or shown: its scope has ended.
    fn forget(self) {
        while let Some(session) = take(|s| s.of == self) {
            if session.asked && session.phase != Phase::Closing {
                ask(Ask::Cancel(session.id));
            }
        }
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
    /// Nothing once its scope has ended.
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

    /// Give session `id` this long in its phase, and no longer in the one
    /// before. The timer is this dictation's, whatever runs now.
    fn wait(self, id: u64, delay: Duration) {
        let timer = crate::reactive::run_owned(self.owner, || crate::clock::after(delay, move || overdue(id)));
        if let Some(before) = with(id, |s| s.timer.replace(timer)).flatten() {
            crate::clock::cancel(before);
        }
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

/// What `f` says of session `id`.
fn with<R>(id: u64, f: impl FnOnce(&mut Session) -> R) -> Option<R> {
    SESSIONS.with(|s| s.borrow_mut().iter_mut().find(|s| s.id == id).map(f))
}

/// The session that is `wanted`, which is gone now.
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

/// End session `id`, which runs, from this side: `why` is `None` for a
/// cancel. The platform closes what it has open.
fn close(id: u64, why: Option<EndReason>) {
    if with(id, |s| s.asked) == Some(true) {
        ask(Ask::Cancel(id));
        over(id, why);
    } else {
        with(id, |s| s.why = why);
        closed(id);
    }
}

/// Session `id` is over, whoever ended it, and waits for its microphone to
/// be let go. One that is over already keeps its first reason.
fn over(id: u64, why: Option<EndReason>) {
    let of = with(id, |s| {
        if s.phase == Phase::Closing {
            return None;
        }
        // The app stopped it, whatever came after.
        s.why = if s.phase == Phase::Finishing {
            why.map(|_| EndReason::Stopped)
        } else {
            why
        };
        s.phase = Phase::Closing;
        Some(s.of)
    });
    if let Some(of) = of.flatten() {
        of.wait(id, LET_GO);
        of.show(Phase::Closing, false);
    }
}

/// Session `id` holds nothing any more: give its words, unless it was
/// cancelled. Taking it out is what makes that once.
fn closed(id: u64) {
    let Some(session) = take(|s| s.id == id) else {
        return;
    };
    // A session started meanwhile is what is shown.
    let left = session.of.last(|s| s.phase);
    if left.is_none_or(|phase| phase == Phase::Closing) {
        session.of.show(left.unwrap_or(Phase::Idle), false);
    }
    if let Some(why) = session.why {
        session.of.ended.post(Ended {
            text: session.text,
            why,
        });
    }
}

/// The time session `id` had in its phase is up.
fn overdue(id: u64) {
    match with(id, |s| s.phase) {
        // It was not asked for, since another listens.
        Some(Phase::Asking) => close(id, Some(EndReason::Unavailable(Unavailable::Busy))),
        // The last words did not come.
        Some(Phase::Finishing) => close(id, Some(EndReason::Stopped)),
        // The platform does not answer.
        Some(Phase::Closing) => closed(id),
        Some(Phase::Idle | Phase::Listening) | None => {}
    }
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
            let of = with(id, |s| {
                (s.phase == Phase::Asking).then(|| {
                    s.phase = Phase::Listening;
                    s.of
                })
            });
            if let Some(of) = of.flatten() {
                of.phase.set(Phase::Listening);
            }
        }
        Heard::Text(text) => {
            let text: Rc<str> = text.into();
            let of = with(id, |s| {
                (s.phase != Phase::Closing).then(|| {
                    s.text = Rc::clone(&text);
                    s.of
                })
            });
            if let Some(of) = of.flatten() {
                of.text.set(text);
            }
        }
        Heard::Level(level) => {
            if let Some(of) = with(id, |s| (s.phase == Phase::Listening).then_some(s.of)).flatten() {
                of.level
                    .set(if level.is_finite() { level.clamp(0.0, 1.0) } else { 0.0 });
            }
        }
        Heard::Ended(why) => over(id, Some(why)),
        Heard::Closed => {
            if with(id, |s| s.phase) == Some(Phase::Closing) {
                closed(id);
            }
        }
    }
}
