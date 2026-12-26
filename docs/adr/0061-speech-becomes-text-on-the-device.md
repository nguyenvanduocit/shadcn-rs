# 0061. Speech becomes text on the device, as recorded input

Proposed 2026-12-26 (agent, D546, issue #354); accepted the same day by the orchestrator, with the choices and additions
below (D547). Built in two steps:

1. Everything with no system call in it: the API, the rules of a session, the restart rule, the `told speech` lines, replay
   and the testing API.
2. Apple's side, in `gui-display`, sites 63 to 116 of [0029](0029-one-crate-holds-the-os-display-boundary.md). It has not
   heard a person yet: no microphone was opened while it was built. Other systems answer `Unsupported`.

Adds a `told` line to the log of [0040](0040-field-reports-replay-into-tests.md).

## Problem

An app wants a microphone button: the user speaks Vietnamese or English, and the words land in its text. gui has no
audio input and no recognizer (#354). System dictation (D545) types into an input by itself, but an app cannot start it,
show a level, or know when it ended.

What must hold:

1. **Audio never leaves the device.** When the device cannot recognize the language itself, the app is told so. There is
   no fallback to Apple's servers.
2. **The microphone is open only while a session listens**, there is one session in the process, and it always ends: with
   its owner, at a time limit, in the background, or when the system takes the microphone.
3. **A replay opens no microphone** and shows the same frames.
4. A wrong app (a missing `Info.plist` key, a second start, an owner disposed while the permission dialog is up) gets a
   typed answer, not a crash.

macOS 14 and iOS 17 up. Speech output and two-way audio are not in it.

## What the systems give

From the SDK 26.2 headers:

- `SFSpeechRecognizer` works from both minimums and has an Objective-C API. `requiresOnDeviceRecognition` is honoured only
  where `supportsOnDeviceRecognition` is true, so that is checked first.
- `initWithLocale:` with an unsupported language can give a recognizer for another one. The recognizer's own `locale` is
  compared with the one asked for.
- `requestAuthorization` without `NSSpeechRecognitionUsageDescription` ends the process.
- The header plans for one minute of audio a task. It says so of the network service; whether it holds on the device is not
  known.
- `AVAudioApplication` gives the microphone's permission on both systems from exactly our minimums. It has no "restricted"
  value: that is known for speech only.
- `AVAudioEngine` stops itself and posts `AVAudioEngineConfigurationChangeNotification` when the input device changes. The
  engine must not be released inside that notification.
- `AVAudioSession` interruptions (a call, another app) exist on iOS only.

The newer `SpeechTranscriber` has no Vietnamese. `DictationTranscriber` lists `vi_VN`, but needs OS 26 and Swift.

## How two peers do it

**gpui-kit** (`longbridge/gpui-kit` at `694c9733`, `crates/component/src/speech/`), a Rust toolkit on `objc2`:

- A `SpeechState` with `Idle, Connecting, Recording, Stopping`, and events `Started, Partial, Final, Cancelled, Error`
  (`state.rs:13-53`). Every answer carries its session's number and is dropped once the session is over (`state.rs:381`).
  `stop` waits at most 3 s for the last result, then ends with the text so far (`state.rs:260-284`).
- It requires on-device recognition and checks the usage key before asking (`system/macos.rs:58`, `:328`).
- **Some macOS versions start the text over after a pause**, so earlier words vanish from the result. It keeps a finished
  utterance and commits it when the next result shares less than half of it (`system/macos.rs:489`, `:536`).
- The recognizer's error 1110, "no speech", after a stop is an ordinary end.
- Audio goes through `cpal`, is resampled to 16 kHz by its own filter and copied to the main thread before it is
  recognized (`microphone.rs`).
- Not handled: a language that fell back to another, a time limit, backgrounding, iOS. An error drops the text
  (`SpeechEvent::Error` has none).
- `examples/speech/README.md`: started from a terminal, macOS checks the terminal's usage keys, not the app's.

**makepad** (`makepad/makepad` at `15cf31c3`, `libs/system_speech/`):

- Blocking functions. On Apple it takes recorded audio and gives the final text; the microphone is not built there
  (`platform/apple.rs:148`: `engine_mic: false, partial_results: false`).
- `on_device_only` refuses where the device cannot, and compares the recognizer's language with the one asked for
  (`platform/apple.rs:186-195`). Without that option it uses the server when it has to.
- A test for every platform asserts that strict listening refuses before a microphone opens (`lib.rs`,
  `the_platform_answers_without_panicking`).

Taken: session numbers, the bounded wait after a stop, the restart rule, error 1110, the usage-key check, the language
check. Added, because neither has it: replay, the limit and the background, the text so far kept when a session is cut off.

## Decision

### The API (`gui::speech`)

```rust
/// Can this device recognize `language` itself? Asks for no permission and opens nothing.
pub fn check<C: 'static>(language: Language, context: C, answer: Port<(Availability, C)>);

pub enum Availability { Ready, WillAsk, Unavailable(Unavailable) }

/// A session's place in the scope that calls this. `Copy`; it opens nothing until `start`.
pub fn dictation(ended: Port<Ended>) -> Dictation;

impl Dictation {
    pub fn start(self, options: Listen); // nothing while its session runs
    pub fn stop(self);                   // closes the microphone, waits for the last words
    pub fn cancel(self);                 // closes it and drops the words; no `Ended`
    pub fn phase(self) -> Phase;         // these three are signal reads
    pub fn text(self) -> Rc<str>;        // everything heard so far; a later read may revise it
    pub fn level(self) -> f32;           // 0 to 1, about ten a second
}

pub struct Listen {
    pub language: Language,       // Language::VI_VN, Language::EN_US, Language::new("fr-FR")
    pub limit: Duration,          // of audio; 60 s unless set
    pub phrases: Vec<String>,     // names and terms to favour, at most 100
}

pub enum Phase { Idle, Asking, Listening, Finishing, Closing }

/// How a session ended, with everything heard, once its microphone is let go. `text` may be empty.
pub struct Ended { pub text: Rc<str>, pub why: EndReason }

pub enum EndReason {
    Stopped,
    Limit,
    Background,
    Interrupted,               // a call or another app took the microphone (iOS)
    InputChanged,              // the input device went away or changed
    Unavailable(Unavailable),  // it never listened
    Failed(String),            // the error's domain and code; its message could quote speech
}

pub enum Unavailable {
    MicrophoneDenied,
    SpeechDenied,
    SpeechRestricted,          // by a profile or parental controls
    LanguageNotOnDevice,
    RecognizerNotReady,        // the system says not now
    NoInputDevice,
    Busy,                      // another session of the process listens
    MissingUsageKey(UsageKey), // the Info.plist key to add
    Unsupported,               // this system
}

/// `name()` gives the key as `Info.plist` spells it.
pub enum UsageKey { Microphone, SpeechRecognition }
```

A caller:

```rust
let ended = port(move |e: Ended| if !e.text.is_empty() { composer.insert(&e.text) });
let voice = speech::dictation(ended);
// on click:
match voice.phase() {
    Phase::Idle => voice.start(Listen::new(Language::VI_VN)),
    _ => voice.stop(),
}
```

A level read while painting repaints that node only. chatcn's `dictation_button` takes a phase, a level and a text already.

### Rules

1. **Order of a start:** the usage keys, the system version, the language on the device, one session in the process, speech
   permission, microphone permission, an input device, the microphone. The first that fails ends it. Nothing is asked for a
   language the device cannot do.
2. **A session has a number.** An answer for one that ended is dropped. `stop`, `cancel` or the owner's disposal while the
   permission dialog is up ends the session, and the late yes opens nothing.
3. **The owner's scope ends**: as `cancel`. Its port is closed, so the words have nowhere to go. An app that wants them
   keeps the `Dictation` in a scope that outlives the button.
4. **Every other end keeps the words** and gives them in `Ended`, exactly once, in every order of stop, limit, interruption
   and late results: a person who spoke for 50 seconds before a call does not lose them. An end after a stop is `Stopped`,
   whatever the platform calls it.
5. **The limit is counted in audio**, in the tap, so a slow UI cannot keep the microphone open past it.
6. **After a stop** the last result has 3 s on `gui::clock`; then the session ends with the text so far.
7. **Background** is `UIApplicationDidEnterBackground` on iOS. It is not "resigned active", which a permission dialog and
   Control Centre also cause. On the Mac a session goes on while another app is in front and ends when its window is hidden,
   minimised or closed. A start while it is out of sight ends as `Background` and asks the user nothing.
8. gui inserts nothing and sends nothing by itself.
9. **The words are private.** Nothing that was said goes into a log line that is redacted, an error text, a `Debug` text or
   telemetry, except its length. They stand in a log only where typed text does too: an app that opted into full content, or
   a developer's own recording.
10. **The iPhone's audio session** is untouched before a `start`. A session takes a category that only records, and however
    it ends gives it back and notifies the other apps, so music can go on. If the app gave the session another category,
    mode or options meanwhile, it is the app's: it is neither deactivated nor set back, and a microphone that the change
    stopped is not opened again. iOS has no call that compares and sets in one, so a change in the very instant between the
    two is not seen: an app that wants the audio ends the dictation first (rule 11).
11. **`Idle` and `Ended` mean let go** (D549). An app may start its own audio as soon as it sees either, so neither comes
    before the microphone is closed and the audio session given back. Until then the phase is `Closing`: after a cancel too,
    which still tells no `Ended`. A `start` in `Closing` is taken, by the same dictation or another; it listens once the one
    before is closed, and the `Ended` still owed for that one comes on its own. A cancel in `Closing` drops an `Ended` that
    is owed.
12. **A hang ends too.** A microphone that does not open in 20 s ends the session at once, and one that is not let go 10 s
    after the session is over is given up. Rule 11 cannot hold then: when the system's call returns after all, the worker
    closes the microphone and gives the audio session back.
13. **A disposed owner is told nothing**, so nothing says when its microphone is let go. An app that needs to know keeps the
    dictation's scope until the phase is `Idle`.

### Threads

The platform thread owns the session (a request through `ToPlatform`, as a chooser's). The tap runs on an audio thread. It
hands each buffer to the recognition request, computes one level and counts frames; no audio is copied, kept or sent to the UI. Permission,
results, notifications and ends come back as one ordered stream, `ToUi`, each its own UI turn.

Opening the microphone can take long (Bluetooth headphones), so one worker thread makes, uses and lets go of the engine, the
request and the task; none of them crosses a thread. It takes its orders one after another, so one microphone is closed
before the next opens. The phase stays `Asking` until sound arrives.

The session that may hear is one shared number. A stop, a cancel and every end take it back at once: from then on the tap
hands on no audio that is recorded later. A buffer it already has in hand, recorded before the stop, may still go to that
session's request; the platform thread does not wait for it. The worker closes the microphone as its next order, or, if it
is inside the call that opens one, as that call returns. It answers every close with a step once
all of it is let go, and the platform thread then says `closed`. The words are in `text()` before that; only the app's
`Ended` waits for it. A
microphone that gives no sound within 20 seconds of its order ends the session as `Failed`; if the system's call never
returns, later sessions end the same way until the app starts again.

Each microphone also has a gate of its own, a lock the tap holds for each whole buffer, because a session can open several
and a callback of an earlier one can still run. It opens when the calls that open the microphone have returned: before that
the session does not count as listening, so the 20 seconds still end it. It closes when the input changes or the microphone
is dropped, and nothing of that microphone follows. The recognition task is made before the microphone opens.

Every callback only posts a step with its session's number to the platform thread. One state machine there
(`gui-display/src/recognizer.rs`, no system call in it, tested with a system that is played) decides what the app is told, so
nothing but `closed` follows an end and a permission given late opens nothing.

A headset that turns its microphone on makes the system change the input as it opens. Before any sound arrived the microphone
is then opened again, at most three times; afterwards a change ends the session. A microphone that gives nothing for ten
seconds, not even silence, ends it as `Failed`, because a limit counted in audio would never come.

### Replay and tests

**Today a chooser's answer is not in the log.** The `ToUi::Picked` turn writes no record, a replay shows no chooser and no
answer comes; `field::Recorded` (0040, FIELD-7) is not built. So speech cannot follow the chooser. It follows pastes, which
are `told` lines: `speech <number> <event>`, with the events `available`, `unavailable`, `listening`, `text`, `level`,
`ended` and `closed`. Sessions and checks are numbered from 1 on the UI thread, so a replay gives them the numbers of the recording.

- A redacted log keeps the length of a text and not the text, as a paste does. Levels are kept.
- In a replay and in a fork no request reaches the platform thread. The log's lines are the answers.
- A test plays the platform by hand: `Scenario::speech_asks()` gives what the app asked for, and
  `Scenario::speech(id, Heard::Text("xin chào".into()))` answers. A headless window has no platform thread, so it cannot
  open a microphone.
- A seeded test (`crates/gui/tests/speech.rs`) drives two dictations and a platform that says anything in any order. Its
  referee judges rule 4, and that the platform is never asked to listen twice at once nor left listening.
- One live check opens nothing (`crates/gui-display/tests/speech_live.rs`): both languages on this Mac, one that no
  recognizer has, and a check and a start refused for the missing key. Real speech needs the owner.

### Unsafe, crates and what an app must add

- All of it in `crates/gui-display/src/listener.rs`: 54 sites, since nearly every method of the two crates is declared
  unsafe and each call is a site of its own. The rules (order, numbers, restart, level) are plain Rust in `recognizer.rs` and
  `speech.rs`, with no system call in them.
- New for macOS and iOS: `objc2-speech` 0.3.2 (`block2`, `objc2-avf-audio`, and its recognizer, request, task, result,
  metadata and transcription features) and `objc2-avf-audio` 0.3.2 (`block2`, `AVAudioApplication`, `AVAudioEngine`,
  `AVAudioNode`, `AVAudioIONode`, `AVAudioBuffer`, `AVAudioFormat`, `AVAudioTime`, `AVAudioTypes`; on iOS also
  `AVAudioSession` and its types). On macOS `objc2-foundation` gains `NSBundle`, `NSLocale` and `NSError`. Neither
  needs Core MIDI, Core Media or Audio Toolbox. Two system frameworks are linked.
- `objc2`'s `exception` feature brings a third package, `objc2-exception-helper` 0.1.1, a few lines of Objective-C that need a C
  compiler to build. An input that goes away as it is opened raises an exception, which would end the process; it becomes a
  `Failed`.
- A type-check of every call above under these features passed for macOS and iOS. Before the exception package,
  `cargo check` of a crate with nothing else but `objc2`, `block2` and `objc2-foundation` took 6 s and 3 s, all built new,
  on a busy Mac. Their cost in a release build and the size they add to an app were not measured.
- An app adds `NSMicrophoneUsageDescription` and `NSSpeechRecognitionUsageDescription`. A Mac app signed with the hardened
  runtime also needs the entitlement `com.apple.security.device.audio-input`. A binary run by `cargo run` has no keys and
  gets `MissingUsageKey`.

### Room left

Speech output and two-way audio would share the microphone's owner on the platform thread and the `told` line's shape.
Neither is given a type now.

## Alternatives

- **A stream of events and no handle** (gpui-kit's events, makepad's channel). The log needs the events anyway, but each app
  would then keep its own phase, text and level, and its own rule for late ones. Rejected for the public API.
- **Traits for a recognizer and an audio source** (gpui-kit). They let an app use a cloud service or a fake. They also put
  audio on the UI thread, where the log would have to hold it. Nobody asks for a second recognizer. Rejected until one does.
- **`cpal` for the microphone.** Rejected: a dependency, resampling and a second owner of the iOS audio session, to give
  Apple's recognizer what Apple's engine gives it directly.
- **`DictationTranscriber`.** Better kept for when OS 26 is the minimum: it needs Swift, and a second path until then.
- **Whisper in the app.** One engine for every system, at the cost of a large model to ship and run. Rejected for now;
  poor Vietnamese from Apple would reopen it.
- **A `Recorded` port (FIELD-7) first.** It would record choosers too, but it is an engine contract of its own. One `told`
  line does this job and does not block it.

## Choices (D547)

1. **The Mac's background.** A session goes on while another app is in front, and ends when the window is hidden, minimised
   or closed. Ending it whenever the app is not in front would break reading from another window aloud.
2. **The limit.** 60 s unless set, and one recognition task. A longer one would chain tasks and can lose a word at each
   join. An app may set more; the recognizer may then end it first, as `Failed`, with the words kept (`Listen::limit`).
3. **Silence.** No automatic stop. An app can watch `text` and stop.
4. **The microphone "restricted"** is reported as `MicrophoneDenied`. Telling them apart needs `AVCaptureDevice` and a third
   crate.

## Not known

- How well Apple recognizes Vietnamese, or Vietnamese with English code terms.
- Whether the one-minute limit and the restart after a pause happen on the device on macOS 14 and iOS 17.
- Whether an iPhone has Vietnamese on the device before the user downloads anything. This Mac reports that it has.
- Whether the recognizer ends by itself after a long silence. It would end the session as `Failed`, with the words kept.
- Whether an app that plays sound of its own through the iPhone's audio session goes on after a dictation. The session gets
  its category, mode and options back, and is left inactive.

## Revisit when

OS 26 becomes the minimum; a real app needs a second recognizer or longer sessions; the owner's trial shows Apple's
Vietnamese is not good enough.
