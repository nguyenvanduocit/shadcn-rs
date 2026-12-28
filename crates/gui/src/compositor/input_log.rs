//! A log of the input the platform thread stamps (ADR-0015), and the one
//! routing both a window and a replay go through.
//!
//! The platform thread turns each winit event it forwards into an
//! [`Event`]: what the platform gave, before `gui` makes anything of it
//! (a wheel's raw delta, line or pixel, in winit's sign, with its phase).
//! `Router::route` then makes of it what the UI or the render thread is
//! sent, keeping the pointer position and the modifiers, as the platform
//! thread does. A window run with `GUI_RECORD_INPUT=<file>` writes every
//! [`Event`] with the moment it arrived to that file ([`Recorder`]); the
//! compositor's replay tests feed such a log through `Router::route`, the
//! compositor and a UI pipeline on a fake display clock.
//!
//! The log is text, one line an event, so a log can be read, cut and
//! written by hand:
//!
//! ```text
//! gui-input-log 3
//! platform macos
//! window 480 320 2
//! source synthesized from ...
//! 0.000 move 150 160
//! 12.500 wheel pixels 0 -3 began
//! 20.833 wheel pixels 0 -7.5 changed
//! 40.000 down
//! 41.250 key named Enter
//! 42.000 key char "a" "a"
//! ```
//!
//! - The header: the format's version; the platform the events came from
//!   (`macos`, `windows`, `wayland`, `x11`, `other`); the window's logical
//!   size and scale when recording began; free text on where the log came
//!   from (`source` lines join with a space, their text as it stands;
//!   `source-quoted "…"`, as a source of several lines or with edge spaces
//!   is written, is its text exactly, after a line break). Lines starting
//!   with `#` are comments, anywhere. An explicit empty field record has
//!   a `field` line.
//! - An event line starts with its time, milliseconds since recording
//!   began (written to the nanosecond: a gesture's resampling and its
//!   fling read event times, so a rounded time replays to another
//!   offset), then its kind:
//!   - `move <x> <y>`: the pointer, logical window pixels; `leave`;
//!   - `down`, `up` (the primary button), `secondary` (the secondary
//!     button went down), at the last pointer position;
//!   - `wheel lines|pixels <dx> <dy> <phase>`: a line delta (a notched
//!     wheel) or a pixel delta in logical pixels (a trackpad's), in
//!     winit's sign (positive `dy`: the content moves down), with its
//!     place in the platform's gesture ([`WheelPhase`]): `none`, `began`,
//!     `changed`, `ended`, `cancelled`, `momentum-began`, `momentum`,
//!     `momentum-ended` (on macOS `NSEvent`'s own phase and momentum
//!     phase; elsewhere what winit tells);
//!   - `mods <shift+ctrl+alt+cmd>` or `mods none`;
//!   - `key <key> [text]` (`repeat <key> [text]` for a key held down): a
//!     key pressed, its logical key and the text it types, the key one of
//!     `named <Name>` (every winit named key, by its name), `char <text>`,
//!     `dead "<char>"|none`, `native unidentified|<kind> <code>`;
//!   - `keyup <key>`: a release of that logical key;
//!   - `preedit <text> <start> <end>` or `preedit <text> -`, `commit <text>`:
//!     the input method;
//!   - `act <action> <node> <tree> [data]`: an assistive technology's
//!     action request (AccessKit's), its tree `root` or a hex id, its data
//!     one of `custom <n>`, `value <text>`, `number <n>`, `unit item|page`,
//!     `hint <hint>`, `point <x> <y>`, `offset <x> <y>`, `selection
//!     <node> <index> <node> <index>`.
//!
//!   Texts are quoted, with `\\`, `\"`, `\n`, `\r`, `\t` and `\u{…}`
//!   escaped.
//! - An observation line (a recorded log's, [`Observation`]) starts with
//!   its time, then `obs` and what was decided between the events, in its
//!   order (ADR-0033): `grant [<ms>]` (the UI was granted a main frame,
//!   for the present at `<ms>`, where a held drag is resampled), `commit`
//!   (the UI's commit was taken in), `abort` (one was dropped), `drawn <n>
//!   [<ms>]` (frame `n` was drawn, for its display at `<ms>`), `seen
//!   <n>|none` (the frame on screen when the events after it came, which
//!   they are routed in), `diverted` and `restored` (input went straight
//!   to the UI from there, and through the render thread again),
//!   `uncommitted` (the log began before the render thread had a commit:
//!   a wheel finds no container until the first `commit`), `settled` (no
//!   frame drew, so the gesture's resampled motion and fling were applied
//!   whole before the input after).
//! - What the platform told of its window is a line of its own, in order
//!   with the events: `resize <w> <h> <scale>`, `focus`, `visible`,
//!   `hidden`, `chrome <flags> "<title>"`, `access on|off`, `quit`, and
//!   `window-drag <clicks>` (a press at the pointer moved the window, or
//!   was a title-bar double click: the UI got nothing). A replay of a log
//!   that has them follows them in sequence (`super::replay`).
//!
//! A window's log is written where each input is taken: by the render
//! thread, which every input goes through (ADR-0033), or by the platform
//! while the render thread cannot serve, under the one lock that switches
//! the two (`super::thread::Forwarding`). Its lines are in the one order
//! the events were taken, frames granted and drawn and commits taken in,
//! and the UI handles what it is handed in that order too.

use std::io::Write as _;
use std::path::Path;
use std::sync::mpsc::{self, Sender};
use std::time::Instant;

use winit::keyboard::{Key, NamedKey, NativeKey};

use super::WheelPhase;
use crate::edit::Preedit;
use crate::events::{ImeEvent, KeyEvent, Modifiers, TouchEvent, TouchPhase};
use crate::interact::LINE_SCROLL;
use crate::layer::{PointerButton, PointerKind};
use crate::window::Input;

/// The log format's version, the header's first line.
const V2_MAGIC: &str = "gui-input-log 2";
pub(crate) const V3_MAGIC: &str = "gui-input-log 3";
pub(crate) const FIELD_MAGIC: &str = "gui-input-log 4";

/// A wheel phase's name in the log, and back.
const WHEEL_PHASES: [(WheelPhase, &str); 9] = [
    (WheelPhase::None, "none"),
    (WheelPhase::Touched, "touched"),
    (WheelPhase::Began, "began"),
    (WheelPhase::Changed, "changed"),
    (WheelPhase::Ended, "ended"),
    (WheelPhase::Cancelled, "cancelled"),
    (WheelPhase::MomentumBegan, "momentum-began"),
    (WheelPhase::Momentum, "momentum"),
    (WheelPhase::MomentumEnded, "momentum-ended"),
];

/// What the platform thread got, as it got it.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The pointer moved to `(x, y)`, logical window pixels.
    Moved(f32, f32),
    /// Pointer left the window.
    Left,
    /// The window lost keyboard focus: held keys release, then pointers cancel.
    Blur,
    /// The primary button went down (`true`) or up, where the pointer is.
    Primary(bool),
    /// A button other than the primary went down, where the pointer is
    /// (`ButtonDown(Primary)` is `Primary(true)`).
    ButtonDown(PointerButton),
    /// The wheel or a trackpad scrolled, at its place in the platform's
    /// gesture as the platform told it.
    Wheel {
        /// Scroll distance and units supplied by the platform.
        delta: WheelDelta,
        /// Stage of the gesture or its momentum sequence.
        phase: WheelPhase,
    },
    /// Platform modifier state changed.
    Modifiers(Modifiers),
    /// A key went down: its logical key and the text it types.
    Key {
        /// Logical key pressed.
        key: Key,
        /// Text produced by this key, when available.
        text: Option<String>,
        /// The platform sent it again for a key held down.
        repeat: bool,
    },
    /// A previously pressed logical key was released.
    KeyUp {
        /// Logical key released.
        key: Key,
    },
    /// The input method composes.
    Preedit(Preedit),
    /// The input method commits text.
    Commit(String),
    /// A finger (or a pen, when `pen`) touched, moved, lifted or was
    /// cancelled at `(x, y)`, logical window pixels.
    Touch {
        /// Identifier joining events from this touch or pen contact.
        id: u64,
        /// Whether the contact came from a pen.
        pen: bool,
        /// Contact stage reported by the platform.
        phase: Phase,
        /// Horizontal position in logical window pixels.
        x: f32,
        /// Vertical position in logical window pixels.
        y: f32,
    },
    /// A file another app drags came over the window.
    FileHovered(std::path::PathBuf),
    /// The files dragged over the window were taken away.
    FileHoverEnded,
    /// Files another app dragged were dropped, all at once, where the
    /// pointer is.
    FilesDropped(Vec<std::path::PathBuf>),
    /// An assistive technology asked a node to act.
    Act(accesskit::ActionRequest),
    /// The platform told the UI of its window ([`Told`]).
    Told(Told),
}

/// An image read off the clipboard, as the log keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PastedImage {
    /// Its MIME type (`image/png`, `image/jpeg`).
    pub mime: String,
    /// The encoded file's length in bytes.
    pub len: usize,
    /// The encoded file, when recording permits the contents.
    pub bytes: Option<Vec<u8>>,
}

/// What the platform tells the UI of its window besides input: sent in one
/// order with input (ADR-0033's one producer), through the render thread
/// while it serves, logged where it is taken, and replayed from the log.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// The window is `size` physical pixels at `scale` (physical pixels
    /// per logical pixel): its size or its scale changed.
    Resized {
        /// Surface width and height in physical pixels.
        size: (u32, u32),
        /// Physical pixels per logical pixel at the time of the resize.
        scale: f32,
    },
    /// The window took the keyboard focus (losing it is input: `Blur`).
    Focused,
    /// The window can (or cannot) be seen.
    Visible(bool),
    /// The window's decorations changed.
    Chrome(crate::window::Chrome),
    /// A screen reader asked for the whole tree (`true`), or went away.
    Access(bool),
    /// Text settings read on focus.
    Settings(crate::text::settings::TextSettings),
    /// How soon a press follows the last to be a double click, as the user
    /// set it for the system: read on focus.
    DoubleClickTime(std::time::Duration),
    /// The renderer was rebuilt.
    Lost,
    /// A synchronous clipboard read. Length is in bytes.
    Paste {
        /// Clipboard text length in bytes when available.
        len: Option<usize>,
        /// Captured clipboard text when recording permits the contents.
        text: Option<String>,
    },
    /// A clipboard image read ([`crate::clipboard::paste_image`]): `None`
    /// when the clipboard held no image.
    PasteImage(Option<PastedImage>),
    /// A clipboard files read ([`crate::clipboard::paste_files`]): `None`
    /// when the clipboard held no files.
    PasteFiles(Option<Vec<std::path::PathBuf>>),
    /// The window closes.
    Quit,
    /// A primary press at the pointer landed on a part of the frame shown
    /// that moves the window ([`crate::compositor::window_part_at`]): the
    /// platform handed it to the window server (`clicks` 1) or ran the
    /// title-bar double-click action (`clicks` 2), and the UI never saw it
    /// (WINDOW-DRAG, D464). Logged as the platform's decision, so a replay
    /// sends the UI nothing for it and never judges it again.
    WindowDrag {
        /// The press's click count: 1, or 2 for a double click.
        clicks: u8,
    },
    /// The keys and the composed text before it are all that a phone's
    /// keyboard typed up to this number ([`gui_display::typing`]): the text
    /// typed into is told back with it. No input: a replay has the keys.
    Typed(u64),
    /// What the system's speech recognizer said of a session or a check
    /// ([`crate::speech`]): a replay hears it from here.
    Speech {
        /// The number it was asked under.
        id: u64,
        /// What it said. A redacted log has as many `x` as characters said.
        heard: crate::speech::Heard,
    },
}

/// A wheel's delta as winit gives it, positive moving the content down and
/// right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WheelDelta {
    /// Lines (a notched wheel, a Windows precision touchpad, a wheel on
    /// macOS that has no precise deltas).
    Lines(f32, f32),
    /// Logical pixels (a trackpad on macOS and Wayland).
    Pixels(f32, f32),
}

/// A wheel event's phase, winit's `TouchPhase`: on macOS the gesture's
/// `NSEvent` phase, or its momentum phase while momentum runs; on Wayland
/// `started` on the first event and `ended` on the axis stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Platform began a new gesture.
    Started,
    /// Input continued an existing gesture.
    Moved,
    /// Platform reported normal completion.
    Ended,
    /// Platform interrupted the gesture before normal completion.
    Cancelled,
}

impl From<winit::event::TouchPhase> for Phase {
    fn from(p: winit::event::TouchPhase) -> Self {
        use winit::event::TouchPhase;
        match p {
            TouchPhase::Started => Self::Started,
            TouchPhase::Moved => Self::Moved,
            TouchPhase::Ended => Self::Ended,
            TouchPhase::Cancelled => Self::Cancelled,
        }
    }
}

/// Where a log's events came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    /// Use macOS gesture and momentum conventions when replaying.
    MacOs,
    /// Use Windows pointer and scroll conventions when replaying.
    Windows,
    /// Input recorded from a Wayland window.
    Wayland,
    /// Input recorded from an X11 window.
    X11,
    /// Input recorded on another platform.
    Other,
}

impl Platform {
    const NAMES: [(Self, &'static str); 5] = [
        (Self::MacOs, "macos"),
        (Self::Windows, "windows"),
        (Self::Wayland, "wayland"),
        (Self::X11, "x11"),
        (Self::Other, "other"),
    ];

    fn name(self) -> &'static str {
        Self::NAMES.iter().find(|(p, _)| *p == self).map_or("other", |(_, n)| n)
    }

    /// Whether the platform sends a trackpad's momentum itself, so `gui`
    /// does not fling: macOS (momentum-phase events) and Windows (the
    /// precision touchpad's inertia, as more wheel messages).
    #[must_use]
    pub fn flings_itself(self) -> bool {
        matches!(self, Self::MacOs | Self::Windows)
    }
}

/// What a log says of where it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct Header {
    /// Platform whose input conventions apply to this log.
    pub platform: Platform,
    /// The window's logical size when recording began.
    pub size: (u32, u32),
    /// Physical pixels per logical pixel.
    pub scale: f32,
    /// Where the log came from: recorded on which machine, or synthesized
    /// from which documented sequence.
    pub source: String,
}

/// An event and when it arrived, seconds since recording began.
#[derive(Clone, Debug, PartialEq)]
pub struct Stamped {
    /// Seconds since the recording began.
    pub at: f64,
    /// Input delivered at this timestamp.
    pub event: Event,
}

/// What the render thread did between the events it took (ADR-0033), in
/// its order: what a replay needs, beyond the events, to run what the live
/// threads ran. Where a main frame fell among the inputs, and when the
/// commit answering it was taken in, depend on how the UI's work fell
/// against the render thread's, which the events alone do not say.
///
/// Each is a nondeterministic input the execution consumed, recorded where
/// it was consumed (rr's and ReVirt's rule: what a replay cannot derive is
/// logged at a point it reproduces): where the frames fell, which frame
/// each input was routed in, and when each main frame is presented, which
/// its resampled drag is sampled at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Observation {
    /// Elapsed time sampled by the UI before running the turn.
    Turn,
    /// It granted the UI a main frame, pulling what it scrolled, to be
    /// presented at this time (seconds since recording began; `None` in a
    /// log written by hand: when the replay grants it).
    Grant(Option<f64>),
    /// It took in the UI's commit answering the last main frame.
    Committed,
    /// It dropped a commit (a delta while it awaits a full one, ADR-0032 I4).
    Aborted,
    /// It drew the frame numbered so for its display at this time (seconds
    /// since recording began, what the compositor ticked its scroll and
    /// motion to; `None` in a log written by hand: when the replay draws
    /// it). Input from its present on is routed in it.
    Drawn(u64, Option<f64>),
    /// The render thread submitted this frame to the window surface.
    Submitted(u64),
    /// The window still needs a surface submission after this draw.
    PresentPending(u64),
    /// The window was hidden and a devtools request waited: the render
    /// thread drew this frame offscreen, presented nothing, and entered it
    /// into the timeline as a frame on screen (ADR-0056). A replay draws
    /// it as it draws any `drawn` frame.
    Offscreen(u64),
    /// Input went straight to the UI from here (ADR-0033's fallback): what
    /// the compositor scrolled, its gesture settled, was handed on, with
    /// the gesture's latch; the UI scrolls the wheels after it.
    Diverted,
    /// Input went through the render thread again from here: its
    /// compositor took the UI's full commit and can scroll.
    Restored,
    /// The log began before the render thread had any commit: a wheel it
    /// takes finds no scroll container until the first `commit`.
    Uncommitted,
    /// No frame is drawn (no device, the window hidden), so none ticks the
    /// gesture: its resampled motion and fling were applied whole here,
    /// before the input after is handed on with them (Opus r12 P2).
    Settled,
    /// The UI took one value another thread sent to the mailbox at this
    /// address (its maker's site hash and number, [`crate::mailbox()`]),
    /// here among the input: a nondeterministic input of its own, logged
    /// by the one producer where the UI takes it. A replay delivers that
    /// mailbox's next value here, and no mail anywhere else; the value is
    /// what its sender sends the replay (the log holds where, not what).
    Mail(u64, u64),
    /// The UI took notice that this mailbox's final sender went away.
    MailEnded(u64, u64),
    /// The events from here on were routed in the frame numbered so, as
    /// the platform found it on screen as each came; `None`: before the
    /// first.
    Seen(Option<u64>),
    /// Idle UI hover converged on this presentation at the observation time.
    Hover(Option<u64>),
    /// The numbered main frame's count digest.
    Frame(u64, u64),
}

/// An observation and when it was made, seconds since recording began,
/// after the log's first `after` events.
#[derive(Clone, Debug, PartialEq)]
pub struct Observed {
    /// Number of input events preceding this observation.
    pub after: usize,
    /// Seconds since the recording began.
    pub at: f64,
    /// Render-thread result observed between input events.
    pub what: Observation,
}

/// A log of input.
#[derive(Clone, Debug, PartialEq)]
pub struct InputLog {
    /// Environment and provenance needed to interpret the recording.
    pub header: Header,
    /// Platform inputs in arrival order.
    pub events: Vec<Stamped>,
    /// What the threads observed between the events, in order
    /// ([`Observation`]): none in a log synthesized by hand.
    pub observed: Vec<Observed>,
    /// Field metadata and diagnostics in a v3 log.
    pub field: Option<FieldFacts>,
}

/// Session status is separate from the boundary records a replay feeds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldFacts {
    /// Header facts, in file order.
    pub header: Vec<String>,
    /// Incident and report lines, in file order.
    pub diagnostics: Vec<String>,
    /// How many events and observations precede each diagnostic.
    pub diagnostic_positions: Vec<usize>,
    /// Whether the recording reports lost records.
    pub lossy: bool,
    /// Whether the recording reports a truncated session.
    pub truncated: bool,
    /// Whether a cut boundary was recorded.
    pub cut: bool,
    /// Whether a clean session end was recorded.
    pub clean: bool,
}

pub(crate) fn incident_fields(rest: &str) -> Result<(&str, u64, u64), String> {
    let mut words = rest.split_whitespace();
    let bad = || "want incident <kind> <16-digit hex signature> frame <number>".to_owned();
    let kind = words.next().ok_or_else(bad)?;
    let hex = words
        .next()
        .filter(|s| s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(bad)?;
    let signature = u64::from_str_radix(hex, 16).map_err(|_| bad())?;
    if words.next() != Some("frame") {
        return Err(bad());
    }
    let frame = words.next().and_then(|s| s.parse().ok()).ok_or_else(bad)?;
    let detail = words.collect::<Vec<_>>();
    if !detail.is_empty() {
        let tail = detail.join(" ");
        let fields = tokens(&tail)?;
        if !matches!(fields.as_slice(), [site, _, phase, _, location, _, ..] if site == "site" && phase == "phase" && location == "location")
        {
            return Err(bad());
        }
    }
    Ok((kind, signature, frame))
}

impl InputLog {
    /// Read a log.
    ///
    /// # Errors
    ///
    /// The line that cannot be read, and why.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text
            .lines()
            .enumerate()
            .map(|(i, l)| (i.saturating_add(1), l.trim()))
            .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'));
        let mut field = match lines.next() {
            Some((_, V2_MAGIC)) => None,
            Some((_, V3_MAGIC | FIELD_MAGIC)) => Some(FieldFacts::default()),
            _ => return Err("not a version 2, 3 or 4 input log".to_owned()),
        };
        let mut header = Header {
            platform: Platform::Other,
            size: (800, 600),
            scale: 1.0,
            source: String::new(),
        };
        let mut events = Vec::new();
        let mut observed = Vec::new();
        let mut explicit_field = false;
        for (n, line) in lines {
            // What was said is quoted by no error: not the line, nor why,
            // which may name a word of it.
            let fail = |why: &str| {
                if line.contains("speech") {
                    format!("line {n}: not a speech line that can be read")
                } else {
                    format!("line {n}: {why}: {line:?}")
                }
            };
            let (head, rest) = line.split_once(' ').unwrap_or((line, ""));
            if let Ok(ms) = head.parse::<f64>() {
                // This view projects the recorded inputs and observations.
                if let Some(facts) = &mut field
                    && (rest.starts_with("incident ")
                        || rest.starts_with("incident-count ")
                        || rest.starts_with("report "))
                {
                    if let Some(incident) = rest.strip_prefix("incident ") {
                        if !ms.is_finite() {
                            return Err(fail("invalid incident time"));
                        }
                        incident_fields(incident).map_err(|why| fail(&why))?;
                    }
                    facts.diagnostics.push(line.to_owned());
                    facts
                        .diagnostic_positions
                        .push(events.len().saturating_add(observed.len()));
                    continue;
                }
                if let Some(what) = rest.strip_prefix("obs ") {
                    observed.push(Observed {
                        after: events.len(),
                        at: ms / 1000.0,
                        what: parse_observation(what).map_err(|e| fail(&e))?,
                    });
                    continue;
                }
                let event = parse_event(rest).map_err(|e| fail(&e))?;
                events.push(Stamped { at: ms / 1000.0, event });
                continue;
            }
            match head {
                "platform" => {
                    header.platform = Platform::NAMES
                        .iter()
                        .find(|(_, name)| *name == rest)
                        .map(|(p, _)| *p)
                        .ok_or_else(|| fail("unknown platform"))?;
                }
                "window" => {
                    let v: Vec<&str> = rest.split_whitespace().collect();
                    let [w, h, s] = v.as_slice() else {
                        return Err(fail("want `window <width> <height> <scale>`"));
                    };
                    header.size = (
                        w.parse().map_err(|_| fail("width"))?,
                        h.parse().map_err(|_| fail("height"))?,
                    );
                    header.scale = s.parse().map_err(|_| fail("scale"))?;
                }
                "source" => {
                    if !header.source.is_empty() {
                        header.source.push(' ');
                    }
                    header.source.push_str(rest);
                }
                // The source's text exactly, one more line of it.
                "source-quoted" => {
                    let [text] = tokens(rest)
                        .ok()
                        .and_then(|words| <[String; 1]>::try_from(words).ok())
                        .ok_or_else(|| fail("want `source-quoted \"<text>\"`"))?;
                    if !header.source.is_empty() {
                        header.source.push('\n');
                    }
                    header.source.push_str(&text);
                }
                "build" | "gui" | "profile" | "seed" | "wall" | "content" | "env" if let Some(facts) = &mut field => {
                    facts.header.push(line.to_owned());
                }
                "field" if rest.is_empty() && field.is_some() => explicit_field = true,
                "end"
                    if rest == "clean"
                        && let Some(facts) = &mut field =>
                {
                    facts.clean = true
                }
                "lossy"
                    if rest.is_empty()
                        && let Some(facts) = &mut field =>
                {
                    facts.lossy = true
                }
                "truncated"
                    if rest.is_empty()
                        && let Some(facts) = &mut field =>
                {
                    facts.truncated = true
                }
                "cut"
                    if rest.is_empty()
                        && let Some(facts) = &mut field =>
                {
                    facts.cut = true
                }
                // How the app left the screen: for the recorder's recovery, nothing a replay feeds.
                "background" | "foreground" if rest.is_empty() && field.is_some() => {}
                _ => return Err(fail("neither a header line nor an event")),
            }
        }
        Ok(Self {
            header,
            events,
            observed,
            field: field.filter(|facts| explicit_field || *facts != FieldFacts::default()),
        })
    }

    /// The log as text, which [`Self::parse`] reads back the same.
    #[must_use]
    #[cfg(any(test, feature = "testing"))]
    pub fn write(&self) -> String {
        let magic = if self.observed.iter().any(|o| o.what == Observation::Turn) {
            FIELD_MAGIC
        } else {
            V3_MAGIC
        };
        let mut out = header_text(&self.header, magic);
        if let Some(field) = &self.field {
            // Real recordings carry field facts. Mark an explicitly empty
            // field log so it still round-trips as distinct from a plain log.
            if *field == FieldFacts::default() {
                out.push_str("field\n");
            }
            for fact in &field.header {
                out.push_str(fact);
                out.push('\n');
            }
        }
        let mut diagnostic = self
            .field
            .iter()
            .flat_map(|facts| {
                facts
                    .diagnostics
                    .iter()
                    .enumerate()
                    .map(|(i, record)| (facts.diagnostic_positions.get(i).copied().unwrap_or(usize::MAX), record))
            })
            .peekable();
        let mut position = 0_usize;
        let mut append_diagnostics = |out: &mut String, position: usize| {
            while let Some((_, record)) = diagnostic.next_if(|(after, _)| *after <= position) {
                out.push_str(record);
                out.push('\n');
            }
        };
        let mut observed = self.observed.iter().peekable();
        for (i, e) in self.events.iter().enumerate() {
            while let Some(o) = observed.next_if(|o| o.after <= i) {
                append_diagnostics(&mut out, position);
                position = position.saturating_add(1);
                out.push_str(&observation_line(o.at, o.what));
                out.push('\n');
            }
            append_diagnostics(&mut out, position);
            position = position.saturating_add(1);
            out.push_str(&event_line(e.at, &e.event));
            out.push('\n');
        }
        for o in observed {
            append_diagnostics(&mut out, position);
            position = position.saturating_add(1);
            out.push_str(&observation_line(o.at, o.what));
            out.push('\n');
        }
        append_diagnostics(&mut out, usize::MAX);
        if let Some(field) = &self.field {
            if field.lossy {
                out.push_str("lossy\n");
            }
            if field.truncated {
                out.push_str("truncated\n");
            }
            if field.cut {
                out.push_str("cut\n");
            }
            if field.clean {
                out.push_str("end clean\n");
            }
        }
        out
    }
}

/// One observation's line, `at` seconds since recording began.
fn observation_line(at: f64, what: Observation) -> String {
    let what = match what {
        Observation::Turn => "turn".to_owned(),
        Observation::Grant(None) => "grant".to_owned(),
        Observation::Grant(Some(p)) => format!("grant {:.6}", p * 1000.0),
        Observation::Committed => "commit".to_owned(),
        Observation::Aborted => "abort".to_owned(),
        Observation::Drawn(n, None) => format!("drawn {n}"),
        Observation::Drawn(n, Some(p)) => format!("drawn {n} {:.6}", p * 1000.0),
        Observation::Submitted(n) => format!("submitted {n}"),
        Observation::PresentPending(n) => format!("present-pending {n}"),
        Observation::Offscreen(n) => format!("offscreen {n}"),
        Observation::Diverted => "diverted".to_owned(),
        Observation::Restored => "restored".to_owned(),
        Observation::Uncommitted => "uncommitted".to_owned(),
        Observation::Settled => "settled".to_owned(),
        Observation::Mail(site, nth) => format!("mail {site:016x} {nth}"),
        Observation::MailEnded(site, nth) => format!("mail-ended {site:016x} {nth}"),
        Observation::Seen(Some(n)) => format!("seen {n}"),
        Observation::Seen(None) => "seen none".to_owned(),
        Observation::Hover(Some(n)) => format!("hover {n}"),
        Observation::Hover(None) => "hover none".to_owned(),
        Observation::Frame(n, digest) => format!("frame {n} {digest:016x}"),
    };
    format!("{:.6} obs {what}", at * 1000.0)
}

/// An observation from what follows `obs` on its line.
fn parse_observation(rest: &str) -> Result<Observation, String> {
    let frame = |n: &str| n.parse::<u64>().map_err(|_| format!("not a frame number: {n}"));
    let time = |ms: &str| Ok::<f64, String>(ms.parse::<f64>().map_err(|_| format!("not a time: {ms}"))? / 1000.0);
    let words: Vec<&str> = rest.split_whitespace().collect();
    Ok(match words.as_slice() {
        ["turn"] => Observation::Turn,
        ["grant"] => Observation::Grant(None),
        ["grant", ms] => Observation::Grant(Some(time(ms)?)),
        ["commit"] => Observation::Committed,
        ["abort"] => Observation::Aborted,
        ["drawn", n] => Observation::Drawn(frame(n)?, None),
        ["drawn", n, ms] => Observation::Drawn(frame(n)?, Some(time(ms)?)),
        ["submitted", n] => Observation::Submitted(frame(n)?),
        ["present-pending", n] => Observation::PresentPending(frame(n)?),
        ["offscreen", n] => Observation::Offscreen(frame(n)?),
        ["diverted"] => Observation::Diverted,
        ["restored"] => Observation::Restored,
        ["uncommitted"] => Observation::Uncommitted,
        ["settled"] => Observation::Settled,
        ["mail", site, nth] => Observation::Mail(
            u64::from_str_radix(site, 16).map_err(|_| format!("not a mailbox site: {site}"))?,
            nth.parse().map_err(|_| format!("not a mailbox number: {nth}"))?,
        ),
        ["mail-ended", site, nth] => Observation::MailEnded(
            u64::from_str_radix(site, 16).map_err(|_| format!("not a mailbox site: {site}"))?,
            nth.parse().map_err(|_| format!("not a mailbox number: {nth}"))?,
        ),
        ["seen", "none"] => Observation::Seen(None),
        ["seen", n] => Observation::Seen(Some(frame(n)?)),
        ["hover", "none"] => Observation::Hover(None),
        ["hover", n] => Observation::Hover(Some(frame(n)?)),
        ["frame", n, digest] => Observation::Frame(
            frame(n)?,
            u64::from_str_radix(digest, 16).map_err(|_| format!("not a frame digest: {digest}"))?,
        ),
        _ => return Err("not an observation".to_owned()),
    })
}

pub(crate) fn header_text(h: &Header, magic: &str) -> String {
    let mut out = format!(
        "{magic}\nplatform {}\nwindow {} {} {}\n",
        h.platform.name(),
        h.size.0,
        h.size.1,
        h.scale
    );
    if !h.source.is_empty() {
        // One clean line as `source` reads it, else quoted under a key of
        // its own, so it reads back the same whatever its lines and spaces
        // (ephyra, issue 439), and `source` reads as it always did.
        if h.source.trim() == h.source && !h.source.chars().any(char::is_control) {
            out.push_str("source ");
            out.push_str(&h.source);
        } else {
            out.push_str("source-quoted ");
            out.push_str(&quote(&h.source));
        }
        out.push('\n');
    }
    out
}

/// One event's line, `at` seconds since recording began.
fn event_line(at: f64, event: &Event) -> String {
    let mut s = format!("{:.6} ", at * 1000.0);
    match event {
        Event::Moved(x, y) => {
            s.push_str(&format!("move {x} {y}"));
        }
        Event::Left => s.push_str("leave"),
        Event::Blur => s.push_str("blur"),
        Event::Primary(true) => s.push_str("down"),
        Event::Primary(false) => s.push_str("up"),
        Event::ButtonDown(PointerButton::Secondary) => s.push_str("secondary"),
        Event::ButtonDown(PointerButton::Middle) => s.push_str("middle"),
        Event::ButtonDown(PointerButton::Other(n)) => s.push_str(&format!("button {n}")),
        // Not logged as a button: the primary is `down`.
        Event::ButtonDown(PointerButton::Primary) => s.push_str("down"),
        Event::Wheel { delta, phase } => {
            let (kind, x, y) = match delta {
                WheelDelta::Lines(x, y) => ("lines", x, y),
                WheelDelta::Pixels(x, y) => ("pixels", x, y),
            };
            let phase = WHEEL_PHASES.iter().find(|(p, _)| p == phase).map_or("none", |(_, n)| n);
            s.push_str(&format!("wheel {kind} {x} {y} {phase}"));
        }
        Event::Modifiers(m) => {
            let names: Vec<&str> = [
                (m.shift, "shift"),
                (m.control, "ctrl"),
                (m.alt, "alt"),
                (m.command, "cmd"),
            ]
            .into_iter()
            .filter_map(|(on, n)| on.then_some(n))
            .collect();
            s.push_str(&format!(
                "mods {}",
                if names.is_empty() {
                    "none".to_owned()
                } else {
                    names.join("+")
                }
            ));
        }
        Event::Key { key, text, repeat } => {
            let verb = if *repeat { "repeat" } else { "key" };
            s.push_str(&format!("{verb} {}", key_text(key)));
            if let Some(t) = text {
                s.push(' ');
                s.push_str(&quote(t));
            }
        }
        Event::KeyUp { key } => s.push_str(&format!("keyup {}", key_text(key))),
        Event::Preedit(p) => {
            s.push_str(&format!("preedit {}", quote(&p.text)));
            match p.cursor {
                Some((a, b)) => {
                    s.push_str(&format!(" {a} {b}"));
                }
                None => s.push_str(" -"),
            }
        }
        Event::Commit(t) => {
            s.push_str(&format!("commit {}", quote(t)));
        }
        Event::FileHovered(p) => s.push_str(&format!("file-hover {}", quote(&p.to_string_lossy()))),
        Event::FileHoverEnded => s.push_str("file-hover-end"),
        Event::FilesDropped(paths) => {
            let words: Vec<String> = paths.iter().map(|p| quote(&p.to_string_lossy())).collect();
            s.push_str(&format!("file-drop {}", words.join(" ")));
        }
        Event::Touch { id, pen, phase, x, y } => {
            let what = if *pen { "pen" } else { "finger" };
            let phase = match phase {
                Phase::Started => "started",
                Phase::Moved => "moved",
                Phase::Ended => "ended",
                Phase::Cancelled => "cancelled",
            };
            s.push_str(&format!("touch {id} {what} {phase} {x} {y}"));
        }
        Event::Act(r) => s.push_str(&act_text(r)),
        Event::Told(t) => s.push_str(&told_text(t)),
    }
    s
}

/// The flags of a window's decorations, by their names in the log.
const CHROME_FLAGS: [&str; 6] = ["client", "maximized", "fullscreen", "active", "dark", "resizable"];

/// What the platform told, as a log line names it.
fn told_text(t: &Told) -> String {
    match t {
        Told::Resized { size, scale } => format!("resize {} {} {scale}", size.0, size.1),
        Told::Focused => "focus".to_owned(),
        Told::Visible(true) => "visible".to_owned(),
        Told::Visible(false) => "hidden".to_owned(),
        Told::Chrome(c) => {
            let on = [c.client, c.maximized, c.fullscreen, c.active, c.dark, c.resizable];
            let buttons = c
                .window_buttons
                .map(|b| format!("buttons{}", b.map(|v| v.to_string()).join(",")));
            let safe = c
                .safe_area
                .map(|b| format!("safe{}", b.map(|v| v.to_string()).join(",")));
            let keyboard = (c.keyboard > 0).then(|| format!("keyboard{}", c.keyboard));
            let flags: Vec<&str> = CHROME_FLAGS
                .iter()
                .zip(on)
                .filter_map(|(n, on)| on.then_some(*n))
                .chain(buttons.as_deref())
                .chain(safe.as_deref())
                .chain(keyboard.as_deref())
                .collect();
            let flags = if flags.is_empty() {
                "none".to_owned()
            } else {
                flags.join("+")
            };
            format!("chrome {flags} {}", quote(&c.title))
        }
        Told::Access(true) => "access on".to_owned(),
        Told::Access(false) => "access off".to_owned(),
        Told::Settings(s) => {
            use crate::text::settings::Subpixel;
            let subpixel = match s.subpixel {
                None => "0",
                Some(Subpixel::Rgb) => "rgb",
                Some(Subpixel::Bgr) => "bgr",
                Some(Subpixel::VRgb) => "vrgb",
                Some(Subpixel::VBgr) => "vbgr",
            };
            let number = |v: Option<f32>| v.map_or_else(|| "-".to_owned(), |n| n.to_string());
            format!(
                "settings {} {subpixel} {} {} {}",
                u8::from(s.antialias),
                number(s.gamma),
                number(s.contrast),
                u8::from(s.stem_darkening)
            )
        }
        Told::DoubleClickTime(time) => format!("double-click-time {}", time.as_nanos()),
        Told::Lost => "lost".to_owned(),
        Told::Paste { len: None, .. } => "paste -".to_owned(),
        Told::Paste {
            len: Some(len),
            text: None,
        } => format!("paste {len}"),
        Told::Paste {
            len: Some(len),
            text: Some(text),
        } => format!("paste {len} {}", quote(text)),
        Told::PasteImage(None) => "paste-image -".to_owned(),
        Told::PasteImage(Some(PastedImage { mime, len, bytes: None })) => format!("paste-image {mime} {len}"),
        Told::PasteImage(Some(PastedImage {
            mime,
            len,
            bytes: Some(bytes),
        })) => format!("paste-image {mime} {len} {}", hex(bytes)),
        Told::PasteFiles(None) => "paste-files -".to_owned(),
        Told::PasteFiles(Some(paths)) => {
            let words: Vec<String> = paths.iter().map(|p| quote(&p.to_string_lossy())).collect();
            format!("paste-files {}", words.join(" "))
        }
        Told::Quit => "quit".to_owned(),
        Told::WindowDrag { clicks } => format!("window-drag {clicks}"),
        Told::Typed(number) => format!("typed {number}"),
        Told::Speech { id, heard } => format!("speech {id} {}", heard_text(heard)),
    }
}

/// The reasons no session can listen, by their names in the log.
const UNAVAILABLE: [(crate::speech::Unavailable, &str); 10] = {
    use crate::speech::{Unavailable as U, UsageKey};
    [
        (U::MicrophoneDenied, "microphone-denied"),
        (U::SpeechDenied, "speech-denied"),
        (U::SpeechRestricted, "speech-restricted"),
        (U::LanguageNotOnDevice, "language-not-on-device"),
        (U::RecognizerNotReady, "recognizer-not-ready"),
        (U::NoInputDevice, "no-input-device"),
        (U::Busy, "busy"),
        (U::MissingUsageKey(UsageKey::Microphone), "no-microphone-key"),
        (U::MissingUsageKey(UsageKey::SpeechRecognition), "no-speech-key"),
        (U::Unsupported, "unsupported"),
    ]
};

/// What the speech recognizer said, as its log line has it.
fn heard_text(heard: &crate::speech::Heard) -> String {
    use crate::speech::{Availability, EndReason, Heard};
    let name = |why: &crate::speech::Unavailable| {
        UNAVAILABLE
            .iter()
            .find(|(u, _)| u == why)
            .map_or("unsupported", |(_, n)| *n)
    };
    match heard {
        Heard::Available(Availability::Ready) => "available".to_owned(),
        Heard::Available(Availability::WillAsk) => "available will-ask".to_owned(),
        Heard::Available(Availability::Unavailable(why)) => format!("unavailable {}", name(why)),
        Heard::Listening => "listening".to_owned(),
        Heard::Text(text) => format!("text {}", quote(text)),
        Heard::Level(level) => format!("level {level}"),
        Heard::Ended(EndReason::Stopped) => "ended stopped".to_owned(),
        Heard::Ended(EndReason::Limit) => "ended limit".to_owned(),
        Heard::Ended(EndReason::Background) => "ended background".to_owned(),
        Heard::Ended(EndReason::Interrupted) => "ended interrupted".to_owned(),
        Heard::Ended(EndReason::InputChanged) => "ended input-changed".to_owned(),
        Heard::Ended(EndReason::Unavailable(why)) => format!("ended unavailable {}", name(why)),
        Heard::Ended(EndReason::Failed(error)) => format!("ended failed {}", quote(error)),
        Heard::Closed => "closed".to_owned(),
    }
}

/// What the speech recognizer said, from its log line's words.
fn parse_heard(w: &[&str]) -> Result<crate::speech::Heard, String> {
    use crate::speech::{Availability, EndReason, Heard};
    let why = |name: &str| {
        UNAVAILABLE
            .iter()
            .find(|(_, n)| *n == name)
            .map(|(u, _)| u.clone())
            .ok_or_else(|| format!("not a reason speech is unavailable: {name}"))
    };
    Ok(match w {
        ["available"] => Heard::Available(Availability::Ready),
        ["available", "will-ask"] => Heard::Available(Availability::WillAsk),
        ["unavailable", name] => Heard::Available(Availability::Unavailable(why(name)?)),
        ["listening"] => Heard::Listening,
        ["text", text] => Heard::Text((*text).to_owned()),
        ["level", level] => Heard::Level(level.parse().map_err(|_| format!("not a sound level: {level}"))?),
        ["ended", "stopped"] => Heard::Ended(EndReason::Stopped),
        ["ended", "limit"] => Heard::Ended(EndReason::Limit),
        ["ended", "background"] => Heard::Ended(EndReason::Background),
        ["ended", "interrupted"] => Heard::Ended(EndReason::Interrupted),
        ["ended", "input-changed"] => Heard::Ended(EndReason::InputChanged),
        ["ended", "unavailable", name] => Heard::Ended(EndReason::Unavailable(why(name)?)),
        ["ended", "failed", error] => Heard::Ended(EndReason::Failed((*error).to_owned())),
        ["closed"] => Heard::Closed,
        // Its first word alone: the rest may be what was said.
        _ => {
            return Err(format!(
                "not what a speech recognizer says: {}",
                w.first().copied().unwrap_or_default()
            ));
        }
    })
}

/// What the platform told, from its log line's words, if it is that.
fn parse_told(w: &[&str]) -> Result<Option<Told>, String> {
    Ok(Some(match w {
        ["resize", width, height, scale] => Told::Resized {
            size: (
                width.parse().map_err(|_| format!("not a width: {width}"))?,
                height.parse().map_err(|_| format!("not a height: {height}"))?,
            ),
            scale: scale.parse().map_err(|_| format!("not a scale: {scale}"))?,
        },
        ["focus"] => Told::Focused,
        ["visible"] => Told::Visible(true),
        ["hidden"] => Told::Visible(false),
        ["chrome", flags, title] => {
            let mut c = crate::window::Chrome {
                title: (*title).to_owned(),
                ..crate::window::Chrome::default()
            };
            for flag in flags.split('+').filter(|f| *f != "none") {
                if let Some(at) = flag.strip_prefix("buttons") {
                    let at: Vec<u32> = at
                        .split(',')
                        .map(str::parse)
                        .collect::<Result<_, _>>()
                        .map_err(|_| format!("not window buttons: {flag}"))?;
                    c.window_buttons = Some(at.try_into().map_err(|_| format!("not window buttons: {flag}"))?);
                    continue;
                }
                if let Some(points) = flag.strip_prefix("keyboard") {
                    c.keyboard = points.parse().map_err(|_| format!("not a keyboard inset: {flag}"))?;
                    continue;
                }
                if let Some(insets) = flag.strip_prefix("safe") {
                    let insets: Vec<u32> = insets
                        .split(',')
                        .map(str::parse)
                        .collect::<Result<_, _>>()
                        .map_err(|_| format!("not a safe area: {flag}"))?;
                    c.safe_area = Some(insets.try_into().map_err(|_| format!("not a safe area: {flag}"))?);
                    continue;
                }
                let on = match flag {
                    "client" => &mut c.client,
                    "maximized" => &mut c.maximized,
                    "fullscreen" => &mut c.fullscreen,
                    "active" => &mut c.active,
                    "dark" => &mut c.dark,
                    "resizable" => &mut c.resizable,
                    f => return Err(format!("unknown decoration flag {f}")),
                };
                *on = true;
            }
            Told::Chrome(c)
        }
        ["access", "on"] => Told::Access(true),
        ["access", "off"] => Told::Access(false),
        ["double-click-time", nanos] => Told::DoubleClickTime(std::time::Duration::from_nanos(
            nanos.parse().map_err(|_| format!("not a double click time: {nanos}"))?,
        )),
        ["lost"] => Told::Lost,
        ["paste", "-"] => Told::Paste { len: None, text: None },
        ["paste-image", "-"] => Told::PasteImage(None),
        ["paste-files", "-"] => Told::PasteFiles(None),
        ["paste-files", paths @ ..] if !paths.is_empty() => {
            Told::PasteFiles(Some(paths.iter().map(std::path::PathBuf::from).collect()))
        }
        ["paste-image", mime, len, tail @ ..] if tail.len() <= 1 => Told::PasteImage(Some(PastedImage {
            mime: (*mime).to_owned(),
            len: len.parse().map_err(|_| format!("not an image length: {len}"))?,
            bytes: tail.first().map(|h| unhex(h)).transpose()?,
        })),
        ["paste", len, tail @ ..] if tail.len() <= 1 => Told::Paste {
            len: Some(len.parse().map_err(|_| format!("not a paste length: {len}"))?),
            text: tail.first().map(|s| (*s).to_owned()),
        },
        ["settings", aa, subpixel, gamma, contrast, stem] => {
            use crate::text::settings::{Subpixel, TextSettings};
            let flag = |s: &str| match s {
                "0" => Ok(false),
                "1" => Ok(true),
                _ => Err(format!("not a settings flag: {s}")),
            };
            let number = |s: &str| match s {
                "-" => Ok(None),
                _ => s.parse().map(Some).map_err(|_| format!("not a settings number: {s}")),
            };
            Told::Settings(TextSettings {
                antialias: flag(aa)?,
                subpixel: match *subpixel {
                    "0" => None,
                    "rgb" => Some(Subpixel::Rgb),
                    "bgr" => Some(Subpixel::Bgr),
                    "vrgb" => Some(Subpixel::VRgb),
                    "vbgr" => Some(Subpixel::VBgr),
                    _ => return Err(format!("not a subpixel order: {subpixel}")),
                },
                gamma: number(gamma)?,
                contrast: number(contrast)?,
                stem_darkening: flag(stem)?,
            })
        }
        ["quit"] => Told::Quit,
        ["window-drag", clicks] => Told::WindowDrag {
            clicks: clicks.parse().map_err(|_| format!("not a click count: {clicks}"))?,
        },
        ["typed", number] => Told::Typed(number.parse().map_err(|_| format!("not a number: {number}"))?),
        ["speech", id, heard @ ..] => Told::Speech {
            id: id.parse().map_err(|_| format!("not a speech number: {id}"))?,
            heard: parse_heard(heard)?,
        },
        _ => return Ok(None),
    }))
}

/// The actions an assistive technology asks, by their names in the log.
const ACTIONS: [(accesskit::Action, &str); 22] = {
    use accesskit::Action as A;
    [
        (A::Click, "click"),
        (A::Focus, "focus"),
        (A::Blur, "blur"),
        (A::Collapse, "collapse"),
        (A::Expand, "expand"),
        (A::CustomAction, "custom"),
        (A::Decrement, "decrement"),
        (A::Increment, "increment"),
        (A::HideTooltip, "hide-tooltip"),
        (A::ShowTooltip, "show-tooltip"),
        (A::ReplaceSelectedText, "replace-selected-text"),
        (A::ScrollDown, "scroll-down"),
        (A::ScrollLeft, "scroll-left"),
        (A::ScrollRight, "scroll-right"),
        (A::ScrollUp, "scroll-up"),
        (A::ScrollIntoView, "scroll-into-view"),
        (A::ScrollToPoint, "scroll-to-point"),
        (A::SetScrollOffset, "set-scroll-offset"),
        (A::SetTextSelection, "set-text-selection"),
        (A::SetSequentialFocusNavigationStartingPoint, "set-focus-start"),
        (A::SetValue, "set-value"),
        (A::ShowContextMenu, "show-context-menu"),
    ]
};

/// The scroll hints a request names, by their names in the log.
const HINTS: [(accesskit::ScrollHint, &str); 6] = {
    use accesskit::ScrollHint as H;
    [
        (H::TopLeft, "top-left"),
        (H::BottomRight, "bottom-right"),
        (H::TopEdge, "top-edge"),
        (H::BottomEdge, "bottom-edge"),
        (H::LeftEdge, "left-edge"),
        (H::RightEdge, "right-edge"),
    ]
};

/// An action request's words: `act <action> <node> <tree> [data]`, the
/// tree `root` or its id in hex.
fn act_text(r: &accesskit::ActionRequest) -> String {
    use accesskit::{ActionData as D, ScrollUnit};
    let action = ACTIONS.iter().find(|(a, _)| *a == r.action).map_or("click", |(_, n)| n);
    let tree = if r.target_tree == accesskit::TreeId::ROOT {
        "root".to_owned()
    } else {
        format!("{:x}", r.target_tree.0.as_u128())
    };
    let mut s = format!("act {action} {} {tree}", r.target_node.0);
    let data = match &r.data {
        None => String::new(),
        Some(D::CustomAction(n)) => format!(" custom {n}"),
        Some(D::Value(v)) => format!(" value {}", quote(v)),
        Some(D::NumericValue(v)) => format!(" number {v}"),
        Some(D::ScrollUnit(ScrollUnit::Item)) => " unit item".to_owned(),
        Some(D::ScrollUnit(ScrollUnit::Page)) => " unit page".to_owned(),
        Some(D::ScrollHint(h)) => {
            format!(
                " hint {}",
                HINTS.iter().find(|(k, _)| k == h).map_or("top-left", |(_, n)| n)
            )
        }
        Some(D::ScrollToPoint(p)) => format!(" point {} {}", p.x, p.y),
        Some(D::SetScrollOffset(p)) => format!(" offset {} {}", p.x, p.y),
        Some(D::SetTextSelection(t)) => format!(
            " selection {} {} {} {}",
            t.anchor.node.0, t.anchor.character_index, t.focus.node.0, t.focus.character_index
        ),
    };
    s.push_str(&data);
    s
}

/// An action request from its words after `act`.
fn parse_act(w: &[&str]) -> Result<Event, String> {
    use accesskit::{ActionData as D, NodeId, Point, ScrollUnit, TextPosition, TextSelection};
    let [action, node, tree, data @ ..] = w else {
        return Err("want `act <action> <node> <tree> [data]`".to_owned());
    };
    let action = ACTIONS
        .iter()
        .find(|(_, n)| n == action)
        .map(|(a, _)| *a)
        .ok_or_else(|| format!("unknown action {action}"))?;
    let id = |s: &str| s.parse::<u64>().map(NodeId).map_err(|_| format!("not a node: {s}"));
    let n64 = |s: &str| s.parse::<f64>().map_err(|_| format!("not a number: {s}"));
    let index = |s: &str| s.parse::<usize>().map_err(|_| format!("not an index: {s}"));
    let target_tree = match *tree {
        "root" => accesskit::TreeId::ROOT,
        hex => accesskit::TreeId(accesskit::Uuid::from_u128(
            u128::from_str_radix(hex, 16).map_err(|_| format!("not a tree: {hex}"))?,
        )),
    };
    let data = match data {
        [] => None,
        ["custom", n] => Some(D::CustomAction(n.parse().map_err(|_| format!("not a number: {n}"))?)),
        ["value", v] => Some(D::Value((*v).into())),
        ["number", v] => Some(D::NumericValue(n64(v)?)),
        ["unit", "item"] => Some(D::ScrollUnit(ScrollUnit::Item)),
        ["unit", "page"] => Some(D::ScrollUnit(ScrollUnit::Page)),
        ["hint", h] => Some(D::ScrollHint(
            HINTS
                .iter()
                .find(|(_, n)| n == h)
                .map(|(k, _)| *k)
                .ok_or_else(|| format!("unknown hint {h}"))?,
        )),
        ["point", x, y] => Some(D::ScrollToPoint(Point::new(n64(x)?, n64(y)?))),
        ["offset", x, y] => Some(D::SetScrollOffset(Point::new(n64(x)?, n64(y)?))),
        ["selection", an, ai, fnode, fi] => Some(D::SetTextSelection(TextSelection {
            anchor: TextPosition {
                node: id(an)?,
                character_index: index(ai)?,
            },
            focus: TextPosition {
                node: id(fnode)?,
                character_index: index(fi)?,
            },
        })),
        _ => return Err("unknown action data".to_owned()),
    };
    Ok(Event::Act(accesskit::ActionRequest {
        action,
        target_tree,
        target_node: id(node)?,
        data,
    }))
}

fn parse_event(rest: &str) -> Result<Event, String> {
    let words = tokens(rest)?;
    let w: Vec<&str> = words.iter().map(String::as_str).collect();
    let num = |s: &str| s.parse::<f32>().map_err(|_| format!("not a number: {s}"));
    if let Some(told) = parse_told(&w)? {
        return Ok(Event::Told(told));
    }
    Ok(match w.as_slice() {
        ["move", x, y] => Event::Moved(num(x)?, num(y)?),
        ["leave"] => Event::Left,
        ["blur"] => Event::Blur,
        ["down"] => Event::Primary(true),
        ["up"] => Event::Primary(false),
        ["secondary"] => Event::ButtonDown(PointerButton::Secondary),
        ["middle"] => Event::ButtonDown(PointerButton::Middle),
        ["button", n] => Event::ButtonDown(PointerButton::Other(
            n.parse().map_err(|_| format!("not a button number: {n}"))?,
        )),
        ["touch", id, what, phase, x, y] => Event::Touch {
            id: id.parse().map_err(|_| format!("not a touch id: {id}"))?,
            pen: match *what {
                "pen" => true,
                "finger" => false,
                w => return Err(format!("a touch is a finger or a pen, not {w}")),
            },
            phase: match *phase {
                "started" => Phase::Started,
                "moved" => Phase::Moved,
                "ended" => Phase::Ended,
                "cancelled" => Phase::Cancelled,
                p => return Err(format!("unknown phase {p}")),
            },
            x: num(x)?,
            y: num(y)?,
        },
        ["wheel", kind, x, y, phase] => {
            let (x, y) = (num(x)?, num(y)?);
            let delta = match *kind {
                "lines" => WheelDelta::Lines(x, y),
                "pixels" => WheelDelta::Pixels(x, y),
                k => return Err(format!("a wheel delta is lines or pixels, not {k}")),
            };
            let phase = WHEEL_PHASES
                .iter()
                .find(|(_, n)| n == phase)
                .map(|(p, _)| *p)
                .ok_or_else(|| format!("unknown wheel phase {phase}"))?;
            Event::Wheel { delta, phase }
        }
        ["mods", list] => {
            let mut m = Modifiers::default();
            for name in list.split('+').filter(|n| *n != "none") {
                match name {
                    "shift" => m.shift = true,
                    "ctrl" => m.control = true,
                    "alt" => m.alt = true,
                    "cmd" => m.command = true,
                    n => return Err(format!("unknown modifier {n}")),
                }
            }
            Event::Modifiers(m)
        }
        [verb @ ("key" | "repeat"), rest @ ..] => {
            let (key, text) = parse_key(rest)?;
            let text = match text {
                [] => None,
                [t] => Some((*t).to_owned()),
                _ => return Err("a key types one text".to_owned()),
            };
            Event::Key {
                key,
                text,
                repeat: *verb == "repeat",
            }
        }
        ["keyup", rest @ ..] => {
            let (key, suffix) = parse_key(rest)?;
            if !suffix.is_empty() {
                return Err("a key release has no text".to_owned());
            }
            Event::KeyUp { key }
        }
        ["preedit", text, "-"] => Event::Preedit(Preedit {
            text: (*text).to_owned(),
            cursor: None,
        }),
        ["preedit", text, a, b] => Event::Preedit(Preedit {
            text: (*text).to_owned(),
            cursor: Some((
                a.parse().map_err(|_| format!("not a byte offset: {a}"))?,
                b.parse().map_err(|_| format!("not a byte offset: {b}"))?,
            )),
        }),
        ["commit", text] => Event::Commit((*text).to_owned()),
        ["file-hover", path] => Event::FileHovered((*path).into()),
        ["file-hover-end"] => Event::FileHoverEnded,
        ["file-drop", paths @ ..] if !paths.is_empty() => Event::FilesDropped(paths.iter().map(Into::into).collect()),
        ["act", rest @ ..] => parse_act(rest)?,
        _ => return Err("unknown event".to_owned()),
    })
}

/// Every named key winit has (0.30, `keyboard.rs`, in its order), each
/// logged by its own name (its `Debug`, which is the W3C `key` value bar
/// winit's few exceptions), so every key an app may read reads back as
/// itself (Codex r11 4). A test holds the list to winit's whole enum.
const NAMED_KEYS: [NamedKey; 306] = {
    use NamedKey as K;
    [
        K::Alt,
        K::AltGraph,
        K::CapsLock,
        K::Control,
        K::Fn,
        K::FnLock,
        K::NumLock,
        K::ScrollLock,
        K::Shift,
        K::Symbol,
        K::SymbolLock,
        K::Meta,
        K::Hyper,
        K::Super,
        K::Enter,
        K::Tab,
        K::Space,
        K::ArrowDown,
        K::ArrowLeft,
        K::ArrowRight,
        K::ArrowUp,
        K::End,
        K::Home,
        K::PageDown,
        K::PageUp,
        K::Backspace,
        K::Clear,
        K::Copy,
        K::CrSel,
        K::Cut,
        K::Delete,
        K::EraseEof,
        K::ExSel,
        K::Insert,
        K::Paste,
        K::Redo,
        K::Undo,
        K::Accept,
        K::Again,
        K::Attn,
        K::Cancel,
        K::ContextMenu,
        K::Escape,
        K::Execute,
        K::Find,
        K::Help,
        K::Pause,
        K::Play,
        K::Props,
        K::Select,
        K::ZoomIn,
        K::ZoomOut,
        K::BrightnessDown,
        K::BrightnessUp,
        K::Eject,
        K::LogOff,
        K::Power,
        K::PowerOff,
        K::PrintScreen,
        K::Hibernate,
        K::Standby,
        K::WakeUp,
        K::AllCandidates,
        K::Alphanumeric,
        K::CodeInput,
        K::Compose,
        K::Convert,
        K::FinalMode,
        K::GroupFirst,
        K::GroupLast,
        K::GroupNext,
        K::GroupPrevious,
        K::ModeChange,
        K::NextCandidate,
        K::NonConvert,
        K::PreviousCandidate,
        K::Process,
        K::SingleCandidate,
        K::HangulMode,
        K::HanjaMode,
        K::JunjaMode,
        K::Eisu,
        K::Hankaku,
        K::Hiragana,
        K::HiraganaKatakana,
        K::KanaMode,
        K::KanjiMode,
        K::Katakana,
        K::Romaji,
        K::Zenkaku,
        K::ZenkakuHankaku,
        K::Soft1,
        K::Soft2,
        K::Soft3,
        K::Soft4,
        K::ChannelDown,
        K::ChannelUp,
        K::Close,
        K::MailForward,
        K::MailReply,
        K::MailSend,
        K::MediaClose,
        K::MediaFastForward,
        K::MediaPause,
        K::MediaPlay,
        K::MediaPlayPause,
        K::MediaRecord,
        K::MediaRewind,
        K::MediaStop,
        K::MediaTrackNext,
        K::MediaTrackPrevious,
        K::New,
        K::Open,
        K::Print,
        K::Save,
        K::SpellCheck,
        K::Key11,
        K::Key12,
        K::AudioBalanceLeft,
        K::AudioBalanceRight,
        K::AudioBassBoostDown,
        K::AudioBassBoostToggle,
        K::AudioBassBoostUp,
        K::AudioFaderFront,
        K::AudioFaderRear,
        K::AudioSurroundModeNext,
        K::AudioTrebleDown,
        K::AudioTrebleUp,
        K::AudioVolumeDown,
        K::AudioVolumeUp,
        K::AudioVolumeMute,
        K::MicrophoneToggle,
        K::MicrophoneVolumeDown,
        K::MicrophoneVolumeUp,
        K::MicrophoneVolumeMute,
        K::SpeechCorrectionList,
        K::SpeechInputToggle,
        K::LaunchApplication1,
        K::LaunchApplication2,
        K::LaunchCalendar,
        K::LaunchContacts,
        K::LaunchMail,
        K::LaunchMediaPlayer,
        K::LaunchMusicPlayer,
        K::LaunchPhone,
        K::LaunchScreenSaver,
        K::LaunchSpreadsheet,
        K::LaunchWebBrowser,
        K::LaunchWebCam,
        K::LaunchWordProcessor,
        K::BrowserBack,
        K::BrowserFavorites,
        K::BrowserForward,
        K::BrowserHome,
        K::BrowserRefresh,
        K::BrowserSearch,
        K::BrowserStop,
        K::AppSwitch,
        K::Call,
        K::Camera,
        K::CameraFocus,
        K::EndCall,
        K::GoBack,
        K::GoHome,
        K::HeadsetHook,
        K::LastNumberRedial,
        K::Notification,
        K::MannerMode,
        K::VoiceDial,
        K::TV,
        K::TV3DMode,
        K::TVAntennaCable,
        K::TVAudioDescription,
        K::TVAudioDescriptionMixDown,
        K::TVAudioDescriptionMixUp,
        K::TVContentsMenu,
        K::TVDataService,
        K::TVInput,
        K::TVInputComponent1,
        K::TVInputComponent2,
        K::TVInputComposite1,
        K::TVInputComposite2,
        K::TVInputHDMI1,
        K::TVInputHDMI2,
        K::TVInputHDMI3,
        K::TVInputHDMI4,
        K::TVInputVGA1,
        K::TVMediaContext,
        K::TVNetwork,
        K::TVNumberEntry,
        K::TVPower,
        K::TVRadioService,
        K::TVSatellite,
        K::TVSatelliteBS,
        K::TVSatelliteCS,
        K::TVSatelliteToggle,
        K::TVTerrestrialAnalog,
        K::TVTerrestrialDigital,
        K::TVTimer,
        K::AVRInput,
        K::AVRPower,
        K::ColorF0Red,
        K::ColorF1Green,
        K::ColorF2Yellow,
        K::ColorF3Blue,
        K::ColorF4Grey,
        K::ColorF5Brown,
        K::ClosedCaptionToggle,
        K::Dimmer,
        K::DisplaySwap,
        K::DVR,
        K::Exit,
        K::FavoriteClear0,
        K::FavoriteClear1,
        K::FavoriteClear2,
        K::FavoriteClear3,
        K::FavoriteRecall0,
        K::FavoriteRecall1,
        K::FavoriteRecall2,
        K::FavoriteRecall3,
        K::FavoriteStore0,
        K::FavoriteStore1,
        K::FavoriteStore2,
        K::FavoriteStore3,
        K::Guide,
        K::GuideNextDay,
        K::GuidePreviousDay,
        K::Info,
        K::InstantReplay,
        K::Link,
        K::ListProgram,
        K::LiveContent,
        K::Lock,
        K::MediaApps,
        K::MediaAudioTrack,
        K::MediaLast,
        K::MediaSkipBackward,
        K::MediaSkipForward,
        K::MediaStepBackward,
        K::MediaStepForward,
        K::MediaTopMenu,
        K::NavigateIn,
        K::NavigateNext,
        K::NavigateOut,
        K::NavigatePrevious,
        K::NextFavoriteChannel,
        K::NextUserProfile,
        K::OnDemand,
        K::Pairing,
        K::PinPDown,
        K::PinPMove,
        K::PinPToggle,
        K::PinPUp,
        K::PlaySpeedDown,
        K::PlaySpeedReset,
        K::PlaySpeedUp,
        K::RandomToggle,
        K::RcLowBattery,
        K::RecordSpeedNext,
        K::RfBypass,
        K::ScanChannelsToggle,
        K::ScreenModeNext,
        K::Settings,
        K::SplitScreenToggle,
        K::STBInput,
        K::STBPower,
        K::Subtitle,
        K::Teletext,
        K::VideoModeNext,
        K::Wink,
        K::ZoomToggle,
        K::F1,
        K::F2,
        K::F3,
        K::F4,
        K::F5,
        K::F6,
        K::F7,
        K::F8,
        K::F9,
        K::F10,
        K::F11,
        K::F12,
        K::F13,
        K::F14,
        K::F15,
        K::F16,
        K::F17,
        K::F18,
        K::F19,
        K::F20,
        K::F21,
        K::F22,
        K::F23,
        K::F24,
        K::F25,
        K::F26,
        K::F27,
        K::F28,
        K::F29,
        K::F30,
        K::F31,
        K::F32,
        K::F33,
        K::F34,
        K::F35,
    ]
};

/// A key as a log names it: `named <Name>`, `char <text>`, `dead "<char>"`
/// or `dead none` (a quoted character is read back as one character,
/// `none` never: no character is ambiguous), or `native <kind> [<code>]` (a key winit could not name: its platform
/// code, `unidentified`, `android`, `macos`, `windows`, `xkb` or `web`).
fn key_text(key: &Key) -> String {
    match key {
        Key::Named(n) => format!("named {n:?}"),
        Key::Character(c) => format!("char {}", quote(c)),
        Key::Dead(Some(c)) => format!("dead {}", quote(&c.to_string())),
        // A word no one character reads as (Codex r12 3: `-` was one).
        Key::Dead(None) => "dead none".to_owned(),
        Key::Unidentified(native) => match native {
            NativeKey::Unidentified => "native unidentified".to_owned(),
            NativeKey::Android(c) => format!("native android {c}"),
            NativeKey::MacOS(c) => format!("native macos {c}"),
            NativeKey::Windows(c) => format!("native windows {c}"),
            NativeKey::Xkb(c) => format!("native xkb {c}"),
            NativeKey::Web(s) => format!("native web {}", quote(s)),
        },
    }
}

/// A key from its words after `key` or `repeat` ([`key_text`]), and the
/// words after it.
fn parse_key<'a, 'w>(words: &'a [&'w str]) -> Result<(Key, &'a [&'w str]), String> {
    let code = |c: &str| c.parse::<u32>().map_err(|_| format!("not a key code: {c}"));
    let short = |c: &str| c.parse::<u16>().map_err(|_| format!("not a key code: {c}"));
    Ok(match words {
        ["named", name, rest @ ..] => {
            let named = NAMED_KEYS
                .iter()
                .find(|k| format!("{k:?}") == *name)
                .ok_or_else(|| format!("unknown key {name}"))?;
            (Key::Named(*named), rest)
        }
        ["char", c, rest @ ..] => (Key::Character((*c).into()), rest),
        ["dead", "none", rest @ ..] => (Key::Dead(None), rest),
        ["dead", c, rest @ ..] => {
            let mut chars = c.chars();
            match (chars.next(), chars.next()) {
                (Some(ch), None) => (Key::Dead(Some(ch)), rest),
                _ => return Err(format!("a dead key is one character, not {c}")),
            }
        }
        ["native", "unidentified", rest @ ..] => (Key::Unidentified(NativeKey::Unidentified), rest),
        ["native", kind, c, rest @ ..] => {
            let native = match *kind {
                "android" => NativeKey::Android(code(c)?),
                "macos" => NativeKey::MacOS(short(c)?),
                "windows" => NativeKey::Windows(short(c)?),
                "xkb" => NativeKey::Xkb(code(c)?),
                "web" => NativeKey::Web((*c).into()),
                k => return Err(format!("unknown native key kind {k}")),
            };
            (Key::Unidentified(native), rest)
        }
        _ => return Err("a key is named, char, dead or native".to_owned()),
    })
}

/// `s` quoted, as [`tokens`] reads it back.
/// `bytes` as lowercase hex, two digits a byte.
fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len().saturating_mul(2));
    for b in bytes {
        for nibble in [b >> 4, b & 0x0f] {
            s.push(char::from(DIGITS.get(usize::from(nibble)).copied().unwrap_or(b'0')));
        }
    }
    s
}

/// The bytes `s`, two hex digits each, spells.
fn unhex(s: &str) -> Result<Vec<u8>, String> {
    if !s.len().is_multiple_of(2) {
        return Err("an odd number of hex digits".to_owned());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| {
            s.get(i..i.saturating_add(2))
                .and_then(|d| u8::from_str_radix(d, 16).ok())
                .ok_or_else(|| format!("not hex at {i}"))
        })
        .collect()
}

pub(crate) fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len().saturating_add(2));
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                out.push_str(&format!("\\u{{{:x}}}", u32::from(c)));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The words of a line: split at spaces, a quoted text one word.
fn tokens(line: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        let mut word = String::new();
        if c == '"' {
            chars.next();
            loop {
                match chars.next() {
                    None => return Err("a text is not closed".to_owned()),
                    Some('"') => break,
                    Some('\\') => match chars.next() {
                        Some('\\') => word.push('\\'),
                        Some('"') => word.push('"'),
                        Some('n') => word.push('\n'),
                        Some('r') => word.push('\r'),
                        Some('t') => word.push('\t'),
                        Some('u') => {
                            if chars.next() != Some('{') {
                                return Err("want \\u{…}".to_owned());
                            }
                            let hex: String = chars.by_ref().take_while(|&c| c != '}').collect();
                            let c = u32::from_str_radix(&hex, 16)
                                .ok()
                                .and_then(char::from_u32)
                                .ok_or_else(|| format!("not a character: \\u{{{hex}}}"))?;
                            word.push(c);
                        }
                        other => return Err(format!("unknown escape {other:?}")),
                    },
                    Some(c) => word.push(c),
                }
            }
        } else {
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() {
                    break;
                }
                word.push(c);
                chars.next();
            }
        }
        out.push(word);
    }
    Ok(out)
}

/// `key` by its name where the platform gives only the character it types:
/// Return and Tab of an iPhone's keyboard come as `\n` and `\t`.
fn named(key: Key) -> Key {
    match &key {
        Key::Character(c) if matches!(c.as_str(), "\n" | "\r") => Key::Named(NamedKey::Enter),
        Key::Character(c) if c == "\t" => Key::Named(NamedKey::Tab),
        _ => key,
    }
}

/// The input in what a phone's keyboard typed, `composes` where the input
/// takes composed text: a character is a key pressed and let go, as winit
/// tells one; a word at once (dictated, or suggested) is composed text.
pub(crate) fn from_typed(typed: gui_display::typing::Typed, composes: bool) -> Vec<Event> {
    use gui_display::typing::Typed;
    let press = |key: Key, text: Option<String>| {
        [
            Event::Key {
                key: key.clone(),
                text,
                repeat: false,
            },
            Event::KeyUp { key },
        ]
    };
    let named_key = |key| press(Key::Named(key), None).into();
    match typed {
        Typed::Text(text) if composes && text.chars().nth(1).is_some() => vec![Event::Commit(text)],
        Typed::Text(text) => text
            .chars()
            .flat_map(|c| press(named(Key::Character(c.to_string().into())), Some(c.to_string())))
            .collect(),
        Typed::Backspace => named_key(NamedKey::Backspace),
        Typed::Left => named_key(NamedKey::ArrowLeft),
        Typed::Right => named_key(NamedKey::ArrowRight),
        Typed::Compose(text, cursor) => vec![Event::Preedit(Preedit {
            text,
            cursor: Some(cursor),
        })],
        Typed::Commit(text) => vec![Event::Commit(text)],
    }
}

/// The input in a winit window event at `scale` (physical pixels per
/// logical pixel), as the platform thread logs and routes it; `None` for
/// what is not input (or input `gui` takes no notice of: the release of a
/// button other than the primary, key releases).
#[must_use]
pub fn from_winit(event: winit::event::WindowEvent, scale: f32) -> Option<Event> {
    use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent};
    use winit::keyboard::ModifiersState;

    use crate::convert::f64_to_f32;
    Some(match event {
        WindowEvent::CursorMoved { position, .. } => {
            Event::Moved(f64_to_f32(position.x) / scale, f64_to_f32(position.y) / scale)
        }
        WindowEvent::CursorLeft { .. } => Event::Left,
        WindowEvent::MouseInput {
            state,
            button: MouseButton::Left,
            ..
        } => Event::Primary(state == ElementState::Pressed),
        // Every other button counts as it goes down (a press outside a layer
        // dismisses it whichever button it is: ADR-0024).
        WindowEvent::MouseInput {
            state: ElementState::Pressed,
            button,
            ..
        } => Event::ButtonDown(match button {
            MouseButton::Left => PointerButton::Primary,
            MouseButton::Right => PointerButton::Secondary,
            MouseButton::Middle => PointerButton::Middle,
            // Back and forward are buttons 3 and 4, as the DOM numbers them.
            MouseButton::Back => PointerButton::Other(3),
            MouseButton::Forward => PointerButton::Other(4),
            MouseButton::Other(n) => PointerButton::Other(n),
        }),
        // What winit tells of the phase: a notched wheel's lines have none;
        // a trackpad's pixels start, move and end (on Wayland, where the
        // compositor sends no momentum; on X11 they only move, which the
        // router takes as unphased). On macOS winit folds the gesture's
        // phase and its momentum's into one, and the window reads the
        // `NSEvent`'s own instead ([`gui_display::current_scroll`]).
        WindowEvent::MouseWheel { delta, phase, .. } => match delta {
            MouseScrollDelta::LineDelta(x, y) => Event::Wheel {
                delta: WheelDelta::Lines(x, y),
                phase: WheelPhase::None,
            },
            MouseScrollDelta::PixelDelta(p) => Event::Wheel {
                delta: WheelDelta::Pixels(f64_to_f32(p.x) / scale, f64_to_f32(p.y) / scale),
                phase: match phase {
                    winit::event::TouchPhase::Started => WheelPhase::Began,
                    winit::event::TouchPhase::Moved => WheelPhase::Changed,
                    winit::event::TouchPhase::Ended => WheelPhase::Ended,
                    winit::event::TouchPhase::Cancelled => WheelPhase::Cancelled,
                },
            },
        },
        WindowEvent::ModifiersChanged(m) => {
            let s = m.state();
            Event::Modifiers(Modifiers {
                shift: s.contains(ModifiersState::SHIFT),
                control: s.contains(ModifiersState::CONTROL),
                alt: s.contains(ModifiersState::ALT),
                command: s.contains(ModifiersState::SUPER),
            })
        }
        WindowEvent::KeyboardInput { event, .. } => match event.state {
            ElementState::Pressed => Event::Key {
                key: named(event.logical_key),
                text: event.text.map(|t| t.to_string()),
                repeat: event.repeat,
            },
            ElementState::Released => Event::KeyUp {
                key: named(event.logical_key),
            },
        },
        WindowEvent::Ime(Ime::Preedit(text, cursor)) => Event::Preedit(Preedit { text, cursor }),
        WindowEvent::Ime(Ime::Commit(text)) => Event::Commit(text),
        // An Apple Pencil reports its altitude; a finger does not.
        WindowEvent::Touch(t) => Event::Touch {
            id: t.id,
            pen: matches!(
                t.force,
                Some(winit::event::Force::Calibrated {
                    altitude_angle: Some(_),
                    ..
                })
            ),
            phase: t.phase.into(),
            x: f64_to_f32(t.location.x) / scale,
            y: f64_to_f32(t.location.y) / scale,
        },
        // Another input source was chosen mid-composition: what it held is gone.
        WindowEvent::Ime(Ime::Disabled) => Event::Preedit(Preedit::default()),
        WindowEvent::HoveredFile(path) => Event::FileHovered(path),
        WindowEvent::HoveredFileCancelled => Event::FileHoverEnded,
        WindowEvent::DroppedFile(path) => Event::FilesDropped(vec![path]),
        _ => return None,
    })
}

/// What an event becomes: input for the UI thread, or a wheel step for the
/// render thread.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Routed {
    Ui(Input),
    /// The wheel at `point` (logical window pixels) moved `delta` (positive
    /// moves the content up and left): a trackpad's (`precise`) is
    /// resampled, a notched wheel's applied; `phase`: its place in the
    /// platform's gesture.
    Wheel {
        point: (f32, f32),
        delta: (f32, f32),
        precise: bool,
        phase: WheelPhase,
    },
    /// What the platform told of its window, in order with the input.
    Told(Told),
}

/// The platform thread's state for routing: where the pointer is and which
/// modifiers are held.
#[derive(Clone, Debug, Default)]
pub(crate) struct Router {
    cursor: (f32, f32),
    modifiers: Modifiers,
    /// The platform told a gesture's beginning and has not told its end:
    /// its moves are phased. Moves with none open (X11's, which winit
    /// tells only as moves) are unphased.
    phased: bool,
    /// What of the wheel's deltas was finer than scroll motion's unit,
    /// carried to the next ([`super::motion::Carry`]): the one place a
    /// pixel amount becomes units, for both routes alike.
    carry: super::motion::Carry,
}

impl Router {
    /// Where the pointer is, as the events routed so far put it.
    pub(crate) fn cursor(&self) -> (f32, f32) {
        self.cursor
    }

    /// The modifiers held, as the events routed so far told them.
    pub(crate) fn modifiers(&self) -> Modifiers {
        self.modifiers
    }

    /// What `event` becomes.
    pub(crate) fn route(&mut self, event: Event) -> Routed {
        let (x, y) = self.cursor;
        Routed::Ui(match event {
            Event::Moved(x, y) => {
                self.cursor = (x, y);
                Input::PointerMoved { x, y }
            }
            Event::Left => Input::PointerLeft,
            Event::Blur => Input::Blur,
            Event::Primary(true) => Input::MouseDown { x, y },
            Event::Primary(false) => Input::MouseUp { x, y },
            Event::ButtonDown(PointerButton::Primary) => Input::MouseDown { x, y },
            Event::ButtonDown(button) => Input::ButtonDown { x, y, button },
            Event::Wheel { delta, phase } => {
                // In whole units of scroll motion, what is finer carried
                // to the next ([`super::motion`]), on both routes alike: an
                // `f32` holds a whole number of units exactly.
                let (delta, precise) = match delta {
                    WheelDelta::Lines(x, y) => ((-x * LINE_SCROLL, -y * LINE_SCROLL), false),
                    WheelDelta::Pixels(x, y) => ((-x, -y), true),
                };
                let delta = super::motion::px2(self.carry.take(delta));
                // A notched wheel's turns have no phases anywhere.
                let phase = match phase {
                    _ if !precise => WheelPhase::None,
                    WheelPhase::Changed if !self.phased => WheelPhase::None,
                    p => p,
                };
                self.phased = matches!(
                    phase,
                    WheelPhase::Touched
                        | WheelPhase::Began
                        | WheelPhase::Changed
                        | WheelPhase::Ended
                        | WheelPhase::MomentumBegan
                        | WheelPhase::Momentum
                );
                return Routed::Wheel {
                    point: self.cursor,
                    delta,
                    precise,
                    phase,
                };
            }
            Event::Modifiers(m) => {
                self.modifiers = m;
                Input::Modifiers(m)
            }
            Event::Key { key, text, repeat } => Input::Key(KeyEvent {
                key,
                text,
                modifiers: self.modifiers,
                repeat,
            }),
            Event::KeyUp { key } => Input::KeyUp(KeyEvent {
                key,
                text: None,
                modifiers: self.modifiers,
                repeat: false,
            }),
            Event::Preedit(p) => Input::Ime(ImeEvent::Preedit(p)),
            Event::Commit(t) => Input::Ime(ImeEvent::Commit(t)),
            Event::FileHovered(_) => Input::FilesHovered(true),
            Event::FileHoverEnded => Input::FilesHovered(false),
            Event::FilesDropped(paths) => Input::FilesDropped { x, y, paths },
            Event::Act(r) => Input::Act(r),
            Event::Told(t) => return Routed::Told(t),
            Event::Touch { id, pen, phase, x, y } => Input::Touch(TouchEvent {
                id,
                kind: if pen { PointerKind::Pen } else { PointerKind::Touch },
                phase: match phase {
                    Phase::Started => TouchPhase::Started,
                    Phase::Moved => TouchPhase::Moved,
                    Phase::Ended => TouchPhase::Ended,
                    Phase::Cancelled => TouchPhase::Cancelled,
                },
                x,
                y,
            }),
        })
    }
}

/// Writes the events to a log as the render thread takes them, with what
/// it did between them ([`Observation`]). The render thread only sends each
/// line down a channel; a thread of its own formats and writes it, line by
/// line, so a crash loses at most the line being written.
pub struct Recorder(Output);

enum Output {
    Legacy(Sender<(Instant, Line)>),
    Field(Sender<crate::window::ToUi>),
}

/// A line the recorder writes: an event, an observation, or a grant for a
/// frame presented then.
pub(crate) enum Line {
    Event(Event),
    Observed(Observation),
    Grant(Instant),
    Drawn(u64, Instant),
    Incident(crate::field::Incident),
    IncidentBatch(Box<(crate::field::Incident, Vec<crate::field::Summary>)>),
    Report(Box<crate::field::Summary>),
    Finish,
    Wake,
}

/// A platform event carried to its UI turn with the producer's context.
pub(crate) struct StampedEvent {
    pub(crate) at: Instant,
    pub(crate) seen: super::Seen,
    pub(crate) event: Event,
}

impl Line {
    pub(crate) fn text(self, at: Instant, start: Instant, redacted: bool) -> String {
        let since = |t: Instant| t.saturating_duration_since(start).as_secs_f64();
        let t = since(at);
        match self {
            Self::Event(mut event) => {
                if redacted {
                    redact(&mut event);
                }
                event_line(t, &event)
            }
            Self::Observed(what) => observation_line(t, what),
            Self::Grant(present) => observation_line(t, Observation::Grant(Some(since(present)))),
            Self::Drawn(frame, present) => observation_line(t, Observation::Drawn(frame, Some(since(present)))),
            Self::Incident(incident) => incident.text(t),
            Self::Report(report) => report.text(t),
            Self::Finish => "end clean".to_owned(),
            Self::Wake | Self::IncidentBatch(_) => String::new(),
        }
    }
}

fn substitute(c: char) -> char {
    if c.is_whitespace() {
        ' '
    } else if c.is_uppercase() {
        'A'
    } else if c.is_lowercase() {
        'a'
    } else if c.is_numeric() {
        '0'
    } else {
        'x'
    }
}

fn mask(s: &str) -> String {
    s.chars().map(substitute).collect()
}

fn redact_key(key: &mut Key) {
    match key {
        Key::Character(chars) | Key::Unidentified(NativeKey::Web(chars)) => {
            *chars = mask(chars).as_str().into();
        }
        Key::Dead(Some(c)) => *c = substitute(*c),
        _ => {}
    }
}

fn redact(event: &mut Event) {
    match event {
        Event::Key { key, text, .. } => {
            redact_key(key);
            if let Some(s) = text {
                *s = mask(s);
            }
        }
        Event::KeyUp { key } => redact_key(key),
        Event::Preedit(p) => {
            // The original offsets count UTF-8 bytes. Each replacement
            // occupies one byte, so count the preceding characters.
            let offset = |at| p.text.char_indices().take_while(|(i, _)| *i < at).count();
            p.cursor = p.cursor.map(|(a, b)| (offset(a), offset(b)));
            p.text = mask(&p.text);
        }
        Event::Commit(s) => *s = mask(s),
        Event::FileHovered(p) => *p = mask(&p.to_string_lossy()).into(),
        Event::FilesDropped(paths) => {
            for p in paths {
                *p = mask(&p.to_string_lossy()).into();
            }
        }
        Event::Act(r) => match &mut r.data {
            Some(accesskit::ActionData::Value(s)) => *s = mask(s).into(),
            Some(accesskit::ActionData::NumericValue(v)) => *v = 0.0,
            _ => {}
        },
        Event::Told(Told::Chrome(c)) => c.title = mask(&c.title),
        Event::Told(Told::Paste { text, .. }) => *text = None,
        Event::Told(Told::PasteImage(Some(image))) => image.bytes = None,
        // Not `mask`, which keeps where each word begins and ends.
        Event::Told(Told::Speech {
            heard: crate::speech::Heard::Text(text),
            ..
        }) => *text = "x".repeat(text.chars().count()),
        Event::Told(Told::PasteFiles(Some(paths))) => {
            for p in paths.iter_mut() {
                *p = mask(&p.to_string_lossy()).into();
            }
        }
        _ => {}
    }
}

impl Recorder {
    /// Start a log at `path` with `header`, its time 0 now.
    ///
    /// # Errors
    ///
    /// When the file cannot be made or the writing thread cannot start.
    pub fn start(path: &Path, header: &Header) -> std::io::Result<Self> {
        let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
        file.write_all(header_text(header, V3_MAGIC).as_bytes())?;
        file.flush()?;
        let (tx, rx) = mpsc::channel::<(Instant, Line)>();
        let start = Instant::now();
        std::thread::Builder::new()
            .name("gui input log".to_owned())
            .spawn(move || {
                for (at, line) in rx {
                    let line = line.text(at, start, false);
                    if writeln!(file, "{line}").and_then(|()| file.flush()).is_err() {
                        return;
                    }
                }
            })?;
        Ok(Self(Output::Legacy(tx)))
    }

    pub(crate) fn field(tx: Sender<crate::window::ToUi>) -> Self {
        Self(Output::Field(tx))
    }

    fn send(&self, at: Instant, line: Line) {
        match &self.0 {
            Output::Legacy(tx) => {
                tx.send((at, line)).ok();
            }
            Output::Field(tx) => {
                tx.send(crate::window::ToUi::Record(at, line)).ok();
            }
        }
    }

    /// The render thread did `what` now, after the events it recorded.
    pub fn observe(&self, what: Observation) {
        self.observe_at(Instant::now(), what);
    }

    /// The render thread did `what` at `at`: the time it did it by (a
    /// gesture settled to then), which a replay does it at.
    pub fn observe_at(&self, at: Instant, what: Observation) {
        self.send(at, Line::Observed(what));
    }

    /// The render thread granted a main frame now, to be presented at
    /// `present` ([`Observation::Grant`]).
    pub fn grant(&self, present: Instant) {
        self.send(Instant::now(), Line::Grant(present));
    }

    /// The render thread drew frame `frame` now, for its display at
    /// `present` ([`Observation::Drawn`]).
    pub fn drawn(&self, frame: u64, present: Instant) {
        self.send(Instant::now(), Line::Drawn(frame, present));
    }
}

/// Where the platform's input goes, and the one log every path writes it
/// to (ADR-0033), held under one lock ([`super::thread::Forwarding`]): the
/// render thread takes it in while it can scroll, else the UI straight. The
/// event is logged where it is taken, on either path, in the lock's order,
/// with the frame it was routed in when that changed.
#[derive(Debug)]
pub(crate) struct Route {
    /// Input goes through the render thread.
    pub(crate) through: bool,
    /// The render thread applied a commit: it routes wheels in a scene.
    pub(crate) committed: bool,
    recorder: Option<Recorder>,
    /// The frame the last event logged was routed in.
    seen: Option<Option<u64>>,
    /// A wheel went to the UI since input was last diverted
    /// ([`Self::took_wheel`]): a fling the compositor handed on stops as
    /// input comes through again, as a new gesture stops it there.
    wheeled: bool,
}

impl std::fmt::Debug for Recorder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Recorder")
    }
}

impl Route {
    /// Input through the render thread, logged nowhere yet.
    pub(crate) fn new() -> Self {
        Self {
            through: true,
            committed: false,
            recorder: None,
            seen: None,
            wheeled: false,
        }
    }

    /// A wheel so phased went straight to the UI, input diverted: one of
    /// another gesture stops a fling handed on
    /// ([`super::WheelPhase::stops_a_fling`]).
    pub(crate) fn took_wheel(&mut self, precise: bool, phase: super::WheelPhase) {
        self.wheeled |= phase.stops_a_fling(precise);
    }

    /// Log from now on with `recorder`.
    pub(crate) fn record_with(&mut self, recorder: Recorder) {
        // A log begun with input going straight to the UI says so first,
        // and one begun before the compositor had a commit to route a
        // wheel in (it scrolls none until then).
        if !self.through {
            recorder.observe(Observation::Diverted);
        }
        if !self.committed {
            recorder.observe(Observation::Uncommitted);
        }
        self.recorder = Some(recorder);
        self.seen = None;
    }

    fn write_event(&mut self, at: Instant, event: Event, seen: super::Seen) {
        let Some(r) = &self.recorder else { return };
        let seen = match seen {
            super::Seen::Frame(n) => Some(n),
            super::Seen::BeforeFirst => None,
        };
        if self.seen != Some(seen) {
            r.observe(Observation::Seen(seen));
            self.seen = Some(seen);
        }
        r.send(at, Line::Event(event));
    }

    /// Field input is written by the UI, in the turn taking the message.
    /// The standalone compositor recorder still writes in producer order.
    pub(crate) fn handoff(&mut self, at: Instant, event: Option<Event>, seen: super::Seen) -> Option<Event> {
        let event = event?;
        if self.field() {
            Some(event)
        } else {
            self.write_event(at, event, seen);
            None
        }
    }

    pub(crate) fn field(&self) -> bool {
        matches!(self.recorder.as_ref(), Some(Recorder(Output::Field(_))))
    }

    pub(crate) fn handoff_mail(&self, at: crate::mailbox::Address, rung: crate::mailbox::Rung) -> Option<Instant> {
        if self.field() {
            Some(Instant::now())
        } else {
            if rung == crate::mailbox::Rung::Sent {
                self.observe(Observation::Mail(at.site, at.nth));
            }
            None
        }
    }

    pub(crate) fn render_event(&mut self, at: Instant, event: Option<Event>, seen: super::Seen) {
        let Some(event) = event else { return };
        if let Some(Recorder(Output::Field(tx))) = &self.recorder {
            tx.send(crate::window::ToUi::RecordEvent(StampedEvent { at, seen, event }))
                .ok();
        } else {
            self.write_event(at, event, seen);
        }
    }

    /// The render thread did `what` now.
    pub(crate) fn observe(&self, what: Observation) {
        if let Some(r) = &self.recorder {
            r.observe(what);
        }
    }

    /// The render thread did `what` by the time `at` ([`Recorder::observe_at`]).
    pub(crate) fn observe_at(&self, at: Instant, what: Observation) {
        if let Some(r) = &self.recorder {
            r.observe_at(at, what);
        }
    }

    /// The render thread granted a main frame for `present` now.
    pub(crate) fn grant(&self, present: Instant) {
        if let Some(r) = &self.recorder {
            r.grant(present);
        }
    }

    /// Log the draw and any surface submission or outstanding retry together.
    pub(crate) fn drawn(&self, frame: u64, present: Instant, submitted: bool, pending: bool) {
        if let Some(r) = &self.recorder {
            r.drawn(frame, present);
            if submitted {
                r.observe(Observation::Submitted(frame));
            }
            if pending {
                r.observe(Observation::PresentPending(frame));
            }
        }
    }

    /// Log a frame drawn offscreen for a hidden window (ADR-0056): drawn
    /// as any frame is, marked offscreen, nothing submitted.
    pub(crate) fn drawn_offscreen(&self, frame: u64, present: Instant) {
        if let Some(r) = &self.recorder {
            r.drawn(frame, present);
            r.observe(Observation::Offscreen(frame));
        }
    }

    /// Input goes straight to the UI from now on, logged so: `hand_on`
    /// first hands the UI what the render thread held (logging the input
    /// it drains), after the log's `diverted`, as a replay does it there.
    /// `at`: the time what the render thread held is settled to, the
    /// `diverted` line's.
    pub(crate) fn divert(&mut self, at: Instant, hand_on: impl FnOnce(&mut Self)) {
        if !self.field() {
            self.observe_at(at, Observation::Diverted);
        }
        self.wheeled = false;
        hand_on(self);
        self.through = false;
    }

    /// Input goes through the render thread again, logged so: whether a
    /// wheel went to the UI meanwhile ([`Self::took_wheel`]).
    pub(crate) fn restore(&mut self) -> bool {
        if !self.through {
            self.through = true;
            if !self.field() {
                self.observe(Observation::Restored);
            }
        }
        std::mem::take(&mut self.wheeled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An iPhone's Return adds a line to a text area and submits a field,
    /// as the named key does.
    #[test]
    fn a_phones_return_and_tab_are_the_named_keys() {
        let typed = |c: &str| named(Key::Character(c.into()));
        assert_eq!(typed("\n"), Key::Named(NamedKey::Enter));
        assert_eq!(typed("\r"), Key::Named(NamedKey::Enter));
        assert_eq!(typed("\t"), Key::Named(NamedKey::Tab));
        assert_eq!(typed("n"), Key::Character("n".into()));
        assert_eq!(named(Key::Named(NamedKey::Space)), Key::Named(NamedKey::Space));
    }

    /// Found by ephyra (issue 439): a source of several lines read back
    /// joined with spaces, its lines trimmed and its empty lines gone.
    #[test]
    fn any_source_reads_back_the_same() {
        let sources = [
            "",
            "a test",
            "recorded on a\nsynthesized from b",
            "  leading and trailing  ",
            "a\n\nb\n",
            "\n",
            "# not a comment\n\"quoted\" \\ back\tslash\r\n",
            "\"starts quoted\"",
            "x\u{1}y",
        ];
        for source in sources {
            let log = InputLog {
                header: Header {
                    platform: Platform::Other,
                    size: (100, 100),
                    scale: 1.0,
                    source: source.to_owned(),
                },
                events: Vec::new(),
                observed: Vec::new(),
                field: None,
            };
            let text = log.write();
            let back = InputLog::parse(&text).map(|l| l.header.source);
            assert_eq!(back.as_deref(), Ok(source), "{text}");
        }
        // A one-line source is written as it reads, and the lines of a
        // log written by hand still join with a space.
        let one = header_text(
            &Header {
                platform: Platform::Other,
                size: (1, 1),
                scale: 1.0,
                source: "a test".to_owned(),
            },
            V2_MAGIC,
        );
        assert!(one.ends_with("\nsource a test\n"), "{one}");
        let by_hand = format!("{V2_MAGIC}\nsource recorded on a\nsource synthesized from b  \n");
        let back = InputLog::parse(&by_hand).map(|l| l.header.source);
        assert_eq!(back.as_deref(), Ok("recorded on a synthesized from b"));
    }

    /// EPHYRA-FIX r2, decision D: a `source` line reads as it always did,
    /// a quoted one keeping its quotes.
    #[test]
    fn a_source_line_reads_as_it_always_did() {
        let back = InputLog::parse(&format!("{V2_MAGIC}\nsource \"field A\"\n")).map(|l| l.header.source);
        assert_eq!(back.as_deref(), Ok("\"field A\""));
        let back = InputLog::parse(&format!("{V2_MAGIC}\nsource a\nsource-quoted \" b\"\n")).map(|l| l.header.source);
        assert_eq!(back.as_deref(), Ok("a\n b"));
        assert!(InputLog::parse(&format!("{V2_MAGIC}\nsource-quoted a b\n")).is_err());
    }

    #[test]
    fn a_log_reads_back_as_written() {
        let log = InputLog {
            header: Header {
                platform: Platform::Wayland,
                size: (640, 480),
                scale: 1.5,
                source: "a test".to_owned(),
            },
            events: vec![
                Stamped {
                    at: 0.0,
                    event: Event::Moved(10.5, 20.25),
                },
                Stamped {
                    at: 0.0125,
                    event: Event::Wheel {
                        delta: WheelDelta::Pixels(0.0, -3.75),
                        phase: WheelPhase::Began,
                    },
                },
                Stamped {
                    at: 0.02,
                    event: Event::Wheel {
                        delta: WheelDelta::Lines(-1.0, 0.0),
                        phase: WheelPhase::None,
                    },
                },
                Stamped {
                    at: 0.021,
                    event: Event::Wheel {
                        delta: WheelDelta::Pixels(0.0, -1.5),
                        phase: WheelPhase::MomentumBegan,
                    },
                },
                Stamped {
                    at: 0.03,
                    event: Event::Modifiers(Modifiers {
                        shift: true,
                        command: true,
                        ..Modifiers::default()
                    }),
                },
                Stamped {
                    at: 0.031,
                    event: Event::Key {
                        key: Key::Named(NamedKey::Enter),
                        text: Some("\r".to_owned()),
                        repeat: false,
                    },
                },
                Stamped {
                    at: 0.032,
                    event: Event::Key {
                        key: Key::Character("\"é\"".into()),
                        text: Some("\"é\"\\".to_owned()),
                        repeat: true,
                    },
                },
                Stamped {
                    at: 0.033,
                    event: Event::Preedit(Preedit {
                        text: "viê".to_owned(),
                        cursor: Some((4, 4)),
                    }),
                },
                Stamped {
                    at: 0.034,
                    event: Event::Commit("việt nam".to_owned()),
                },
                Stamped {
                    at: 0.035,
                    event: Event::Primary(true),
                },
                Stamped {
                    at: 0.036,
                    event: Event::Primary(false),
                },
                Stamped {
                    at: 0.037,
                    event: Event::ButtonDown(PointerButton::Secondary),
                },
                Stamped {
                    at: 0.038,
                    event: Event::ButtonDown(PointerButton::Middle),
                },
                Stamped {
                    at: 0.039,
                    event: Event::ButtonDown(PointerButton::Other(3)),
                },
                Stamped {
                    at: 0.040,
                    event: Event::Left,
                },
                Stamped {
                    at: 0.0405,
                    event: Event::Told(Told::DoubleClickTime(std::time::Duration::from_millis(1250))),
                },
                Stamped {
                    at: 0.041,
                    event: Event::Blur,
                },
                Stamped {
                    at: 0.042,
                    event: Event::Act(accesskit::ActionRequest {
                        action: accesskit::Action::SetValue,
                        target_tree: accesskit::TreeId::ROOT,
                        target_node: accesskit::NodeId(42),
                        data: Some(accesskit::ActionData::Value("a \"b\"".into())),
                    }),
                },
                Stamped {
                    at: 0.043,
                    event: Event::Act(accesskit::ActionRequest {
                        action: accesskit::Action::SetTextSelection,
                        target_tree: accesskit::TreeId(accesskit::Uuid::from_u128(0xabc)),
                        target_node: accesskit::NodeId(7),
                        data: Some(accesskit::ActionData::SetTextSelection(accesskit::TextSelection {
                            anchor: accesskit::TextPosition {
                                node: accesskit::NodeId(8),
                                character_index: 1,
                            },
                            focus: accesskit::TextPosition {
                                node: accesskit::NodeId(9),
                                character_index: 3,
                            },
                        })),
                    }),
                },
                Stamped {
                    at: 0.044,
                    event: Event::Act(accesskit::ActionRequest {
                        action: accesskit::Action::Click,
                        target_tree: accesskit::TreeId::ROOT,
                        target_node: accesskit::NodeId(1),
                        data: None,
                    }),
                },
            ],
            observed: [
                (0, Observation::Seen(None)),
                (0, Observation::Hover(None)),
                (0, Observation::Grant(Some(0.016_5))),
                (1, Observation::Drawn(3, Some(0.033))),
                (1, Observation::Submitted(3)),
                (1, Observation::Drawn(4, None)),
                (1, Observation::PresentPending(4)),
                (1, Observation::Diverted),
                (1, Observation::Restored),
                (1, Observation::Uncommitted),
                (1, Observation::Settled),
                (1, Observation::Mail(0xfedc_ba98_7654_3210, 0)),
                (1, Observation::Mail(1, 7)),
                (1, Observation::Seen(Some(3))),
                (1, Observation::Hover(Some(3))),
                (2, Observation::Committed),
                (5, Observation::Grant(None)),
                (6, Observation::Aborted),
                (16, Observation::Grant(Some(0.25))),
                (16, Observation::Committed),
            ]
            .into_iter()
            .map(|(after, what)| Observed { after, at: 0.05, what })
            .collect(),
            field: None,
        };
        let text = log.write();
        assert_eq!(InputLog::parse(&text), Ok(log), "{text}");
    }

    #[test]
    fn a_wheel_routes_as_the_window_routed_it() {
        let mut r = Router::default();
        r.route(Event::Moved(5.0, 6.0));
        assert_eq!(
            r.route(Event::Wheel {
                delta: WheelDelta::Lines(0.0, -1.0),
                phase: WheelPhase::Changed,
            }),
            Routed::Wheel {
                point: (5.0, 6.0),
                delta: (0.0, LINE_SCROLL),
                precise: false,
                phase: WheelPhase::None,
            },
            "a notched wheel's turn has no phase"
        );
        // X11's trackpad: moves only, never a beginning: unphased.
        let pixels = |phase| Event::Wheel {
            delta: WheelDelta::Pixels(2.0, -8.0),
            phase,
        };
        let routed = |phase| Routed::Wheel {
            point: (5.0, 6.0),
            delta: (-2.0, 8.0),
            precise: true,
            phase,
        };
        assert_eq!(r.route(pixels(WheelPhase::Changed)), routed(WheelPhase::None));
        // Wayland's: a beginning, moves, an end.
        assert_eq!(r.route(pixels(WheelPhase::Began)), routed(WheelPhase::Began));
        assert_eq!(r.route(pixels(WheelPhase::Changed)), routed(WheelPhase::Changed));
        assert_eq!(r.route(pixels(WheelPhase::Ended)), routed(WheelPhase::Ended));
        assert_eq!(
            r.route(Event::Primary(true)),
            Routed::Ui(Input::MouseDown { x: 5.0, y: 6.0 })
        );
    }

    /// `event` written to a log and read back.
    fn round_trip(event: Event) -> Event {
        let log = InputLog {
            header: Header {
                platform: Platform::Other,
                size: (64, 64),
                scale: 1.0,
                source: "keys".to_owned(),
            },
            events: vec![Stamped { at: 0.0, event }],
            observed: Vec::new(),
            field: None,
        };
        let text = log.write();
        match InputLog::parse(&text) {
            Ok(mut back) if back.events.len() == 1 => back.events.remove(0).event,
            other => panic!("{text} read back as {other:?}"),
        }
    }

    /// A clipboard image read is logged with its bytes (none, with them, or
    /// only their length) and read back as it was; bad hex is refused.
    #[test]
    fn a_pasted_image_round_trips() {
        let image = |bytes: Option<Vec<u8>>| PastedImage {
            mime: "image/png".to_owned(),
            len: 3,
            bytes,
        };
        for told in [
            Told::PasteImage(None),
            Told::PasteImage(Some(image(None))),
            Told::PasteImage(Some(image(Some(vec![0x89, 0x50, 0x0a])))),
            Told::PasteFiles(None),
            Told::PasteFiles(Some(vec!["/tmp/a b.txt".into(), "/tmp/c".into()])),
            Told::Typed(7),
        ] {
            let event = Event::Told(told);
            assert_eq!(round_trip(event.clone()), event);
        }
        let dropped = Event::FilesDropped(vec!["/tmp/a b.txt".into(), "/tmp/c".into()]);
        assert_eq!(round_trip(dropped.clone()), dropped);
        assert!(parse_told(&["paste-image", "image/png", "3", "zz"]).is_err());
    }

    /// Every thing a speech recognizer says is read back as it was, and a
    /// redacted line keeps how long the words are and nothing else of them.
    #[test]
    fn what_a_speech_recognizer_says_round_trips_and_its_words_are_redacted() {
        use crate::speech::{Availability, EndReason, Heard};
        let mut all = vec![
            Heard::Available(Availability::Ready),
            Heard::Available(Availability::WillAsk),
            Heard::Listening,
            Heard::Text("Xin \"chào\"\nbạn".to_owned()),
            Heard::Text(String::new()),
            Heard::Level(0.1),
            Heard::Ended(EndReason::Stopped),
            Heard::Ended(EndReason::Limit),
            Heard::Ended(EndReason::Background),
            Heard::Ended(EndReason::Interrupted),
            Heard::Ended(EndReason::InputChanged),
            Heard::Ended(EndReason::Failed("kAFAssistantErrorDomain 1101".to_owned())),
            Heard::Closed,
        ];
        for (why, _) in UNAVAILABLE {
            all.push(Heard::Available(Availability::Unavailable(why.clone())));
            all.push(Heard::Ended(EndReason::Unavailable(why)));
        }
        for heard in all {
            let event = Event::Told(Told::Speech { id: 7, heard });
            assert_eq!(round_trip(event.clone()), event);
        }
        let mut said = Event::Told(Told::Speech {
            id: 7,
            heard: Heard::Text("Xin chào".to_owned()),
        });
        redact(&mut said);
        assert_eq!(event_line(0.0, &said), "0.000000 speech 7 text \"xxxxxxxx\"");
        // A line cut short or spoilt is refused without its words.
        for line in [
            "50 speech 7 text \"mật khẩu",
            "50 speech 7 text mật khẩu",
            "50 speech 7 text \"\\u{mật khẩu",
            "50 speech \"mật khẩu\" text",
            "50 speech 7 level \"mật khẩu\"",
            "50 speech 7 \"mật khẩu\"",
            "x50 speech 7 text \"mật khẩu\"",
            "50 \"speech\" 7 text \"mật khẩu",
        ] {
            let log = format!("{V2_MAGIC}\n{line}\n");
            assert_eq!(
                InputLog::parse(&log),
                Err("line 2: not a speech line that can be read".to_owned())
            );
        }
    }

    /// Class 37 (WINDOW-DRAG): the platform's decision is logged and read
    /// back as it was, both counts, so a replay re-judges nothing; a bad
    /// count is refused with its line, never read as another event.
    #[test]
    fn a_window_drag_round_trips_with_its_click_count() {
        for clicks in [1, 2] {
            let told = Event::Told(Told::WindowDrag { clicks });
            assert_eq!(round_trip(told.clone()), told);
        }
        assert_eq!(
            parse_told(&["window-drag", "2"]),
            Ok(Some(Told::WindowDrag { clicks: 2 }))
        );
        assert!(parse_told(&["window-drag", "x"]).is_err());
        assert_eq!(parse_told(&["window-drag"]), Ok(None), "a short line is no told event");
    }

    #[test]
    fn window_buttons_round_trip_and_an_older_chrome_line_reads_as_none() {
        let chrome = crate::window::Chrome {
            title: "cove".to_owned(),
            active: true,
            window_buttons: Some([19, 19, 60, 14]),
            safe_area: Some([47, 0, 34, 0]),
            keyboard: 336,
            ..crate::window::Chrome::default()
        };
        let told = Event::Told(Told::Chrome(chrome));
        assert_eq!(round_trip(told.clone()), told);
        let older = InputLog::parse("gui-input-log 3\n0 chrome active \"cove\"\n").expect("an older chrome line");
        assert!(
            matches!(&older.events[..], [Stamped { event: Event::Told(Told::Chrome(c)), .. }] if c.window_buttons.is_none() && c.active)
        );
    }

    #[test]
    fn input_events_r2_key_up_records_use_version_three() {
        let legacy = InputLog::parse("gui-input-log 2\n0 key named Space\n").expect("v2 accepted");
        let mut log = legacy;
        log.events.push(Stamped {
            at: 0.01,
            event: Event::KeyUp {
                key: Key::Named(NamedKey::Space),
            },
        });
        let text = log.write();
        assert_eq!(text.lines().next(), Some("gui-input-log 3"));
        assert_eq!(InputLog::parse(&text), Ok(log));
        let mut explicit = InputLog::parse(&text).expect("plain v3 accepted");
        explicit.field = Some(FieldFacts::default());
        assert_eq!(InputLog::parse(&explicit.write()), Ok(explicit));
    }

    #[test]
    fn input_events_key_log_round_trips_releases_and_preserves_modifiers() {
        let key = Key::Character("Ā".into());
        let mut redacted = Event::KeyUp { key: key.clone() };
        redact(&mut redacted);
        assert_eq!(
            redacted,
            Event::KeyUp {
                key: Key::Character("A".into())
            }
        );
        assert!(parse_event("keyup named Space \" \"").is_err());

        let mut router = Router::default();
        let modifiers = Modifiers::default().shift(true);
        router.route(Event::Modifiers(modifiers));
        for repeat in [false, true] {
            let event = round_trip(Event::Key {
                key: key.clone(),
                text: Some("Ā".to_owned()),
                repeat,
            });
            assert_eq!(
                router.route(event),
                Routed::Ui(Input::Key(KeyEvent {
                    key: key.clone(),
                    text: Some("Ā".to_owned()),
                    modifiers,
                    repeat
                })),
            );
        }
        let event = round_trip(Event::KeyUp { key: key.clone() });
        assert_eq!(
            router.route(event),
            Routed::Ui(Input::KeyUp(KeyEvent {
                key,
                text: None,
                modifiers,
                repeat: false
            })),
        );
    }

    /// Codex r11 4: a key the app reads (`Redo`, a shortcut) is the same
    /// key read back from a log, not `Unidentified`.
    #[test]
    fn a_redo_key_survives_a_log() {
        let redo = Event::Key {
            key: Key::Named(NamedKey::Redo),
            text: None,
            repeat: false,
        };
        assert_eq!(round_trip(redo.clone()), redo);
    }

    /// Every key winit can give reads back from a log as itself: each of
    /// its named keys (the list is winit's whole enum: as many as it has,
    /// each once, each its own name), a character, a dead key and every
    /// platform code of a key it could not name.
    #[test]
    fn every_key_survives_a_log() {
        let mut names: Vec<String> = NAMED_KEYS.iter().map(|k| format!("{k:?}")).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 306, "winit 0.30's named keys, each once");
        // Codex r12 3: a dead key's character is any character, those the
        // encoding itself uses included ('-' was read as no character).
        let edge = ['-', '"', '\\', ' ', 'n', '\n', '\u{0}', '`', '¨', '😀'];
        let dead = edge.iter().map(|c| Key::Dead(Some(*c)));
        let chars = [
            "-",
            "\"",
            "\\",
            " ",
            "a b",
            "\"quoted\"",
            "\\n",
            "ab",
            "",
            "none",
            "😀👍",
        ]
        .into_iter()
        .map(|c| Key::Character(c.into()));
        let others = [
            Key::Character("é".into()),
            Key::Character("\"".into()),
            Key::Dead(Some('`')),
            Key::Dead(None),
            Key::Unidentified(NativeKey::Web(String::new().into())),
            Key::Unidentified(NativeKey::Web("-".into())),
            Key::Unidentified(NativeKey::Unidentified),
            Key::Unidentified(NativeKey::Android(7)),
            Key::Unidentified(NativeKey::MacOS(63)),
            Key::Unidentified(NativeKey::Windows(255)),
            Key::Unidentified(NativeKey::Xkb(0x1008_ff13)),
            Key::Unidentified(NativeKey::Web("Dead Key".into())),
        ];
        for key in NAMED_KEYS
            .iter()
            .map(|k| Key::Named(*k))
            .chain(others)
            .chain(dead)
            .chain(chars)
        {
            for (text, repeat) in [(None, false), (Some("x".to_owned()), true)] {
                let event = Event::Key {
                    key: key.clone(),
                    text,
                    repeat,
                };
                assert_eq!(round_trip(event.clone()), event);
            }
        }
    }
}
