//! Apple's side of a speech session (ADR-0061): the permissions, the
//! microphone (`AVAudioEngine`) and the recognizer (`SFSpeechRecognizer`),
//! which is required to work on the device alone.
//!
//! - The platform thread asks the user and watches for the window being
//!   hidden.
//! - One worker thread makes, uses and lets go of the engine, the request
//!   and the task, so none of them crosses a thread, and a microphone that
//!   takes long to open (Bluetooth) holds up nothing. It takes its orders
//!   one after another: a microphone is closed before the next opens.
//! - The tap runs on the audio thread. It hands each buffer to the request
//!   and copies no audio.
//!
//! Every callback posts a step and does nothing else
//! ([`crate::recognizer`]).

use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use block2::{DynBlock, RcBlock};
use objc2::AnyThread;
#[cfg(target_os = "ios")]
use objc2::Message;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject, Bool, NSObjectProtocol, ProtocolObject};
use objc2_avf_audio::{
    AVAudioApplication, AVAudioApplicationRecordPermission, AVAudioEngine,
    AVAudioEngineConfigurationChangeNotification, AVAudioFormat, AVAudioInputNode, AVAudioPCMBuffer, AVAudioTime,
};
use objc2_foundation::{
    NSArray, NSBundle, NSError, NSLocale, NSNotification, NSNotificationCenter, NSNotificationName, NSString,
};
use objc2_speech::{
    SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask,
    SFSpeechRecognitionTaskHint, SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus, SFTranscription,
};

use crate::recognizer::{Inner, Permission, Post, SLOW, System, Words, post, same_language};
use crate::speech::{EndReason, Language, Listen, Unavailable, UsageKey, level};

/// How long the microphone may give no sound at all, silence included,
/// before the session ends: a limit counted in audio would never come.
const DEAD: u32 = 10;
/// How often that is looked at.
const LOOK: Duration = Duration::from_secs(1);
/// How many names and terms Apple's header asks for at most.
const PHRASES: usize = 100;
/// The frames a tap is asked to give at once: the system gives 100 ms or more.
const FRAMES: u32 = 4096;

/// What the worker is told to do for a session.
enum Order {
    Open(u64, Listen),
    Reopen(u64),
    Finish(u64),
    Close(u64),
}

/// The platform thread's end of the worker, and what it watches.
pub(crate) struct Listener {
    to: Post,
    /// The session that may hear, 0 for none. A stop, a cancel and every end
    /// take it back at once: the tap then hands on no more audio, though the
    /// worker still has to close the microphone, and one that is being
    /// opened is not started, or is closed as its start returns.
    wanted: Arc<AtomicU64>,
    /// Whether the worker is inside the calls that open a microphone, which
    /// may never return. It holds no earlier one then.
    opening: Arc<AtomicBool>,
    worker: Option<Sender<Order>>,
    /// Told when the window or the app is hidden, from the first start on.
    hidden: Vec<Observer>,
}

impl Drop for Listener {
    /// The worker closes what is open as its orders end.
    fn drop(&mut self) {
        self.wanted.store(0, Ordering::Release);
    }
}

impl Listener {
    pub(crate) fn new(to: Post) -> Self {
        Self {
            to,
            wanted: Arc::default(),
            opening: Arc::default(),
            worker: None,
            hidden: Vec::new(),
        }
    }

    fn watch(&mut self) {
        if self.hidden.is_empty() {
            self.hidden = hides()
                .into_iter()
                .map(|name| {
                    let to = Arc::clone(&self.to);
                    Observer::new(name, None, move |_| post(&to, Inner::Hidden))
                })
                .collect();
        }
    }

    /// Whether there is a worker to take it.
    fn order(&mut self, order: Order) -> bool {
        self.worker.as_ref().is_some_and(|w| w.send(order).is_ok())
    }
}

impl System for Listener {
    #[cfg(target_os = "macos")]
    fn in_sight(&self) -> bool {
        objc2::MainThreadMarker::new()
            .is_some_and(|mtm| !objc2_app_kit::NSApplication::sharedApplication(mtm).isHidden())
    }

    #[cfg(target_os = "ios")]
    fn in_sight(&self) -> bool {
        use objc2_ui_kit::{UIApplication, UIApplicationState};
        objc2::MainThreadMarker::new().is_some_and(|mtm| {
            UIApplication::sharedApplication(mtm).applicationState() != UIApplicationState::Background
        })
    }

    fn refuses(&self, language: &Language) -> Option<Unavailable> {
        // The system ends a process that asks with no usage key.
        for key in [UsageKey::Microphone, UsageKey::SpeechRecognition] {
            if !has_key(key) {
                return Some(Unavailable::MissingUsageKey(key));
            }
        }
        // Since macOS 14 and iOS 17: naming it on an older one would panic.
        if AnyClass::get(c"AVAudioApplication").is_none() {
            return Some(Unavailable::Unsupported);
        }
        recognizer(language).err()
    }

    fn speech(&self) -> Permission {
        speech_permission(speech_status())
    }

    fn microphone(&self) -> Permission {
        let said = record_permission(&application());
        if said == AVAudioApplicationRecordPermission::Granted {
            Permission::Allowed
        } else if said == AVAudioApplicationRecordPermission::Undetermined {
            Permission::Unasked
        } else {
            Permission::Refused(Unavailable::MicrophoneDenied)
        }
    }

    fn ask_speech(&mut self, id: u64) {
        self.watch();
        let to = Arc::clone(&self.to);
        request_speech(&RcBlock::new(move |status| {
            // What is still not said after the user was asked is a no.
            let said = match speech_permission(status) {
                Permission::Unasked => Permission::Refused(Unavailable::SpeechDenied),
                said => said,
            };
            post(&to, Inner::Speech(id, said));
        }));
    }

    fn ask_microphone(&mut self, id: u64) {
        self.watch();
        let to = Arc::clone(&self.to);
        request_microphone(&RcBlock::new(move |granted: Bool| {
            let said = if granted.as_bool() {
                Permission::Allowed
            } else {
                Permission::Refused(Unavailable::MicrophoneDenied)
            };
            post(&to, Inner::Microphone(id, said));
        }));
    }

    fn open(&mut self, id: u64, listen: Listen) {
        self.watch();
        self.wanted.store(id, Ordering::Release);
        if self.worker.is_none() {
            let (orders, taken) = channel();
            let (to, wanted) = (Arc::clone(&self.to), Arc::clone(&self.wanted));
            let opening = Arc::clone(&self.opening);
            let spawned = std::thread::Builder::new().name("speech".to_owned()).spawn(move || {
                let worker = Worker {
                    to,
                    wanted,
                    opening,
                    listening: None,
                };
                worker.run(&taken);
            });
            if let Err(e) = spawned {
                let why = EndReason::Failed(format!("no thread: {:?}", e.kind()));
                return post(&self.to, Inner::Over(id, why));
            }
            self.worker = Some(orders);
        }
        // The worker cannot tell that its own call does not return.
        let to = Arc::clone(&self.to);
        let watches = std::thread::Builder::new()
            .name("speech opens".to_owned())
            .spawn(move || {
                std::thread::sleep(SLOW);
                post(&to, Inner::Slow(id));
            });
        // Nothing opens that would not be given up.
        if let Err(e) = watches {
            let why = EndReason::Failed(format!("no thread: {:?}", e.kind()));
            return post(&self.to, Inner::Over(id, why));
        }
        self.order(Order::Open(id, listen));
    }

    fn is_opening(&self) -> bool {
        self.opening.load(Ordering::Acquire)
    }

    fn reopen(&mut self, id: u64) {
        self.order(Order::Reopen(id));
    }

    fn finish(&mut self, id: u64) {
        self.wanted.store(0, Ordering::Release);
        self.order(Order::Finish(id));
    }

    fn close(&mut self, id: u64) {
        self.wanted.store(0, Ordering::Release);
        if !self.order(Order::Close(id)) {
            post(&self.to, Inner::Closed(id));
        }
    }
}

/// Whether the app's `Info.plist` says why it listens.
fn has_key(key: UsageKey) -> bool {
    NSBundle::mainBundle()
        .objectForInfoDictionaryKey(&NSString::from_str(key.name()))
        .and_then(|text| text.downcast::<NSString>().ok())
        .is_some_and(|text| !text.is_empty())
}

fn speech_permission(status: SFSpeechRecognizerAuthorizationStatus) -> Permission {
    if status == SFSpeechRecognizerAuthorizationStatus::Authorized {
        Permission::Allowed
    } else if status == SFSpeechRecognizerAuthorizationStatus::NotDetermined {
        Permission::Unasked
    } else if status == SFSpeechRecognizerAuthorizationStatus::Restricted {
        Permission::Refused(Unavailable::SpeechRestricted)
    } else {
        Permission::Refused(Unavailable::SpeechDenied)
    }
}

/// A recognizer that can recognize `language` on this device, or why there
/// is none. Asks the user nothing and starts nothing.
pub(crate) fn recognizer(language: &Language) -> Result<Retained<SFSpeechRecognizer>, Unavailable> {
    let locale = NSLocale::initWithLocaleIdentifier(NSLocale::alloc(), &NSString::from_str(language.tag()));
    let made = recognizer_of(&locale).ok_or(Unavailable::LanguageNotOnDevice)?;
    // It may fall back to another language.
    let got = locale_of(&made).localeIdentifier().to_string();
    if !same_language(language.tag(), &got) || !works_on_device(&made) {
        return Err(Unavailable::LanguageNotOnDevice);
    }
    // Whether it says so before the user allows speech is not known.
    if speech_status() == SFSpeechRecognizerAuthorizationStatus::Authorized && !is_ready(&made) {
        return Err(Unavailable::RecognizerNotReady);
    }
    Ok(made)
}

/// An error's domain and code. Its message may quote what was said.
fn named(error: &NSError) -> String {
    format!("{} {}", error.domain(), error.code())
}

/// The worker thread: what it holds is made, used and let go there.
struct Worker {
    to: Post,
    wanted: Arc<AtomicU64>,
    opening: Arc<AtomicBool>,
    listening: Option<Listening>,
}

/// A session as the worker holds it. Dropped, it closes the microphone, then
/// cancels the task.
struct Listening {
    id: u64,
    limit: Duration,
    microphone: Option<Microphone>,
    request: Retained<SFSpeechAudioBufferRecognitionRequest>,
    task: Option<Retained<SFSpeechRecognitionTask>>,
    recognizer: Retained<SFSpeechRecognizer>,
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.microphone = None;
        if let Some(task) = self.task.take() {
            cancel(&task);
        }
    }
}

impl Worker {
    fn run(mut self, orders: &Receiver<Order>) {
        loop {
            let microphone = self.listening.as_ref().and_then(|l| l.microphone.as_ref());
            let order = if microphone.is_some() {
                orders.recv_timeout(LOOK)
            } else {
                orders.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            let closes = match &order {
                Ok(Order::Close(id)) => Some(*id),
                _ => None,
            };
            // What the system's calls give goes at the end of each order.
            let over = autoreleasepool(|_| {
                match order {
                    Ok(order) => self.take(order),
                    Err(RecvTimeoutError::Timeout) => self.look(),
                    Err(RecvTimeoutError::Disconnected) => {
                        self.listening = None;
                        return true;
                    }
                }
                false
            });
            if over {
                return;
            }
            // After the pool: the engine may have been held by it until now.
            if let Some(id) = closes {
                post(&self.to, Inner::Closed(id));
            }
        }
    }

    fn take(&mut self, order: Order) {
        match order {
            Order::Open(id, listen) => {
                self.listening = None;
                self.opening.store(true, Ordering::Release);
                let opened = self.open(id, &listen);
                self.opening.store(false, Ordering::Release);
                if let Err(why) = opened {
                    self.listening = None;
                    post(&self.to, Inner::Over(id, why));
                }
            }
            Order::Reopen(id) => {
                let (to, wanted) = (&self.to, &self.wanted);
                if let Some(l) = self.listening.as_mut().filter(|l| l.id == id) {
                    // The change may be the app taking the audio session for
                    // something else, which opening again would undo.
                    #[cfg(target_os = "ios")]
                    if l.microphone.as_ref().is_some_and(|m| m.session.is_the_apps()) {
                        l.microphone = None;
                        return post(to, Inner::Over(id, EndReason::Interrupted));
                    }
                    // Closed first: there is one input.
                    l.microphone = None;
                    self.opening.store(true, Ordering::Release);
                    let opened = Microphone::open(id, l.limit, &l.request, to, wanted);
                    self.opening.store(false, Ordering::Release);
                    match opened {
                        Ok(microphone) => l.microphone = microphone,
                        Err(why) => post(to, Inner::Over(id, why)),
                    }
                }
            }
            Order::Finish(id) => {
                if let Some(l) = self.listening.as_mut().filter(|l| l.id == id) {
                    l.microphone = None;
                    end_audio(&l.request);
                }
            }
            Order::Close(id) => drop(self.listening.take_if(|l| l.id == id)),
        }
    }

    fn open(&mut self, id: u64, listen: &Listen) -> Result<(), EndReason> {
        let recognizer = recognizer(&listen.language).map_err(EndReason::Unavailable)?;
        let request = new_request();
        require_on_device(&request);
        set_dictation(&request);
        punctuate(&request);
        let phrases: Vec<_> = listen
            .phrases
            .iter()
            .take(PHRASES)
            .map(|p| NSString::from_str(p))
            .collect();
        set_phrases(&request, &NSArray::from_retained_slice(&phrases));
        if self.wanted.load(Ordering::Acquire) != id {
            return Ok(());
        }
        let listening = self.listening.insert(Listening {
            id,
            limit: listen.limit,
            microphone: None,
            request,
            task: None,
            recognizer,
        });
        let to = Arc::clone(&self.to);
        let result = RcBlock::new(move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
            if let Some(result) = given(result) {
                let words = Words {
                    text: text_of(&best(result)).to_string(),
                    paused: paused(result),
                    last: is_last(result),
                };
                post(&to, Inner::Words(id, words));
            }
            if let Some(error) = given(error) {
                post(&to, Inner::GaveUp(id, named(error)));
            }
        });
        // Before the microphone, as in Apple's sample: should this call not
        // return, no microphone is open.
        listening.task = Some(recognize(&listening.recognizer, &listening.request, &result));
        listening.microphone = Microphone::open(id, listen.limit, &listening.request, &self.to, &self.wanted)?;
        Ok(())
    }

    /// Close a microphone that is not wanted any more, should the platform
    /// thread be too busy to say so, and end a session whose microphone
    /// gives nothing.
    fn look(&mut self) {
        let Some(l) = &mut self.listening else { return };
        if self.wanted.load(Ordering::Acquire) != l.id {
            l.microphone = None;
            return;
        }
        if let Some(microphone) = &mut l.microphone
            && microphone.is_dead()
        {
            l.microphone = None;
            let why = EndReason::Failed("the microphone gives no sound".to_owned());
            post(&self.to, Inner::Over(l.id, why));
        }
    }
}

/// What one microphone may say. A session can open several, one after
/// another, and a callback of an earlier one can still run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Gate {
    /// The calls that open it have not returned: it hands on audio, and the
    /// session does not count as listening yet.
    #[default]
    Opening,
    Open,
    /// It says and hands on nothing more.
    Closed,
}

/// A microphone's gate. The tap holds it for each whole buffer, so once it is
/// closed nothing of that microphone follows.
type Gated = Arc<Mutex<Gate>>;

fn lock(gate: &Gated) -> MutexGuard<'_, Gate> {
    gate.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The open microphone. Dropped, it is closed: its tap is removed and the
/// engine stopped before the parts go, the audio session last.
struct Microphone {
    gate: Gated,
    /// How many buffers came.
    buffers: Arc<AtomicU64>,
    /// That number at the last look, and for how many looks it stood.
    seen: (u64, u32),
    /// Told when the system changes or takes the microphone.
    _observers: Vec<Observer>,
    input: Retained<AVAudioInputNode>,
    engine: Retained<AVAudioEngine>,
    #[cfg(target_os = "ios")]
    session: AudioSession,
}

impl Drop for Microphone {
    fn drop(&mut self) {
        // Let go again at once: the tap may wait for it as it is removed.
        *lock(&self.gate) = Gate::Closed;
        remove_tap(&self.input);
        stop(&self.engine);
    }
}

impl Microphone {
    /// Open it for session `id`; `None` if that one is not wanted any more.
    /// This can take a second or more.
    fn open(
        id: u64,
        limit: Duration,
        request: &Retained<SFSpeechAudioBufferRecognitionRequest>,
        to: &Post,
        wanted: &Arc<AtomicU64>,
    ) -> Result<Option<Self>, EndReason> {
        if wanted.load(Ordering::Acquire) != id {
            return Ok(None);
        }
        #[cfg(target_os = "ios")]
        let session = AudioSession::take()?;
        let engine = new_engine();
        let input = attempt(|| input_of(&engine))?;
        // The hardware's side says whether there is an input at all; the
        // other is what a tap hears.
        let (hardware, format) = attempt(|| (hardware_of(&input), format_of(&input)))?;
        let rate = rate_of(&format);
        let is_dead = |f: &AVAudioFormat| rate_of(f) <= 0.0 || channels_of(f) == 0;
        if is_dead(&hardware) || is_dead(&format) {
            return Err(EndReason::Unavailable(Unavailable::NoInputDevice));
        }
        let gate = Gated::default();
        let microphone = Self {
            buffers: Arc::default(),
            seen: (0, 0),
            _observers: watch_microphone(id, &engine, &gate, to),
            gate,
            input,
            engine,
            #[cfg(target_os = "ios")]
            session,
        };
        let tap = {
            let (to, request) = (Arc::clone(to), request.clone());
            let (wanted, buffers) = (Arc::clone(wanted), Arc::clone(&microphone.buffers));
            let gate = Arc::clone(&microphone.gate);
            let heard = AtomicU64::new(0);
            let limit = micros(limit);
            RcBlock::new(move |buffer: NonNull<AVAudioPCMBuffer>, _: NonNull<AVAudioTime>| {
                let Some(buffer) = given(buffer.as_ptr()) else { return };
                let gate = lock(&gate);
                // A stop that comes after this leaves this one buffer, which
                // was recorded before it, to be handed on. The platform
                // thread does not wait for that.
                if *gate == Gate::Closed || wanted.load(Ordering::Acquire) != id {
                    return;
                }
                append(&request, buffer);
                buffers.fetch_add(1, Ordering::Relaxed);
                if *gate == Gate::Open {
                    post(&to, Inner::Sound(id, loudness(buffer)));
                }
                let long = Duration::try_from_secs_f64(f64::from(frames_of(buffer)) / rate).unwrap_or_default();
                let before = heard.fetch_add(micros(long), Ordering::Relaxed);
                let full = before.saturating_add(micros(long)) >= limit;
                if full
                    && wanted
                        .compare_exchange(id, 0, Ordering::AcqRel, Ordering::Acquire)
                        .is_ok()
                {
                    post(&to, Inner::Over(id, EndReason::Limit));
                }
            })
        };
        attempt(|| install_tap(&microphone.input, &tap))?;
        if wanted.load(Ordering::Acquire) != id {
            return Ok(None);
        }
        attempt(|| start(&microphone.engine))?.map_err(|e| EndReason::Failed(named(&e)))?;
        // Cancelled as it opened: closed again here.
        if wanted.load(Ordering::Acquire) != id {
            return Ok(None);
        }
        // The input may have changed as it opened: then it stays closed, and
        // the platform thread asks for the next.
        let mut gate = lock(&microphone.gate);
        if *gate == Gate::Opening {
            *gate = Gate::Open;
        }
        drop(gate);
        Ok(Some(microphone))
    }

    /// Whether no buffer came for [`DEAD`] looks in a row.
    fn is_dead(&mut self) -> bool {
        let now = self.buffers.load(Ordering::Relaxed);
        let (before, looks) = self.seen;
        let looks = if now == before { looks.saturating_add(1) } else { 0 };
        self.seen = (now, looks);
        looks >= DEAD
    }
}

/// Run calls of the audio system that raise an Objective-C exception, which
/// would end the process, when the input goes away under them.
fn attempt<R>(calls: impl FnOnce() -> R) -> Result<R, EndReason> {
    objc2::exception::catch(std::panic::AssertUnwindSafe(calls))
        .map_err(|_| EndReason::Failed("the audio system raised an exception".to_owned()))
}

fn micros(time: Duration) -> u64 {
    u64::try_from(time.as_micros()).unwrap_or(u64::MAX)
}

/// How loud a buffer's first channel is, 0 to 1.
fn loudness(buffer: &AVAudioPCMBuffer) -> f32 {
    let frames = usize::try_from(frames_of(buffer)).unwrap_or(0);
    let stride = stride_of(buffer).max(1);
    // The last frame's sample is the last one that is read.
    let Some(length) = frames
        .checked_sub(1)
        .and_then(|last| last.checked_mul(stride)?.checked_add(1))
    else {
        return 0.0;
    };
    let Some(first) = given(channels(buffer)) else {
        return 0.0;
    };
    level(samples(buffer, *first, length).iter().step_by(stride).copied())
}

/// Tell of the engine's input changing, and on iOS of a call or another app
/// taking the microphone.
fn watch_microphone(id: u64, engine: &AVAudioEngine, gate: &Gated, to: &Post) -> Vec<Observer> {
    let (changed, gate) = (Arc::clone(to), Arc::clone(gate));
    let observers = vec![Observer::new(configuration_changed(), Some(engine), move |_| {
        // The system stopped this one. No sound of it comes after the
        // change, which would pass for the next one's, and it is told once.
        let mut gate = lock(&gate);
        if *gate != Gate::Closed {
            *gate = Gate::Closed;
            post(&changed, Inner::InputChanged(id));
        }
    })];
    #[cfg(target_os = "ios")]
    let observers = {
        let (mut observers, taken) = (observers, Arc::clone(to));
        if let Some(name) = interrupted() {
            observers.push(Observer::new(name, None, move |note| {
                if began(note) {
                    post(&taken, Inner::Over(id, EndReason::Interrupted));
                }
            }));
        }
        observers
    };
    observers
}

/// A block the notification centre calls, until this is dropped.
struct Observer(Retained<ProtocolObject<dyn NSObjectProtocol>>);

impl Observer {
    /// Have `on` called on whatever thread posts `name`, for `of` alone if
    /// there is one.
    fn new(
        name: &NSNotificationName,
        of: Option<&AVAudioEngine>,
        on: impl Fn(&NSNotification) + Send + Sync + 'static,
    ) -> Self {
        let block = RcBlock::new(move |note: NonNull<NSNotification>| {
            if let Some(note) = given(note.as_ptr()) {
                on(note);
            }
        });
        Self(observe(name, of, &block))
    }
}

impl Drop for Observer {
    fn drop(&mut self) {
        unobserve(&self.0);
    }
}

/// The notifications that the app or its window went out of sight. On macOS
/// one behind another app's is still in sight.
#[cfg(target_os = "macos")]
fn hides() -> [&'static NSNotificationName; 2] {
    [app_hidden(), window_minimised()]
}

/// The notification that the app went to the background. That it stopped
/// being active says less: a permission dialog does that too.
#[cfg(target_os = "ios")]
fn hides() -> [&'static NSNotificationName; 1] {
    [entered_background()]
}

/// The app's audio session (iOS), recording alone while this is held. As it
/// goes, the session has what it had, and other apps are told that they can
/// play on; unless the app gave it another use meanwhile, as for a call:
/// then it is the app's, and is left alone.
#[cfg(target_os = "ios")]
struct AudioSession {
    session: Retained<objc2_avf_audio::AVAudioSession>,
    before: Category,
    /// What it has for the recording, as the system reads it back.
    ours: Category,
    /// Whether it was activated for the recording: only then is it
    /// deactivated.
    active: bool,
}

/// What an audio session is used for.
#[cfg(target_os = "ios")]
#[derive(PartialEq)]
struct Category {
    category: Retained<NSString>,
    mode: Retained<NSString>,
    options: objc2_avf_audio::AVAudioSessionCategoryOptions,
}

#[cfg(target_os = "ios")]
impl Category {
    fn of(session: &objc2_avf_audio::AVAudioSession) -> Self {
        Self {
            category: category_of(session),
            mode: mode_of(session),
            options: options_of(session),
        }
    }
}

#[cfg(target_os = "ios")]
impl AudioSession {
    fn take() -> Result<Self, EndReason> {
        let failed = |e: Retained<NSError>| EndReason::Failed(named(&e));
        let (Some(record), Some(plain)) = (recording(), plain_mode()) else {
            return Err(EndReason::Unavailable(Unavailable::Unsupported));
        };
        let session = audio_session();
        let before = Category::of(&session);
        let record = Category {
            category: record.retain(),
            mode: plain.retain(),
            options: objc2_avf_audio::AVAudioSessionCategoryOptions::empty(),
        };
        // Refused, the session is as it was.
        set_category(&session, &record).map_err(failed)?;
        let ours = Category::of(&session);
        // The app gave it another use in between.
        if ours.category != record.category {
            return Err(EndReason::Interrupted);
        }
        let mut taken = Self {
            ours,
            session,
            before,
            active: false,
        };
        activate(&taken.session).map_err(failed)?;
        taken.active = true;
        Ok(taken)
    }

    /// Whether the app gave the session another use since it was taken.
    fn is_the_apps(&self) -> bool {
        Category::of(&self.session) != self.ours
    }
}

#[cfg(target_os = "ios")]
impl Drop for AudioSession {
    fn drop(&mut self) {
        if self.is_the_apps() {
            return;
        }
        if self.active {
            deactivate(&self.session).ok();
        }
        set_category(&self.session, &self.before).ok();
    }
}

/// Whether an interruption began, rather than ended.
#[cfg(target_os = "ios")]
fn began(note: &NSNotification) -> bool {
    let kind = note
        .userInfo()
        .zip(interruption_kind())
        .and_then(|(info, key)| info.objectForKey(key))
        .and_then(|kind| kind.downcast::<objc2_foundation::NSNumber>().ok());
    kind.is_some_and(|k| k.as_usize() == objc2_avf_audio::AVAudioSessionInterruptionType::Began.0)
}

// The system's calls. Each is one site of ADR-0029.

/// What a callback was handed, for the call; `None` for null.
#[expect(unsafe_code, reason = "dereferences what a callback is handed (ADR-0029, site 63)")]
fn given<'a, T>(handed: *mut T) -> Option<&'a T> {
    // SAFETY: every caller passes a pointer the system handed a block, or a
    // buffer's channel table, null or valid for the call, and uses the
    // reference within it alone.
    unsafe { handed.as_ref() }
}

#[expect(unsafe_code, reason = "reads the speech permission (ADR-0029, site 64)")]
fn speech_status() -> SFSpeechRecognizerAuthorizationStatus {
    // SAFETY: a class getter with no argument, which asks the user nothing.
    unsafe { SFSpeechRecognizer::authorizationStatus() }
}

#[expect(unsafe_code, reason = "asks the user for speech recognition (ADR-0029, site 65)")]
fn request_speech(answer: &DynBlock<dyn Fn(SFSpeechRecognizerAuthorizationStatus)>) {
    // SAFETY: the block captures an `Arc<dyn Fn + Send + Sync>` and a
    // number, so it may run on any thread; the system copies it. The usage
    // key, without which the process would be ended, was found before
    // (`System::refuses`, which every start asks first).
    unsafe { SFSpeechRecognizer::requestAuthorization(answer) }
}

#[expect(
    unsafe_code,
    reason = "the application object of the audio system (ADR-0029, site 66)"
)]
fn application() -> Retained<AVAudioApplication> {
    // SAFETY: a class getter with no argument. `System::refuses` found the
    // class, which came with macOS 14 and iOS 17.
    unsafe { AVAudioApplication::sharedInstance() }
}

#[expect(unsafe_code, reason = "reads the microphone permission (ADR-0029, site 67)")]
fn record_permission(of: &AVAudioApplication) -> AVAudioApplicationRecordPermission {
    // SAFETY: a getter with no argument, which asks the user nothing.
    unsafe { of.recordPermission() }
}

#[expect(unsafe_code, reason = "asks the user for the microphone (ADR-0029, site 68)")]
fn request_microphone(answer: &DynBlock<dyn Fn(Bool)>) {
    // SAFETY: as `request_speech`'s block and usage key.
    unsafe { AVAudioApplication::requestRecordPermissionWithCompletionHandler(answer) }
}

#[expect(unsafe_code, reason = "makes a recognizer for a language (ADR-0029, site 69)")]
fn recognizer_of(locale: &NSLocale) -> Option<Retained<SFSpeechRecognizer>> {
    // SAFETY: an initializer of a fresh allocation with a live locale; nil,
    // for a language it has not, is `None`.
    unsafe { SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), locale) }
}

#[expect(unsafe_code, reason = "reads a recognizer's language (ADR-0029, site 70)")]
fn locale_of(recognizer: &SFSpeechRecognizer) -> Retained<NSLocale> {
    // SAFETY: a getter with no argument.
    unsafe { recognizer.locale() }
}

#[expect(
    unsafe_code,
    reason = "reads whether a recognizer works on the device (ADR-0029, site 71)"
)]
fn works_on_device(recognizer: &SFSpeechRecognizer) -> bool {
    // SAFETY: a getter with no argument.
    unsafe { recognizer.supportsOnDeviceRecognition() }
}

#[expect(unsafe_code, reason = "reads whether a recognizer is ready (ADR-0029, site 72)")]
fn is_ready(recognizer: &SFSpeechRecognizer) -> bool {
    // SAFETY: a getter with no argument.
    unsafe { recognizer.isAvailable() }
}

#[expect(unsafe_code, reason = "makes a recognition request (ADR-0029, site 73)")]
fn new_request() -> Retained<SFSpeechAudioBufferRecognitionRequest> {
    // SAFETY: `+new` of a class with no required argument.
    unsafe { SFSpeechAudioBufferRecognitionRequest::new() }
}

/// Have the audio stay on the device.
#[expect(unsafe_code, reason = "requires recognition on the device (ADR-0029, site 74)")]
fn require_on_device(request: &SFSpeechAudioBufferRecognitionRequest) {
    // SAFETY: a setter of a plain value, before the request is used.
    unsafe { request.setRequiresOnDeviceRecognition(true) }
}

#[expect(unsafe_code, reason = "says that a request is dictation (ADR-0029, site 75)")]
fn set_dictation(request: &SFSpeechAudioBufferRecognitionRequest) {
    // SAFETY: a setter of one of the header's values, before the request is used.
    unsafe { request.setTaskHint(SFSpeechRecognitionTaskHint::Dictation) }
}

#[expect(unsafe_code, reason = "asks for punctuation (ADR-0029, site 76)")]
fn punctuate(request: &SFSpeechAudioBufferRecognitionRequest) {
    // SAFETY: a setter of a plain value (macOS 13 and iOS 16, below what
    // `System::refuses` lets through), before the request is used.
    unsafe { request.setAddsPunctuation(true) }
}

#[expect(unsafe_code, reason = "names terms to favour (ADR-0029, site 77)")]
fn set_phrases(request: &SFSpeechAudioBufferRecognitionRequest, phrases: &NSArray<NSString>) {
    // SAFETY: a setter that copies an array of strings, before the request
    // is used.
    unsafe { request.setContextualStrings(phrases) }
}

#[expect(unsafe_code, reason = "starts a recognition task (ADR-0029, site 78)")]
fn recognize(
    recognizer: &SFSpeechRecognizer,
    request: &SFSpeechAudioBufferRecognitionRequest,
    result: &DynBlock<dyn Fn(*mut SFSpeechRecognitionResult, *mut NSError)>,
) -> Retained<SFSpeechRecognitionTask> {
    // SAFETY: the request is new and used for this task alone; the block
    // captures an `Arc<dyn Fn + Send + Sync>` and a number, so it may run on
    // the recognizer's queue; the system copies it.
    unsafe { recognizer.recognitionTaskWithRequest_resultHandler(request, result) }
}

#[expect(unsafe_code, reason = "cancels a recognition task (ADR-0029, site 79)")]
fn cancel(task: &SFSpeechRecognitionTask) {
    // SAFETY: a method with no argument, on the thread that made the task;
    // one that is done passes it over.
    unsafe { task.cancel() }
}

#[expect(unsafe_code, reason = "reads a result's best words (ADR-0029, site 80)")]
fn best(result: &SFSpeechRecognitionResult) -> Retained<SFTranscription> {
    // SAFETY: a getter with no argument of an immutable result.
    unsafe { result.bestTranscription() }
}

#[expect(unsafe_code, reason = "reads the words' text (ADR-0029, site 81)")]
fn text_of(words: &SFTranscription) -> Retained<NSString> {
    // SAFETY: a getter with no argument of an immutable value.
    unsafe { words.formattedString() }
}

#[expect(unsafe_code, reason = "reads whether a result is the last (ADR-0029, site 82)")]
fn is_last(result: &SFSpeechRecognitionResult) -> bool {
    // SAFETY: a getter with no argument of an immutable result.
    unsafe { result.isFinal() }
}

/// Whether a result ends with a pause: only then has it metadata.
#[expect(unsafe_code, reason = "reads whether a result has metadata (ADR-0029, site 83)")]
fn paused(result: &SFSpeechRecognitionResult) -> bool {
    // SAFETY: a getter with no argument of an immutable result.
    unsafe { result.speechRecognitionMetadata() }.is_some()
}

#[expect(unsafe_code, reason = "hands a buffer to the request (ADR-0029, site 84)")]
fn append(request: &SFSpeechAudioBufferRecognitionRequest, buffer: &AVAudioPCMBuffer) {
    // SAFETY: Apple's own example appends from the tap, as this does; the
    // buffer is the tap's, valid for the call, and the request keeps what it
    // needs of it.
    unsafe { request.appendAudioPCMBuffer(buffer) }
}

#[expect(unsafe_code, reason = "says that no more audio comes (ADR-0029, site 85)")]
fn end_audio(request: &SFSpeechAudioBufferRecognitionRequest) {
    // SAFETY: a method with no argument, called once the tap is removed and
    // the engine stopped.
    unsafe { request.endAudio() }
}

#[expect(unsafe_code, reason = "makes an audio engine (ADR-0029, site 86)")]
fn new_engine() -> Retained<AVAudioEngine> {
    // SAFETY: `+new` of a class with no required argument.
    unsafe { AVAudioEngine::new() }
}

#[expect(unsafe_code, reason = "gets an engine's input (ADR-0029, site 87)")]
fn input_of(engine: &AVAudioEngine) -> Retained<AVAudioInputNode> {
    // SAFETY: a getter with no argument, on the thread that made the engine,
    // once the user has allowed the microphone.
    unsafe { engine.inputNode() }
}

/// The format of the hardware behind an input: no rate or no channels when
/// there is none.
#[expect(unsafe_code, reason = "reads an input's hardware format (ADR-0029, site 116)")]
fn hardware_of(input: &AVAudioInputNode) -> Retained<AVAudioFormat> {
    // SAFETY: an input node's hardware is its input bus 0.
    unsafe { input.inputFormatForBus(0) }
}

#[expect(unsafe_code, reason = "reads an input's format (ADR-0029, site 88)")]
fn format_of(input: &AVAudioInputNode) -> Retained<AVAudioFormat> {
    // SAFETY: an input node has one output bus, 0.
    unsafe { input.outputFormatForBus(0) }
}

#[expect(unsafe_code, reason = "reads a format's rate (ADR-0029, site 89)")]
fn rate_of(format: &AVAudioFormat) -> f64 {
    // SAFETY: a getter with no argument of an immutable format.
    unsafe { format.sampleRate() }
}

#[expect(unsafe_code, reason = "reads a format's channels (ADR-0029, site 90)")]
fn channels_of(format: &AVAudioFormat) -> u32 {
    // SAFETY: a getter with no argument of an immutable format.
    unsafe { format.channelCount() }
}

#[expect(unsafe_code, reason = "taps an engine's input (ADR-0029, site 91)")]
fn install_tap(input: &AVAudioInputNode, tap: &RcBlock<dyn Fn(NonNull<AVAudioPCMBuffer>, NonNull<AVAudioTime>)>) {
    // SAFETY: bus 0 of a new engine's input has no tap yet, and its format
    // was found to have a rate and channels; with no format given, the tap
    // has the bus's own. The block may run on the audio thread: it captures
    // atomics, a mutex, numbers, an `Arc<dyn Fn + Send + Sync>` and the
    // request, which takes buffers there. The node copies it and keeps it until the
    // tap is removed.
    unsafe { input.installTapOnBus_bufferSize_format_block(0, FRAMES, None, RcBlock::as_ptr(tap)) }
}

#[expect(unsafe_code, reason = "removes the tap (ADR-0029, site 92)")]
fn remove_tap(input: &AVAudioInputNode) {
    // SAFETY: bus 0 of an input node; with no tap on it this does nothing.
    unsafe { input.removeTapOnBus(0) }
}

#[expect(unsafe_code, reason = "starts an engine (ADR-0029, site 93)")]
fn start(engine: &AVAudioEngine) -> Result<(), Retained<NSError>> {
    // SAFETY: a method with no argument but the error it gives, on the
    // thread that made the engine.
    unsafe { engine.startAndReturnError() }
}

#[expect(unsafe_code, reason = "stops an engine (ADR-0029, site 94)")]
fn stop(engine: &AVAudioEngine) {
    // SAFETY: a method with no argument, on the thread that made the engine;
    // one that does not run passes it over.
    unsafe { engine.stop() }
}

#[expect(unsafe_code, reason = "reads a buffer's length (ADR-0029, site 95)")]
fn frames_of(buffer: &AVAudioPCMBuffer) -> u32 {
    // SAFETY: a getter with no argument.
    unsafe { buffer.frameLength() }
}

#[expect(unsafe_code, reason = "reads how a buffer's samples are spaced (ADR-0029, site 96)")]
fn stride_of(buffer: &AVAudioPCMBuffer) -> usize {
    // SAFETY: a getter with no argument.
    unsafe { buffer.stride() }
}

/// A buffer's channels, null if its samples are not floats.
#[expect(unsafe_code, reason = "gets a buffer's channel table (ADR-0029, site 97)")]
fn channels(buffer: &AVAudioPCMBuffer) -> *mut NonNull<f32> {
    // SAFETY: a getter with no argument.
    unsafe { buffer.floatChannelData() }
}

/// The samples of a buffer's channel, from its first frame's to its last's.
#[expect(unsafe_code, reason = "reads a buffer's samples (ADR-0029, site 98)")]
fn samples(_of: &AVAudioPCMBuffer, channel: NonNull<f32>, length: usize) -> &[f32] {
    // SAFETY: `channel` is the first of the table of `_of`, which the slice
    // borrows; each frame has a sample there, a stride apart, and `length`
    // reaches to the last one's. Nothing writes to a buffer handed to a tap.
    unsafe { std::slice::from_raw_parts(channel.as_ptr(), length) }
}

#[expect(unsafe_code, reason = "reads an extern static of AVFAudio (ADR-0029, site 99)")]
fn configuration_changed() -> &'static NSNotificationName {
    // SAFETY: an immutable constant the framework sets as it loads.
    unsafe { AVAudioEngineConfigurationChangeNotification }
}

#[expect(
    unsafe_code,
    reason = "registers a block with the notification centre (ADR-0029, site 100)"
)]
fn observe(
    name: &NSNotificationName,
    of: Option<&AVAudioEngine>,
    block: &DynBlock<dyn Fn(NonNull<NSNotification>)>,
) -> Retained<ProtocolObject<dyn NSObjectProtocol>> {
    let of = of.map(|engine| -> &AnyObject { engine.as_ref() });
    // SAFETY: the block's captures are `Send + Sync` (`Observer::new` asks
    // for it), so it may run on whatever thread posts; an object is only
    // compared by the centre, which copies the block and keeps it until the
    // observer is removed.
    unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(Some(name), of, None, block)
    }
}

#[expect(
    unsafe_code,
    reason = "removes the observer from the notification centre (ADR-0029, site 101)"
)]
fn unobserve(observer: &ProtocolObject<dyn NSObjectProtocol>) {
    let observer: &AnyObject = observer.as_ref();
    // SAFETY: `observer` is the token `observe` got from this centre.
    unsafe { NSNotificationCenter::defaultCenter().removeObserver(observer) }
}

#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "reads an extern static of AppKit (ADR-0029, site 102)")]
fn app_hidden() -> &'static NSNotificationName {
    // SAFETY: an immutable constant the framework sets as it loads.
    unsafe { objc2_app_kit::NSApplicationDidHideNotification }
}

#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "reads an extern static of AppKit (ADR-0029, site 103)")]
fn window_minimised() -> &'static NSNotificationName {
    // SAFETY: an immutable constant the framework sets as it loads.
    unsafe { objc2_app_kit::NSWindowDidMiniaturizeNotification }
}

#[cfg(target_os = "ios")]
#[expect(unsafe_code, reason = "reads an extern static of UIKit (ADR-0029, site 104)")]
fn entered_background() -> &'static NSNotificationName {
    // SAFETY: an immutable constant the framework sets as it loads.
    unsafe { objc2_ui_kit::UIApplicationDidEnterBackgroundNotification }
}

#[cfg(target_os = "ios")]
#[expect(unsafe_code, reason = "reads an extern static of AVFAudio (ADR-0029, site 105)")]
fn interrupted() -> Option<&'static NSNotificationName> {
    // SAFETY: an immutable constant the framework sets as it loads.
    unsafe { objc2_avf_audio::AVAudioSessionInterruptionNotification }
}

#[cfg(target_os = "ios")]
#[expect(unsafe_code, reason = "reads an extern static of AVFAudio (ADR-0029, site 106)")]
fn interruption_kind() -> Option<&'static NSString> {
    // SAFETY: an immutable constant the framework sets as it loads.
    unsafe { objc2_avf_audio::AVAudioSessionInterruptionTypeKey }
}

#[cfg(target_os = "ios")]
#[expect(unsafe_code, reason = "reads an extern static of AVFAudio (ADR-0029, site 107)")]
fn recording() -> Option<&'static NSString> {
    // SAFETY: an immutable constant the framework sets as it loads.
    unsafe { objc2_avf_audio::AVAudioSessionCategoryRecord }
}

#[cfg(target_os = "ios")]
#[expect(unsafe_code, reason = "reads an extern static of AVFAudio (ADR-0029, site 108)")]
fn plain_mode() -> Option<&'static NSString> {
    // SAFETY: an immutable constant the framework sets as it loads.
    unsafe { objc2_avf_audio::AVAudioSessionModeDefault }
}

#[cfg(target_os = "ios")]
#[expect(unsafe_code, reason = "gets the app's audio session (ADR-0029, site 109)")]
fn audio_session() -> Retained<objc2_avf_audio::AVAudioSession> {
    // SAFETY: a class getter with no argument.
    unsafe { objc2_avf_audio::AVAudioSession::sharedInstance() }
}

#[cfg(target_os = "ios")]
#[expect(unsafe_code, reason = "reads the audio session's category (ADR-0029, site 110)")]
fn category_of(session: &objc2_avf_audio::AVAudioSession) -> Retained<NSString> {
    // SAFETY: a getter with no argument.
    unsafe { session.category() }
}

#[cfg(target_os = "ios")]
#[expect(unsafe_code, reason = "reads the audio session's mode (ADR-0029, site 111)")]
fn mode_of(session: &objc2_avf_audio::AVAudioSession) -> Retained<NSString> {
    // SAFETY: a getter with no argument.
    unsafe { session.mode() }
}

#[cfg(target_os = "ios")]
#[expect(unsafe_code, reason = "reads the audio session's options (ADR-0029, site 112)")]
fn options_of(session: &objc2_avf_audio::AVAudioSession) -> objc2_avf_audio::AVAudioSessionCategoryOptions {
    // SAFETY: a getter with no argument.
    unsafe { session.categoryOptions() }
}

#[cfg(target_os = "ios")]
#[expect(unsafe_code, reason = "sets what the audio session is for (ADR-0029, site 113)")]
fn set_category(session: &objc2_avf_audio::AVAudioSession, to: &Category) -> Result<(), Retained<NSError>> {
    // SAFETY: a category and a mode of the header's, or what the session had.
    unsafe { session.setCategory_mode_options_error(&to.category, &to.mode, to.options) }
}

#[cfg(target_os = "ios")]
#[expect(unsafe_code, reason = "activates the audio session (ADR-0029, site 114)")]
fn activate(session: &objc2_avf_audio::AVAudioSession) -> Result<(), Retained<NSError>> {
    // SAFETY: a plain value, off the main thread, as Apple advises.
    unsafe { session.setActive_error(true) }
}

#[cfg(target_os = "ios")]
#[expect(unsafe_code, reason = "gives the audio session back (ADR-0029, site 115)")]
fn deactivate(session: &objc2_avf_audio::AVAudioSession) -> Result<(), Retained<NSError>> {
    let others = objc2_avf_audio::AVAudioSessionSetActiveOptions::NotifyOthersOnDeactivation;
    // SAFETY: a plain value and one of the header's options, once the engine
    // is stopped.
    unsafe { session.setActive_withOptions_error(false, others) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the audio system raises when an input goes away under a call is
    /// a reason, not the end of the process. Any exception shows it.
    #[test]
    fn an_exception_is_a_reason() {
        let none: Retained<NSArray<NSString>> = NSArray::new();
        let raised = attempt(|| none.objectAtIndex(3)).err();
        assert!(matches!(raised, Some(EndReason::Failed(_))), "{raised:?}");
        assert_eq!(attempt(|| 7), Ok(7));
    }
}
