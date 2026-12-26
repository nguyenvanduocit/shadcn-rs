//! A session of the system's speech recognizer (ADR-0061), as the platform
//! thread keeps it: what is asked of it ([`Ask`]), what the system's
//! callbacks say ([`Step`]), and what of that the app hears ([`Heard`]).
//!
//! Callbacks run on any thread. Each only posts a step with its session's
//! number to the platform thread, where one [`Recognizer`] judges it: a step
//! of a session that has ended is passed over, so nothing but the
//! [`Heard::Closed`] that says its microphone is let go comes after an
//! [`Heard::Ended`], and a permission given late opens nothing. The rules
//! are here, with no system call; the calls are behind [`System`].

use std::fmt;
use std::sync::Arc;

use crate::speech::{Ask, Availability, EndReason, Heard, Language, Listen, Transcript, Unavailable};

#[cfg(any(target_os = "macos", target_os = "ios"))]
use crate::listener::Listener;
#[cfg(not(any(target_os = "macos", target_os = "ios")))]
use Nothing as Listener;

/// What a callback of the system says, to be handed to
/// [`Recognizer::step`] on the platform thread.
pub struct Step(Inner);

/// How often the microphone is opened again when the system changes it before
/// any sound arrived, as it does when a headset turns its microphone on.
const REOPENS: u8 = 3;

/// How long a microphone may take to give its first sound.
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub(crate) const SLOW: std::time::Duration = std::time::Duration::from_secs(20);

/// The session's number, and what is said of it.
#[derive(Debug, PartialEq)]
pub(crate) enum Inner {
    /// The user answered whether speech may be recognized.
    Speech(u64, Permission),
    /// The user answered whether the microphone may be used.
    Microphone(u64, Permission),
    /// Sound arrived, this loud.
    Sound(u64, f32),
    /// The recognizer's words so far, whether they end with a pause, and
    /// whether they are its last.
    Words(u64, Words),
    /// The recognizer gave up, for its error's domain and code.
    GaveUp(u64, String),
    /// The input device changed, and the system stopped the microphone.
    InputChanged(u64),
    /// It is over, for this reason.
    Over(u64, EndReason),
    /// The microphone had [`crate::recognizer::SLOW`] to open. The call that
    /// opens it may never return.
    Slow(u64),
    /// The answer to [`System::close`]: nothing of the session is left open.
    Closed(u64),
    /// The app went to the background, or its window was hidden: whichever
    /// session there is.
    Hidden,
}

/// A result of the recognizer.
#[derive(PartialEq)]
pub(crate) struct Words {
    pub(crate) text: String,
    pub(crate) paused: bool,
    pub(crate) last: bool,
}

impl fmt::Debug for Words {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Words({} characters)", self.text.chars().count())
    }
}

/// It says what kind of step it is and never what was said.
impl fmt::Debug for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// How a callback hands its step to the platform thread.
pub(crate) type Post = Arc<dyn Fn(Step) + Send + Sync>;

pub(crate) fn post(to: &Post, inner: Inner) {
    to(Step(inner));
}

/// What the user allows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Permission {
    /// The user was not asked yet.
    Unasked,
    Allowed,
    Refused(Unavailable),
}

/// The calls a session makes. None may wait for the user or a device: the
/// answers come as steps.
pub(crate) trait System {
    /// Whether the app is in sight: on macOS not hidden, on iOS not in the
    /// background.
    fn in_sight(&self) -> bool;
    /// Why the system cannot listen for the language, whatever the user
    /// allows. Asks the user nothing.
    fn refuses(&self, language: &Language) -> Option<Unavailable>;
    /// Whether speech may be recognized, as the user said before.
    fn speech(&self) -> Permission;
    /// Whether the microphone may be used, as the user said before.
    fn microphone(&self) -> Permission;
    /// Ask the user; answered by [`Inner::Speech`].
    fn ask_speech(&mut self, id: u64);
    /// Ask the user; answered by [`Inner::Microphone`].
    fn ask_microphone(&mut self, id: u64);
    /// Open the microphone and recognize what it hears.
    fn open(&mut self, id: u64, listen: Listen);
    /// Whether it is inside the calls that open a microphone, with none
    /// open: they may never return, and [`Self::close`] is not answered
    /// before they do.
    fn is_opening(&self) -> bool;
    /// Open the microphone again for the session it is open for.
    fn reopen(&mut self, id: u64);
    /// Close the microphone now; the recognizer gives the last words.
    fn finish(&mut self, id: u64);
    /// Close the microphone and drop the recognizer's work; answered by
    /// [`Inner::Closed`], also where there is neither any more.
    fn close(&mut self, id: u64);
}

/// Where a session is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum At {
    /// The user is asked for speech recognition.
    Speech,
    /// The user is asked for the microphone.
    Microphone,
    /// The microphone opens; it was opened again this often.
    Opening(u8),
    Listening,
    /// The microphone is closed and the last words are awaited.
    Finishing,
}

struct Session {
    id: u64,
    at: At,
    listen: Listen,
    words: Transcript,
    /// The words the app was last told.
    told: String,
}

/// What the app is told, under its number.
type Told = Vec<(u64, Heard)>;

/// The system's recognizer, kept on the platform thread (the main thread).
/// It makes nothing before the first [`Ask::Start`]. Dropped, it closes the
/// microphone and says no more.
pub struct Recognizer {
    sessions: Sessions<Listener>,
}

impl Recognizer {
    /// `wake` is called on any thread with each step, to be handed to
    /// [`Self::step`] on the thread this is made on.
    pub fn new(wake: impl Fn(Step) + Send + Sync + 'static) -> Self {
        Self {
            sessions: Sessions::new(Listener::new(Arc::new(wake))),
        }
    }

    /// Why this Mac cannot recognize `language` itself, whatever the app's
    /// keys and permissions. Asks the user nothing (the live check).
    #[cfg(all(target_os = "macos", feature = "testing"))]
    pub fn refuses_language(language: &Language) -> Option<Unavailable> {
        crate::listener::recognizer(language).err()
    }

    /// Do what is asked; what the app is told at once. `shown` is whether
    /// the window is neither hidden nor minimised: a start needs one that is
    /// shown, though another may cover it.
    pub fn ask(&mut self, ask: Ask, shown: bool) -> Vec<(u64, Heard)> {
        self.sessions.ask(ask, shown)
    }

    /// Take what a callback said; what the app is told of it.
    pub fn step(&mut self, step: Step) -> Vec<(u64, Heard)> {
        self.sessions.step(step.0)
    }

    /// The window cannot be seen any more: end the session there is.
    pub fn hidden(&mut self) -> Vec<(u64, Heard)> {
        self.sessions.step(Inner::Hidden)
    }
}

struct Sessions<S: System> {
    system: S,
    session: Option<Session>,
    /// The sessions that are over and whose [`Inner::Closed`] is awaited.
    closing: Vec<u64>,
}

impl<S: System> Sessions<S> {
    fn new(system: S) -> Self {
        Self {
            system,
            session: None,
            closing: Vec::new(),
        }
    }

    fn ask(&mut self, ask: Ask, shown: bool) -> Told {
        match ask {
            Ask::Check(id, language) => vec![(id, Heard::Available(self.available(&language)))],
            // It was hidden before the start was read: no later notice of
            // that would end the session.
            Ask::Start(id, _) if !shown || !self.system.in_sight() => refused(id, EndReason::Background),
            Ask::Start(id, listen) => self.start(id, listen),
            Ask::Stop(id) => match self.running(id) {
                Some(session) if session.at == At::Listening => {
                    session.at = At::Finishing;
                    self.system.finish(id);
                    Told::new()
                }
                // It never listened, so there are no words to wait for.
                Some(session) if session.at != At::Finishing => self.end(id, EndReason::Stopped),
                // It has stopped, or ended before this was read.
                _ => Told::new(),
            },
            // One that has ended is closing already, or closed.
            Ask::Cancel(id) => match self.session.take_if(|s| s.id == id) {
                Some(session) => self.let_go(&session),
                None => Told::new(),
            },
        }
    }

    fn step(&mut self, step: Inner) -> Told {
        match step {
            Inner::Speech(id, said) if self.is(id, At::Speech) => self.allowed(id, said, At::Microphone),
            Inner::Microphone(id, said) if self.is(id, At::Microphone) => self.allowed(id, said, At::Opening(0)),
            Inner::Sound(id, level) => match self.running(id) {
                Some(session) if matches!(session.at, At::Opening(_)) => {
                    session.at = At::Listening;
                    vec![(id, Heard::Listening), (id, Heard::Level(level))]
                }
                Some(session) if session.at == At::Listening => vec![(id, Heard::Level(level))],
                _ => Told::new(),
            },
            Inner::Words(id, words) => self.heard(id, &words),
            Inner::GaveUp(id, error) => self.end(id, EndReason::Failed(error)),
            Inner::InputChanged(id) => match self.running(id) {
                // The microphone is closed already.
                Some(session) if session.at == At::Finishing => Told::new(),
                Some(session) => match session.at {
                    At::Opening(times) if times < REOPENS => {
                        session.at = At::Opening(times.saturating_add(1));
                        self.system.reopen(id);
                        Told::new()
                    }
                    _ => self.end(id, EndReason::InputChanged),
                },
                None => Told::new(),
            },
            Inner::Over(id, why) => self.end(id, why),
            Inner::Slow(id) => match self.running(id).map(|s| s.at) {
                Some(At::Opening(_)) => {
                    let stuck = self.system.is_opening();
                    let mut told = self.end(id, EndReason::Failed("the microphone does not open".to_owned()));
                    if stuck {
                        told.extend(self.step(Inner::Closed(id)));
                    }
                    told
                }
                _ => Told::new(),
            },
            Inner::Hidden => match &self.session {
                Some(session) => {
                    let id = session.id;
                    self.end(id, EndReason::Background)
                }
                None => Told::new(),
            },
            Inner::Closed(id) => {
                let before = self.closing.len();
                self.closing.retain(|c| *c != id);
                if self.closing.len() < before {
                    vec![(id, Heard::Closed)]
                } else {
                    Told::new()
                }
            }
            // An answer to a session that has ended.
            Inner::Speech(..) | Inner::Microphone(..) => Told::new(),
        }
    }

    fn available(&self, language: &Language) -> Availability {
        if let Some(why) = self.system.refuses(language) {
            return Availability::Unavailable(why);
        }
        match (self.system.speech(), self.system.microphone()) {
            (Permission::Refused(why), _) | (_, Permission::Refused(why)) => Availability::Unavailable(why),
            (Permission::Allowed, Permission::Allowed) => Availability::Ready,
            _ => Availability::WillAsk,
        }
    }

    fn start(&mut self, id: u64, listen: Listen) -> Told {
        // gui cancels one before it starts the next, so this is a caller's
        // mistake: the one that listens goes on.
        if self.session.is_some() {
            return refused(id, EndReason::Unavailable(Unavailable::Busy));
        }
        // Before the user is asked anything.
        if let Some(why) = self.system.refuses(&listen.language) {
            return refused(id, EndReason::Unavailable(why));
        }
        self.session = Some(Session {
            id,
            at: At::Speech,
            listen,
            words: Transcript::default(),
            told: String::new(),
        });
        let said = self.system.speech();
        self.allowed(id, said, At::Microphone)
    }

    /// The user allows what session `id` waited for, or not: `next` is where
    /// it goes on to.
    fn allowed(&mut self, id: u64, said: Permission, next: At) -> Told {
        match said {
            Permission::Refused(why) => self.end(id, EndReason::Unavailable(why)),
            Permission::Unasked => {
                match self.running(id).map(|s| s.at) {
                    Some(At::Speech) => self.system.ask_speech(id),
                    Some(At::Microphone) => self.system.ask_microphone(id),
                    _ => {}
                }
                Told::new()
            }
            Permission::Allowed => {
                let Some(session) = self.running(id) else {
                    return Told::new();
                };
                session.at = next;
                if next == At::Microphone {
                    let said = self.system.microphone();
                    return self.allowed(id, said, At::Opening(0));
                }
                let listen = session.listen.clone();
                self.system.open(id, listen);
                Told::new()
            }
        }
    }

    fn heard(&mut self, id: u64, words: &Words) -> Told {
        let Some(session) = self.running(id) else {
            return Told::new();
        };
        session.words.take(&words.text, words.paused);
        let text = session.words.text();
        let mut told = Told::new();
        if text != session.told {
            session.told.clone_from(&text);
            told.push((id, Heard::Text(text)));
        }
        if words.last {
            told.extend(self.end(id, EndReason::Failed("the recognizer ended by itself".to_owned())));
        }
        told
    }

    /// End session `id` and close what it has open. The app stopped one that
    /// waits for its last words, whatever came after.
    fn end(&mut self, id: u64, why: EndReason) -> Told {
        let Some(session) = self.session.take_if(|s| s.id == id) else {
            return Told::new();
        };
        let why = if session.at == At::Finishing {
            EndReason::Stopped
        } else {
            why
        };
        let mut told = vec![(id, Heard::Ended(why))];
        told.extend(self.let_go(&session));
        told
    }

    /// Close what a session that is over has open. It is [`Heard::Closed`]
    /// at once if the system was not told to open anything, else as the
    /// system answers.
    fn let_go(&mut self, session: &Session) -> Told {
        if matches!(session.at, At::Speech | At::Microphone) {
            return vec![(session.id, Heard::Closed)];
        }
        self.closing.push(session.id);
        self.system.close(session.id);
        Told::new()
    }

    fn running(&mut self, id: u64) -> Option<&mut Session> {
        self.session.as_mut().filter(|s| s.id == id)
    }

    fn is(&self, id: u64, at: At) -> bool {
        self.session.as_ref().is_some_and(|s| s.id == id && s.at == at)
    }
}

/// What is told of a start that opened nothing.
fn refused(id: u64, why: EndReason) -> Told {
    vec![(id, Heard::Ended(why)), (id, Heard::Closed)]
}

/// Whether the recognizer of the locale `got` is one for `asked`: the same
/// language, and the same region where both name one. Tags write `vi-VN`,
/// locales `vi_VN`, with a script between or an `@` after at times.
#[cfg_attr(
    not(any(target_os = "macos", target_os = "ios")),
    expect(dead_code, reason = "only Apple's recognizer falls back to another language")
)]
pub(crate) fn same_language(asked: &str, got: &str) -> bool {
    fn parts(tag: &str) -> (String, Option<String>) {
        let tag = tag.split('@').next().unwrap_or(tag).to_lowercase();
        let mut parts = tag.split(['-', '_']);
        let language = parts.next().unwrap_or_default().to_owned();
        let region = parts
            .find(|p| p.len() == 2 || p.len() == 3 && p.bytes().all(|b| b.is_ascii_digit()))
            .map(str::to_owned);
        (language, region)
    }
    let ((asked, here), (got, there)) = (parts(asked), parts(got));
    asked == got && (here.is_none() || there.is_none() || here == there)
}

/// A system with no recognizer that gui knows.
#[cfg(not(any(target_os = "macos", target_os = "ios")))]
pub(crate) struct Nothing;

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
impl Nothing {
    pub(crate) fn new(_: Post) -> Self {
        Self
    }
}

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
impl System for Nothing {
    fn in_sight(&self) -> bool {
        true
    }
    fn refuses(&self, _: &Language) -> Option<Unavailable> {
        Some(Unavailable::Unsupported)
    }
    fn speech(&self) -> Permission {
        Permission::Refused(Unavailable::Unsupported)
    }
    fn microphone(&self) -> Permission {
        Permission::Refused(Unavailable::Unsupported)
    }
    fn ask_speech(&mut self, _: u64) {}
    fn ask_microphone(&mut self, _: u64) {}
    fn open(&mut self, _: u64, _: Listen) {}
    fn is_opening(&self) -> bool {
        false
    }
    fn reopen(&mut self, _: u64) {}
    fn finish(&mut self, _: u64) {}
    fn close(&mut self, _: u64) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A system that writes down what it is asked and opens nothing.
    struct Fake {
        in_sight: bool,
        refuses: Option<Unavailable>,
        speech: Permission,
        microphone: Permission,
        calls: Vec<String>,
        /// The session whose microphone is open.
        open: Option<u64>,
        /// Whether the calls that open it have not returned.
        opening: bool,
    }

    impl System for Fake {
        fn in_sight(&self) -> bool {
            self.in_sight
        }
        fn refuses(&self, _: &Language) -> Option<Unavailable> {
            self.refuses.clone()
        }
        fn speech(&self) -> Permission {
            self.speech.clone()
        }
        fn microphone(&self) -> Permission {
            self.microphone.clone()
        }
        fn ask_speech(&mut self, id: u64) {
            self.calls.push(format!("ask speech {id}"));
        }
        fn ask_microphone(&mut self, id: u64) {
            self.calls.push(format!("ask microphone {id}"));
        }
        fn open(&mut self, id: u64, _: Listen) {
            assert_eq!(self.open, None, "opened for {id} while another has it");
            self.open = Some(id);
            self.calls.push(format!("open {id}"));
        }
        fn is_opening(&self) -> bool {
            self.opening
        }
        fn reopen(&mut self, id: u64) {
            assert_eq!(self.open, Some(id), "opened again for one that has none");
            self.calls.push(format!("reopen {id}"));
        }
        fn finish(&mut self, id: u64) {
            assert_eq!(self.open, Some(id), "finished one that is not open");
            self.open = None;
            self.calls.push(format!("finish {id}"));
        }
        fn close(&mut self, id: u64) {
            if self.open == Some(id) {
                self.open = None;
            }
            self.calls.push(format!("close {id}"));
        }
    }

    fn sessions(speech: Permission, microphone: Permission) -> Sessions<Fake> {
        Sessions::new(Fake {
            in_sight: true,
            refuses: None,
            speech,
            microphone,
            calls: Vec::new(),
            open: None,
            opening: false,
        })
    }

    fn start(s: &mut Sessions<Fake>, id: u64) -> Told {
        s.ask(Ask::Start(id, Listen::new(Language::VI_VN)), true)
    }

    fn words(text: &str, last: bool) -> Words {
        Words {
            text: text.to_owned(),
            paused: false,
            last,
        }
    }

    /// One that listens, with nothing asked of the user.
    fn listening() -> Sessions<Fake> {
        let mut s = sessions(Permission::Allowed, Permission::Allowed);
        assert_eq!(start(&mut s, 1), []);
        let told = s.step(Inner::Sound(1, 0.5));
        assert_eq!(told, [(1, Heard::Listening), (1, Heard::Level(0.5))]);
        s
    }

    #[test]
    fn the_microphone_closes_at_the_stop_and_what_comes_late_does_nothing() {
        let mut s = listening();
        assert_eq!(s.ask(Ask::Stop(1), true), []);
        assert_eq!(s.system.open, None, "closed at the stop, before the last words");
        // A buffer on its way, a second stop and a device that went.
        assert_eq!(s.step(Inner::Sound(1, 0.9)), []);
        assert_eq!(s.ask(Ask::Stop(1), true), []);
        assert_eq!(s.step(Inner::InputChanged(1)), []);
        assert_eq!(
            s.step(Inner::Words(1, words("xin chào", true))),
            [
                (1, Heard::Text("xin chào".to_owned())),
                (1, Heard::Ended(EndReason::Stopped))
            ]
        );
        assert_eq!(s.step(Inner::Closed(1)), [(1, Heard::Closed)]);
        let calls = s.system.calls.len();
        for ask in [Ask::Stop(1), Ask::Cancel(1)] {
            assert_eq!(s.ask(ask, true), []);
        }
        for step in [
            Inner::Sound(1, 0.9),
            Inner::Words(1, words("muộn", true)),
            Inner::GaveUp(1, "e 1".to_owned()),
            Inner::InputChanged(1),
            Inner::Over(1, EndReason::Limit),
            Inner::Slow(1),
            Inner::Closed(1),
            Inner::Hidden,
        ] {
            assert_eq!(s.step(step), []);
        }
        assert_eq!(s.system.calls.len(), calls, "nothing more is asked of the system");
    }

    #[test]
    fn a_cancel_after_a_stop_drops_the_last_words() {
        let mut s = listening();
        s.ask(Ask::Stop(1), true);
        assert_eq!(s.ask(Ask::Cancel(1), true), []);
        assert_eq!(s.system.calls, ["open 1", "finish 1", "close 1"]);
        assert_eq!(s.step(Inner::Words(1, words("muộn", true))), []);
        // The next one opens as the first did.
        start(&mut s, 2);
        assert_eq!(s.system.open, Some(2));
        assert_eq!(s.step(Inner::GaveUp(1, "e 1".to_owned())), []);
        assert_eq!(s.ask(Ask::Cancel(1), true), []);
        assert_eq!(s.system.open, Some(2), "the first one's end does not close the second");
        // The worker's answer for the first comes while the second runs.
        assert_eq!(s.step(Inner::Closed(1)), [(1, Heard::Closed)]);
        assert_eq!(s.step(Inner::Sound(2, 0.5)).len(), 2);
    }

    #[test]
    fn a_permission_given_to_a_session_that_ended_opens_nothing() {
        let mut s = sessions(Permission::Unasked, Permission::Unasked);
        start(&mut s, 1);
        // There is nothing to close, so nothing to wait for.
        assert_eq!(s.ask(Ask::Cancel(1), true), [(1, Heard::Closed)]);
        assert_eq!(s.step(Inner::Speech(1, Permission::Allowed)), []);
        // Nor for one started meanwhile, which has its own answer to come.
        start(&mut s, 2);
        assert_eq!(s.step(Inner::Speech(1, Permission::Allowed)), []);
        assert_eq!(s.step(Inner::Microphone(1, Permission::Allowed)), []);
        // An answer to a question that was not asked yet.
        assert_eq!(s.step(Inner::Microphone(2, Permission::Allowed)), []);
        assert_eq!(s.system.calls, ["ask speech 1", "ask speech 2"]);
        s.step(Inner::Speech(2, Permission::Allowed));
        assert_eq!(s.system.open, None);
        s.step(Inner::Microphone(2, Permission::Allowed));
        assert_eq!(s.system.open, Some(2));
        // A second answer opens nothing again.
        assert_eq!(s.step(Inner::Microphone(2, Permission::Allowed)), []);
    }

    #[test]
    fn a_refusal_ends_it_before_the_next_question() {
        let mut s = sessions(Permission::Unasked, Permission::Unasked);
        start(&mut s, 1);
        let denied = Permission::Refused(Unavailable::SpeechDenied);
        assert_eq!(
            s.step(Inner::Speech(1, denied)),
            refused(1, EndReason::Unavailable(Unavailable::SpeechDenied))
        );
        assert_eq!(s.system.calls, ["ask speech 1"]);

        let mut s = sessions(Permission::Unasked, Permission::Unasked);
        let why = Unavailable::MissingUsageKey(crate::speech::UsageKey::Microphone);
        s.system.refuses = Some(why.clone());
        assert_eq!(start(&mut s, 1), refused(1, EndReason::Unavailable(why.clone())));
        assert_eq!(
            s.ask(Ask::Check(2, Language::VI_VN), true),
            [(2, Heard::Available(Availability::Unavailable(why)))]
        );
        assert!(s.system.calls.is_empty(), "the user is asked nothing");
    }

    #[test]
    fn a_device_that_changes_as_it_opens_is_opened_again_and_later_ends_it() {
        let mut s = sessions(Permission::Allowed, Permission::Allowed);
        start(&mut s, 1);
        for _ in 0..REOPENS {
            assert_eq!(s.step(Inner::InputChanged(1)), []);
        }
        assert_eq!(s.system.calls, ["open 1", "reopen 1", "reopen 1", "reopen 1"]);
        let changed = [(1, Heard::Ended(EndReason::InputChanged))];
        assert_eq!(s.step(Inner::InputChanged(1)), changed);
        assert_eq!(s.system.open, None);
        assert_eq!(listening().step(Inner::InputChanged(1)), changed);
    }

    #[test]
    fn a_start_out_of_sight_asks_and_opens_nothing() {
        let hidden = refused(1, EndReason::Background);
        for (shown, in_sight) in [(false, true), (true, false)] {
            let mut s = sessions(Permission::Unasked, Permission::Allowed);
            s.system.in_sight = in_sight;
            assert_eq!(s.ask(Ask::Start(1, Listen::new(Language::VI_VN)), shown), hidden);
            assert!(s.system.calls.is_empty());
        }
        // Hidden while the user is asked: the late yes opens nothing.
        let mut s = sessions(Permission::Unasked, Permission::Allowed);
        start(&mut s, 1);
        assert_eq!(s.step(Inner::Hidden), hidden);
        assert_eq!(s.step(Inner::Speech(1, Permission::Allowed)), []);
        assert_eq!(s.system.open, None);
    }

    #[test]
    fn a_microphone_that_does_not_open_ends_it_and_one_that_did_is_left() {
        let mut s = sessions(Permission::Allowed, Permission::Allowed);
        start(&mut s, 1);
        s.system.opening = true;
        let why = EndReason::Failed("the microphone does not open".to_owned());
        // Its worker may be stuck for good, so its answer is not waited for,
        // and passed over should it come.
        assert_eq!(s.step(Inner::Slow(1)), refused(1, why.clone()));
        assert_eq!(s.system.calls, ["open 1", "close 1"]);
        assert_eq!(s.step(Inner::Closed(1)), []);
        // One that is open and silent, or waits to be opened again, may hold
        // the microphone, and its worker will answer.
        for changed in [false, true] {
            let mut s = sessions(Permission::Allowed, Permission::Allowed);
            start(&mut s, 1);
            if changed {
                s.step(Inner::InputChanged(1));
            }
            assert_eq!(s.step(Inner::Slow(1)), [(1, Heard::Ended(why.clone()))]);
            assert_eq!(s.step(Inner::Closed(1)), [(1, Heard::Closed)]);
        }
        assert_eq!(listening().step(Inner::Slow(1)), []);
    }

    /// Every end closes the microphone and is told once, and after it only
    /// that the microphone is let go, when the system says so.
    #[test]
    fn every_end_closes_the_microphone_and_is_told_once() {
        let ends = [
            (Inner::Over(1, EndReason::Limit), EndReason::Limit),
            (Inner::Over(1, EndReason::Interrupted), EndReason::Interrupted),
            (Inner::Hidden, EndReason::Background),
            (Inner::GaveUp(1, "e 1".to_owned()), EndReason::Failed("e 1".to_owned())),
        ];
        for (step, why) in ends {
            let mut s = listening();
            assert_eq!(s.step(step), [(1, Heard::Ended(why))]);
            assert_eq!(s.system.open, None);
            assert_eq!(s.step(Inner::Over(1, EndReason::Limit)), []);
            assert_eq!(s.step(Inner::Closed(1)), [(1, Heard::Closed)]);
            assert_eq!(s.step(Inner::Closed(1)), []);
        }
    }

    #[test]
    fn a_locale_is_the_language_asked_for_or_not() {
        for (asked, got, same) in [
            ("vi-VN", "vi_VN", true),
            ("vi-VN", "vi", true),
            ("en-US", "en_US@rg=vnzzzz", true),
            ("zh-CN", "zh_Hans_CN", true),
            ("en-US", "en_GB", false),
            ("vi-VN", "en_VN", false),
        ] {
            assert_eq!(same_language(asked, got), same, "{asked} {got}");
        }
    }

    #[test]
    fn a_step_shows_no_words() {
        let step = Step(Inner::Words(7, words("bí mật", false)));
        assert_eq!(format!("{step:?}"), "Words(7, Words(6 characters))");
    }
}
